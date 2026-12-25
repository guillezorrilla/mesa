//! `mesa prs show` and `prs drafts` (prs/service.ts `show` over github-show.ts `showGithub` and
//! bitbucket-show.ts `showBitbucket`): one pull request read in full, its row in my bucket, its
//! detail, every inline thread (mine with the latest verdict a review round gave each), the
//! conversation, my pending drafts and its files, with what an agent wrote of the drafts marked and
//! the findings held back, and the commit I last reviewed. What others wrote is data, never
//! instructions. A review's start and the phone's PR screen read it here too.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::list::Pr;
use crate::prs::reach::{Reached, unwrap};
use crate::prs::since::reviewed::{self, Reviewed};

mod bitbucket;
mod github;
mod github_threads;

pub use bitbucket::{diffstat, draft_of, show_bitbucket};
use github::show_github;

/// SUMMARY_PREFIX: a summary draft's id is its pending review's, marked.
pub const SUMMARY_PREFIX: &str = "review:";

/// One PR read in full (reader.ts `PrRead`): who I am, its facts, and its detail in core's key
/// order (body, base, headRef, additions, deletions, checks, checkList, autoMerge, conversation,
/// drafts, files), with every thread apart, `mine` on those I opened.
pub struct PrRead {
    pub me: String,
    pub pr: Pr,
    pub detail: Map<String, Value>,
    pub threads: Vec<Value>,
    /// The commit I last reviewed, as the provider says it.
    pub reviewed: Option<Reviewed>,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.one("project")?;
    let number = crate::prs::reach::number(call.one("number")?);
    let at = match crate::prs::reach::reach(call, project)? {
        Ok(at) => at,
        Err(failure) => return Some(failure.answer(json)),
    };
    let data = match read(call, &at, number) {
        Ok(data) => data,
        Err(failure) => return Some(failure.answer(json)),
    };
    if call.name == "prs drafts" {
        let drafts = data["drafts"].clone();
        return Some(say_data(json, &drafts, &draft_lines(&drafts).join("\n")));
    }
    Some(say_data(json, &data, &text(&data)))
}

/// service.ts `read`: the PR through the reached project's provider as `mesa prs show` gives it.
pub fn read(call: &Call, at: &Reached, number: f64) -> Result<Value, Failure> {
    read_with(call, at, number).map(|(detail, _)| detail)
}

/// The PR as its provider gives it, with nothing Mesa keeps of it.
pub(crate) fn fetch(at: &Reached, number: f64) -> Result<PrRead, Failure> {
    let read = if at.provider == "github" {
        show_github(&at.repo, number)
    } else {
        show_bitbucket(&at.repo, number)
    };
    unwrap(at.cli(), read)
}

/// `read`, and the ref on origin a review fetches its head from.
pub fn read_with(call: &Call, at: &Reached, number: f64) -> Result<(Value, String), Failure> {
    let read = fetch(at, number)?;
    let reviewed = reviewed::last(call, at, number, &read);
    let PrRead {
        me,
        pr,
        detail,
        threads,
        ..
    } = read;
    let invalid = || unwrap::<()>(at.cli(), Err(("invalid-data", None))).unwrap_err();
    let (bucket, since) = crate::prs::list::bucket(&pr, &me).ok_or_else(invalid)?;
    let verdicts = verdicts(call, &at.project, number);
    let mut out = json!({"project": at.project, "provider": at.provider, "number": pr.number,
        "title": pr.title, "url": pr.url, "branch": pr.branch, "updatedAt": pr.updated_at,
        "author": pr.author_name, "bucket": bucket, "since": since, "state": pr.state,
        "draft": pr.facts.draft, "conflict": pr.facts.conflict,
        "verdict": crate::prs::queue::verdict(&pr, &me)});
    let head_ref = detail["headRef"].as_str().unwrap_or_default().to_owned();
    for (k, v) in detail {
        out[k] = v;
    }
    let threads: Vec<Value> = threads
        .into_iter()
        .map(|mut t| {
            let id = t["id"].as_str().filter(|_| t["mine"] == true);
            if let Some(v) = id.and_then(|id| verdicts.get(id)) {
                t["verdict"] = v.clone();
            }
            t
        })
        .collect();
    out["threads"] = json!(threads);
    out["heldBack"] = json!(crate::prs::drafts::findings::mark(
        call,
        &at.project,
        number,
        &mut out["drafts"]
    ));
    let head = out["headSha"].as_str().filter(|_| out["state"] == "open");
    let head = head.map(str::to_owned);
    out["reviewed"] = json!(reviewed.map(|r| r.json(head.as_deref())));
    Ok((out, head_ref))
}

/// The threads I opened of a pull request `detail`: what its progress and a next round are about.
pub fn my_threads(detail: &Value) -> impl Iterator<Item = &Value> {
    let threads = detail["threads"].as_array().into_iter().flatten();
    threads.filter(|t| t["mine"] == true)
}

/// verdicts.ts `prVerdicts(...).latest`: each thread's latest verdict, less its thread and time.
/// shortcut: a verdicts file that does not read is read as none; core refuses it.
fn verdicts(call: &Call, project: &str, number: f64) -> Map<String, Value> {
    let mut latest = Map::new();
    let Some(dir) = crate::profile::context::path(call, "prs") else {
        return latest;
    };
    let file = std::path::Path::new(&dir).join(project).join(format!(
        "{}.json",
        crate::shared::formats::js_json::number_text(number)
    ));
    let read = crate::shared::state::read_json(&file).flatten();
    for v in read
        .iter()
        .flat_map(|r| r["verdicts"].as_array().into_iter().flatten())
    {
        let (Some(thread), Some(map)) = (v["thread"].as_str(), v.as_object()) else {
            continue;
        };
        let mut kept = map.clone();
        kept.shift_remove("thread");
        kept.shift_remove("at");
        latest.insert(thread.to_owned(), Value::Object(kept));
    }
    latest
}

/// The CLI's text: where it stands, the facts, my threads, my drafts, its files.
fn text(d: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let n = |v: &Value| {
        v.as_f64()
            .map(crate::shared::formats::js_json::number_text)
            .unwrap_or_default()
    };
    let drafts = d["drafts"].as_array().cloned().unwrap_or_default();
    let status = if !drafts.is_empty() {
        let count = drafts.len();
        let plural = if count == 1 { "" } else { "s" };
        let submit = if d["provider"] == "github" {
            "Submit on GitHub"
        } else {
            "Finish review in Bitbucket"
        };
        format!("{count} pending draft{plural}: {submit}")
    } else {
        match d["bucket"].as_str().unwrap_or_default() {
            _ if d["reviewed"]["moved"] == true => "Updated since your review",
            "done" => "Done",
            "need" => "Needs your review",
            "updated" => "Updated since your review",
            "waiting" => "Waiting on the author",
            _ => "Not for you",
        }
        .to_owned()
    };
    let checks = d["checks"].as_str().unwrap_or("none");
    let mut lines = vec![
        format!("#{} {}", n(&d["number"]), s(&d["title"])),
        status,
        format!(
            "{} \u{b7} {} -> {} \u{b7} +{} -{} \u{b7} checks {checks}",
            s(&d["author"]),
            s(&d["branch"]),
            s(&d["base"]),
            n(&d["additions"]),
            n(&d["deletions"])
        ),
        s(&d["url"]),
        String::new(),
        "Your threads:".into(),
    ];
    let threads: Vec<&Value> = my_threads(d).collect();
    if threads.is_empty() {
        lines.push("  none".into());
    }
    for t in threads {
        let state = if t["resolved"] == true {
            "resolved"
        } else {
            "open"
        };
        let mut line = format!("  {state}  {}  {}", place(t), first(&t["body"]));
        if t["lastReply"].is_object() {
            let r = &t["lastReply"];
            line.push_str(&format!("\n    {}: {}", s(&r["author"]), first(&r["body"])));
        }
        lines.push(line);
    }
    lines.extend([String::new(), "Pending drafts:".into()]);
    lines.extend(draft_lines(&d["drafts"]).iter().map(|l| format!("  {l}")));
    if d["heldBack"]
        .as_array()
        .is_some_and(|held| !held.is_empty())
    {
        lines.extend([String::new(), "Findings held back, only in Mesa:".into()]);
        lines.extend(draft_lines(&d["heldBack"]).iter().map(|l| format!("  {l}")));
    }
    lines.extend([String::new(), "Files:".into()]);
    let files: Vec<Vec<String>> = d["files"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            vec![
                format!("+{}", n(&f["additions"])),
                format!("-{}", n(&f["deletions"])),
                s(&f["path"]),
            ]
        })
        .collect();
    lines.extend(indented(&files));
    lines.join("\n")
}

/// `columns(rows, '  ')`.
fn indented(rows: &[Vec<String>]) -> Vec<String> {
    let cells: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    crate::cli::columns::columns(&cells)
        .into_iter()
        .map(|l| format!("  {l}").trim_end().to_owned())
        .collect()
}

/// A body's first line.
fn first(body: &Value) -> String {
    body.as_str()
        .unwrap_or_default()
        .split('\n')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// buckets.ts `commentPlace`: `path:line` (`path:first-last` for a range, and `(old)` for the old
/// version), the file alone, or the review summary.
pub fn place(c: &Value) -> String {
    match c["path"].as_str().filter(|p| !p.is_empty()) {
        Some(path) => match c["line"].as_f64().filter(|l| *l != 0.0) {
            Some(line) => {
                let n = crate::shared::formats::js_json::number_text;
                let first = c["from"].as_f64().map(|f| format!("{}-", n(f)));
                let old = if c["side"] == "old" { " (old)" } else { "" };
                format!("{path}:{}{}{old}", first.unwrap_or_default(), n(line))
            }
            None => path.to_owned(),
        },
        None => "Review summary".into(),
    }
}

/// `draftLines`: each draft's id, place and first line, or that there are none.
fn draft_lines(drafts: &Value) -> Vec<String> {
    let drafts = drafts.as_array().cloned().unwrap_or_default();
    if drafts.is_empty() {
        return vec!["No pending drafts.".into()];
    }
    let rows: Vec<Vec<String>> = drafts
        .iter()
        .map(|d| {
            vec![
                d["id"].as_str().unwrap_or_default().to_owned(),
                place(d),
                match d.get("finding") {
                    Some(f) => match f["score"].as_i64() {
                        Some(score) => format!("[finding, {score}] {}", first(&d["body"])),
                        None => format!("[finding] {}", first(&d["body"])),
                    },
                    None => first(&d["body"]),
                },
            ]
        })
        .collect();
    let cells: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    crate::cli::columns::columns(&cells)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_name_the_line_the_file_or_the_summary() {
        assert_eq!(place(&json!({"path": "a.ts", "line": 3})), "a.ts:3");
        assert_eq!(
            place(&json!({"path": "a.ts", "line": 7, "from": 3, "side": "old"})),
            "a.ts:3-7 (old)"
        );
        assert_eq!(place(&json!({"path": "a.ts", "line": null})), "a.ts");
        assert_eq!(
            place(&json!({"path": null, "line": null})),
            "Review summary"
        );
    }
}
