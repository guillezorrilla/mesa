//! What an Ask's run reads on stdin: the question with the entries or the error group it is about and
//! what surrounds them, or else the range's summary and its newest entries, repeats folded.

use serde_json::{Map, Value, json};

use crate::git::recipes::data_fence;
use crate::logs::cloud::ask::focus::{Focus, without_detail};
use crate::logs::cloud::ask::summary::{TITLE_LIMIT, group_samples, range_summary};
use crate::logs::cloud::errors::groups::{folded_message, split_message};
use crate::shared::formats::js_json::{compact, lossy};
use crate::shared::formats::schema::js_trim;
use crate::vault::map::clip;

/// An entry's first line past this many characters is cut for the model (`MESSAGE_LIMIT`).
const MESSAGE_LIMIT: usize = 1000;
/// That of an entry the question is about.
const ASKED_LIMIT: usize = 8000;
/// The most text a run reads about the logs (`LOGS_LIMIT_BYTES`).
const LOGS_LIMIT_BYTES: f64 = 60_000.0;
const TURNS_KEPT: usize = 6;
/// The share of what is left that entries of earlier turns may take.
const CITED: f64 = 1.0 / 4.0;
/// What a folded entry keeps of the values and messages it stands for.
const VALUES: usize = 5;

/// ask.ts `modelEntry`: its message's first line cut, its stack folded.
pub(super) fn model_entry(entry: &Value) -> Value {
    without_detail(cut_entry(entry, MESSAGE_LIMIT))
}

fn cut_entry(entry: &Value, limit: usize) -> Value {
    let mut e = entry.clone();
    e["message"] = json!(folded_message(
        entry["message"].as_str().unwrap_or_default(),
        limit
    ));
    e
}

/// `entries`, newest first, those that differ only in their ids, numbers and values as one: the newest,
/// with how many there are, since when, and the values and messages that differ.
fn folded(entries: &[Value]) -> Vec<Value> {
    let head = |e: &Value| {
        split_message(e["message"].as_str().unwrap_or_default())
            .0
            .to_owned()
    };
    let mut runs: Vec<(Value, Vec<&Value>)> = Vec::new();
    for entry in entries {
        let kind = crate::logs::normalize::strict(&head(entry));
        let key = json!([entry["project"], entry["service"], entry["severity"], kind]);
        match runs.iter_mut().find(|(k, _)| *k == key) {
            Some((_, run)) => run.push(entry),
            None => runs.push((key, vec![entry])),
        }
    }
    let fold = |(_, run): (Value, Vec<&Value>)| {
        let mut entry = model_entry(run[0]);
        if run.len() == 1 {
            return entry;
        }
        entry["repeats"] = json!(run.len());
        entry["since"] = run[run.len() - 1]["time"].clone();
        let mut fields = Map::new();
        for e in &run {
            for (key, value) in e["fields"].as_object().into_iter().flatten() {
                add(
                    fields.entry(key.clone()).or_insert_with(|| json!([])),
                    value,
                );
            }
        }
        for values in fields.values_mut() {
            if let Some([one]) = values.as_array().map(Vec::as_slice) {
                *values = one.clone();
            }
        }
        entry["fields"] = Value::Object(fields);
        let mut also = json!([]);
        for text in run
            .iter()
            .map(|e| head(e))
            .filter(|text| *text != head(run[0]))
        {
            add(&mut also, &json!(clip(&text, TITLE_LIMIT)));
        }
        if also != json!([]) {
            entry["also"] = also;
        }
        entry
    };
    runs.into_iter().map(fold).collect()
}

/// Puts `value` in the list `values`, once, while it holds few.
fn add(values: &mut Value, value: &Value) {
    if let Some(list) = values.as_array_mut()
        && list.len() < VALUES
        && !list.contains(value)
    {
        list.push(value.clone());
    }
}

/// As many of `lines` as `budget` bytes hold, in order, and the bytes they take (`fitting`).
fn fitting(lines: Vec<String>, budget: f64) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut bytes = 0;
    for line in lines {
        let next = bytes + line.len() + 1;
        if next as f64 > budget {
            break;
        }
        bytes = next;
        out.push(line);
    }
    (out, bytes)
}

/// Each entry asked about on a line, all of them within `budget`: one over its share has its message,
/// fields and detail cut until it fits.
fn asked_lines(entries: &[Value], budget: f64) -> Vec<String> {
    let share = budget as usize / entries.len().max(1);
    let line = |entry: &Value| {
        let whole = cut_entry(entry, ASKED_LIMIT);
        let mut line = compact(&whole);
        let mut room = share / 2;
        while line.len() >= share && room > 0 {
            let mut cut = whole.clone();
            cut["message"] = json!(clip(whole["message"].as_str().unwrap_or_default(), room));
            for (key, room) in [("fields", room / 2), ("detail", room / 2)] {
                let text = whole.get(key).map(compact);
                if let Some(text) = text.filter(|text| text.len() > room) {
                    cut[key] = json!(clip(&text, room));
                }
            }
            line = compact(&cut);
            room /= 2;
        }
        line
    };
    entries.iter().map(line).collect()
}

/// Puts a titled part of the input in `out`, its text fenced as data.
fn section(out: &mut Vec<String>, title: &str, kind: &str, text: &str) {
    out.extend([title.to_owned(), data_fence(kind, text), String::new()]);
}

/// ask.ts `askInput`: the run's stdin, the logs fenced as data within LOGS_LIMIT_BYTES. What the
/// question is about goes first, then `entries`.
pub(super) fn ask_input(
    question: &str,
    filter: &str,
    (focus, entries): (&Focus, &[Value]),
    range: &Value,
    code: Option<&(String, String)>,
    earlier: &[Value],
) -> String {
    let summary = range_summary(range, focus, LOGS_LIMIT_BYTES / 2.0);
    let mut left = LOGS_LIMIT_BYTES - summary.len() as f64;
    let within = |left: &mut f64, lines: Vec<String>, share: f64| {
        let (kept, bytes) = fitting(lines, *left * share);
        *left -= bytes as f64;
        kept
    };
    let asked = asked_lines(&focus.entries, left);
    let asked = within(&mut left, asked, 1.0);
    let turns = &earlier[earlier.len().saturating_sub(TURNS_KEPT)..];
    let samples = match range["errors"]["groups"].as_array() {
        // An entry asked about is its group's sample.
        Some(groups) if focus.entries.is_empty() && range["errors"].get("failed").is_none() => {
            group_samples(groups, focus)
        }
        _ => Vec::new(),
    };
    let total_samples = samples.len();
    let samples = within(&mut left, samples, 1.0 / 3.0);
    // What surrounds an entry tells its story in order, so nothing of it is folded together.
    let shown: Vec<Value> = match focus.entries.is_empty() {
        true => folded(entries),
        false => entries.iter().map(model_entry).collect(),
    };
    let lines: Vec<String> = shown.iter().map(compact).collect();
    let kinds = lines.len();
    // Each turn is a run of its own, so what it cited and this one is not given comes along.
    let sure = fitting(lines.clone(), left * (1.0 - CITED)).0.len();
    let mut here: Vec<&Value> = shown[..sure].iter().chain(&focus.entries).collect();
    let mut cited = Vec::new();
    let earlier = turns.iter().filter_map(|t| t["entries"].as_array());
    for entry in earlier.flatten() {
        if !here.iter().any(|own| own["id"] == entry["id"]) {
            here.push(entry);
            cited.push(compact(entry));
        }
    }
    let cited = within(&mut left, cited, CITED);
    let page = within(&mut left, lines, 1.0);
    let mut out: Vec<String> = Vec::new();
    if !turns.is_empty() {
        let talk: Vec<String> = turns
            .iter()
            .map(|t| {
                let said = |key: &str| lossy(&t[key]).unwrap_or_default();
                format!("Q: {}\nA: {}", said("question"), said("answer"))
            })
            .collect();
        section(
            &mut out,
            "The conversation so far, oldest first:",
            "text",
            &talk.join("\n\n"),
        );
    }
    if !cited.is_empty() {
        let title = "The entries those answers cited, one JSON object a line:";
        section(&mut out, title, "jsonl", &cited.join("\n"));
    }
    out.extend([
        "Question:".into(),
        js_trim(question).to_owned(),
        String::new(),
    ]);
    if let Some((name, path)) = code {
        out.push(format!("The code of {name}, the project behind these services, is in {path}: read it there with Read, Grep and Glob (pass that folder as the path)."));
        out.push(String::new());
    }
    let or_none = |lines: &[String]| match lines {
        [] => "(none)".to_owned(),
        _ => lines.join("\n"),
    };
    if !focus.entries.is_empty() {
        section(
            &mut out,
            &format!(
                "The entries the question is about, one JSON object a line ({} of {}):",
                asked.len(),
                focus.entries.len()
            ),
            "jsonl",
            &or_none(&asked),
        );
    }
    section(
        &mut out,
        "The range, summarised over its whole span:",
        "text",
        &summary,
    );
    if focus.entries.is_empty() {
        section(
            &mut out,
            &format!(
                "A few samples of each error group, deduplicated, one JSON object a line ({} of {total_samples}):",
                samples.len()
            ),
            "jsonl",
            &or_none(&samples),
        );
    }
    section(
        &mut out,
        "The Cloud Logging filter the entries were read with, per GCP project:",
        "text",
        filter,
    );
    let title = match focus.entries.is_empty() {
        true => format!(
            "The entries, newest first, one JSON object a line, those that repeat as one ({} of {kinds} lines, for {} entries):",
            page.len(),
            entries.len()
        ),
        false => format!(
            "What surrounds them (the same trace or request, the same service just before and after, and what else failed then), newest first, one JSON object a line ({} of {kinds}):",
            page.len()
        ),
    };
    section(&mut out, &title, "jsonl", &or_none(&page));
    out.pop();
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, message: &str, company: &str) -> Value {
        json!({"project": "tide-tables-123", "id": id, "time": format!("2026-12-01T10:00:0{id}Z"),
            "severity": "ERROR", "service": "harbor", "message": message, "trace": null,
            "fields": {"company": company}})
    }

    #[test]
    fn repeats_fold_and_keep_what_differs() {
        let entries = [
            entry("3", "bell 503 failed", "Lantern Cove"),
            entry("2", "bell 500 failed", "Harbor Inn"),
            entry("1", "tide rose", "Harbor Inn"),
        ];
        let lines = folded(&entries);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["id"], "3");
        assert_eq!(lines[0]["repeats"], 2);
        assert_eq!(lines[0]["since"], "2026-12-01T10:00:02Z");
        assert_eq!(
            lines[0]["fields"]["company"],
            json!(["Lantern Cove", "Harbor Inn"])
        );
        assert_eq!(lines[0]["also"], json!(["bell 500 failed"]));
        assert_eq!(lines[1], model_entry(&entries[2]));
    }

    #[test]
    fn a_huge_entry_is_cut_and_loses_no_other() {
        let mut huge = entry("1", &"boom ".repeat(40_000), "");
        huge["detail"] = json!({"order": "\"x".repeat(100_000)});
        let mut framed = entry("2", "", "");
        let frames = (0..2000).map(|n| format!("\n    at com.tide.Dock.moor{n}(Dock.java:{n})"));
        framed["message"] = json!(format!("TideError: low{}", frames.collect::<String>()));
        let entries = [huge, framed, entry("3", "tide rose", "")];
        let lines = asked_lines(&entries, 30_000.0);
        let (kept, _) = fitting(lines, 30_000.0);
        assert_eq!(kept.len(), 3);
        assert!(kept[1].contains("moor0"));
        assert!(kept[0].contains("boom") && kept[0].contains("order"));
    }

    #[test]
    fn what_is_asked_about_comes_whole_and_first() {
        let long = format!("{} the end", "x".repeat(3000));
        let focus = Focus {
            entries: vec![entry("9", &long, "Lantern Cove")],
            groups: vec![],
        };
        let around: Vec<Value> = (0..200)
            .map(|n| {
                entry(
                    "1",
                    &format!("{} {}", "word ".repeat(150), "k".repeat(n)),
                    "Harbor Inn",
                )
            })
            .collect();
        let range = json!({"since": "1h", "errors": {"groups": []}, "volume": {"counted": false, "why": ""}, "deploys": {"deploys": []}});
        let earlier = [
            json!({"question": "Q1", "answer": "A1 [7]", "entries": [entry("7", "older", ""), entry("9", "x", "")]}),
        ];
        let said = ask_input("why?", "f", (&focus, &around), &range, None, &earlier);
        assert!(said.contains("the end\""), "{said}");
        assert!(!said.contains("A few samples"));
        assert!(said.contains("\"older\"") && said.matches("\"id\":\"9\"").count() == 1);
        assert!(said.len() < 62_000, "{}", said.len());
        assert!(said.find("about, one JSON") < said.find("What surrounds them"));
    }
}
