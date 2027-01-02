//! The report ledger, `reports.json` (reports/report-ledger.ts over the reports.ts functions it
//! uses): each child session's reports read from its hook log since the last read, and claimed
//! under the ledger's lock, so each is typed into its parent once.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::shared::formats::schema::*;
use crate::shared::state::{Change, change_json};
use crate::shared::text::collate::js_cmp;
use crate::shared::text::untrusted::short;

/// reports.ts `EXPLICIT_KINDS`.
const EXPLICIT: [&str; 3] = ["done", "failed", "blocked"];
/// states.ts `SESSION_STATES`.
const STATES: &[&str] = &[
    "working",
    "waiting-permission",
    "waiting-question",
    "idle",
    "done",
    "failed",
    "queued",
    "stopped",
];

/// `ChildReportSchema`.
fn report_schema() -> S {
    Strip(vec![
        ("id", text()),
        ("parent", text()),
        ("child", text()),
        ("childName", text()),
        (
            "kind",
            Enum(&[
                "finished", "waiting", "ended", "question", "gate", "done", "failed", "blocked",
            ]),
        ),
        ("at", text()),
        ("message", opt(text())),
        ("uncertain", opt(Bool)),
        ("outcome", opt(Enum(&["succeeded", "failed"]))),
        ("question", opt(text())),
        ("gate", opt(text())),
        ("task", opt(text())),
        ("heldTask", opt(text())),
        ("option", opt(text())),
        // The option is none the gate offers: the person typed it.
        ("ownWords", opt(Bool)),
        // A bot's proposal the person answered, and the bot's id.
        ("proposal", opt(text())),
        ("bot", opt(text())),
        // The sign-off a `done` report waits for (bots/advisor/review/hold.rs).
        ("advisor", opt(text())),
        ("files", opt(list(text()))),
        ("details", opt(text())),
        ("evidence", opt(crate::tasks::criteria::report_schema())),
        ("tool", opt(text())),
        ("summary", opt(text())),
        ("prompt", opt(text())),
        ("state", opt(Enum(STATES))),
    ])
}

/// `QuestionSchema`.
fn question_schema() -> S {
    Strip(vec![
        ("id", text()),
        ("parent", text()),
        ("child", text()),
        ("childName", text()),
        ("text", text()),
        ("at", text()),
        ("answer", opt(text())),
        ("answeredAt", opt(text())),
        ("answeredBy", opt(text())),
    ])
}

/// The ledger's questions no one has answered yet.
pub fn open_questions(state: &Value) -> impl Iterator<Item = &Value> {
    state["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|q| !crate::shared::formats::js_json::truthy(&q["answeredAt"]))
}

/// The ledger's `State`.
fn schema() -> S {
    obj(vec![
        ("since", opt(text())),
        ("offsets", def(record(num(f64::MIN, f64::MAX)), json!({}))),
        ("active", def(record(text()), json!({}))),
        ("ended", def(list(text()), json!([]))),
        ("pending", def(list(report_schema()), json!([]))),
        ("explicit", def(record(report_schema()), json!({}))),
        ("questions", def(list(question_schema()), json!([]))),
        ("latest", def(record(report_schema()), json!({}))),
    ])
}

/// A report as the schema gives it back: its keys in the schema's order.
pub fn shaped(report: &Value) -> Option<Value> {
    parse(&report_schema(), Some(report))?
}

/// `readJson(file, State)`: the state (`Some(Ok(None))` with no file), core's error for one that
/// is not JSON; `None` for a schema issue, whose words are the original's.
pub fn read(file: &Path) -> Option<Result<Option<Value>, String>> {
    if !file.exists() {
        return Some(Ok(None));
    }
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    match crate::shared::formats::js_json::parse(&text)? {
        None => Some(Err(format!(
            "{}: child reports is not valid JSON",
            file.to_str()?
        ))),
        Some(value) => Some(Ok(Some(parse(&schema(), Some(&value))??))),
    }
}

/// `State.parse({})`: the ledger before anything was collected.
pub fn empty() -> Option<Value> {
    parse(&schema(), Some(&json!({})))?
}

/// `change`: `f` over the state (an empty one with no file) under the ledger's lock, its next
/// state written; core's error for a file that is not JSON, `None` for the original.
pub fn change<R>(
    file: &Path,
    f: impl FnOnce(Value) -> Option<(Value, R)>,
) -> Option<Result<R, String>> {
    if let Err(message) = read(file)? {
        return Some(Err(message));
    }
    let changed = change_json::<R, ()>(file, |current| {
        let Some(Some(state)) = parse(&schema(), current.or(Some(&json!({})))) else {
            return Change::Original;
        };
        match f(state).and_then(|(next, r)| Some((parse(&schema(), Some(&next))??, r))) {
            Some((next, r)) => Change::Next(crate::shared::formats::js_json::as_js(&next), r),
            None => Change::Original,
        }
    })?;
    Some(Ok(changed.ok()?))
}

/// report-delivery.ts `reportingRecords`: every record that reads, each child's `parent` where it
/// reports now (familyOf), none when it reports to no session.
pub fn reporting_records(dir: &Path) -> Option<Vec<Value>> {
    let records: Vec<Value> = crate::sessions::record::store::readable(dir)?
        .into_iter()
        .map(Value::Object)
        .collect();
    let now = crate::sessions::board::successors::parents_now(&records);
    Some(
        records
            .into_iter()
            .map(|mut r| {
                let id = r["id"].as_str().unwrap_or_default().to_owned();
                if let Some((_, parent)) = now.iter().find(|(c, _)| *c == id)
                    && let Some(map) = r.as_object_mut()
                {
                    match parent {
                        Some(p) => {
                            map.insert("parent".into(), json!(p));
                        }
                        None => {
                            map.shift_remove("parent");
                        }
                    }
                }
                r
            })
            .collect(),
    )
}

/// `reportsToParent`: an agent session started from another.
pub(super) fn reports_to_parent(r: &Value) -> bool {
    r.get("parent").is_some() && r["kind"] == "interactive" && r["agent"] != "terminal"
}

/// `nameOf`: its title, up to 80 characters.
pub(crate) fn name_of(r: &Value) -> Option<String> {
    short(
        &crate::sessions::record::store::title(r, r["id"].as_str()?),
        80,
    )
}

pub(crate) fn is_explicit(kind: &Value) -> bool {
    kind.as_str().is_some_and(|k| EXPLICIT.contains(&k))
}

/// `stopReply`: the main agent's reply that ended a turn, from a Stop event.
pub fn stop_reply(e: &Map<String, Value>) -> Option<String> {
    if e.get("event")? != "Stop" || !crate::hooks::events::parent(e) {
        return None;
    }
    let said = e.get("payload")?.get("last_assistant_message")?.as_str()?;
    (!js_trim(said).is_empty()).then(|| said.to_owned())
}

/// `eventReport`: the report one of `child`'s hook events makes; `Some(None)` for none.
fn event_report(child: &Value, e: &Map<String, Value>) -> Option<Option<Value>> {
    let Some(item) = crate::notifications::hook_notice::hook_item(child["id"].as_str()?, e)? else {
        return Some(None);
    };
    if item["kind"] == "subagent" {
        return Some(None);
    }
    let kind = if item["kind"] == "finished" {
        "finished"
    } else {
        "waiting"
    };
    let at = e["at"].as_str()?;
    let id = child["id"].as_str()?;
    let mut report = json!({
        "id": format!("{id}:{kind}:{at}"),
        "parent": child["parent"],
        "child": id,
        "childName": name_of(child)?,
        "kind": kind,
        "at": at,
    });
    if let Some(said) = stop_reply(e) {
        report["message"] = json!(short(&said, 600)?);
    }
    if kind == "waiting"
        && let Some(tool) = e
            .get("payload")
            .and_then(|p| p.get("tool_name"))
            .and_then(Value::as_str)
    {
        report["tool"] = json!(short(tool, 60)?);
        if tool != "AskUserQuestion" {
            let input =
                crate::agents::reading::prompt_readers::field(e.get("payload"), "tool_input");
            let summary = crate::agents::reading::prompt_readers::tool_summary(tool, input);
            report["summary"] = json!(short(&summary.replace(['\n', '\r'], " "), 160)?);
        }
        // The id mesa prompt gives it, so the parent can deny it without reading the pane.
        if child["agent"] == "claude"
            && child["view"] != "structured"
            && let Some(prompt) = crate::sessions::answer::pending::claude_permission_id(e)
        {
            report["prompt"] = json!(prompt);
        }
    }
    Some(Some(report))
}

/// `endedReport`: the report a child that ended makes, once.
fn ended_report(child: &Value) -> Option<Value> {
    let id = child["id"].as_str()?;
    let mut report = json!({
        "id": format!("{id}:ended"),
        "parent": child["parent"],
        "child": id,
        "childName": name_of(child)?,
        "kind": "ended",
        "at": child["endedAt"],
    });
    if let Some(state) = child["lastState"].get("state") {
        report["state"] = state.clone();
    }
    Some(report)
}

fn at(r: &Value) -> &str {
    r["at"].as_str().unwrap_or_default()
}

/// `addReport`: `report` added, keeping each child's newest of a kind.
pub fn add_report(pending: &[Value], report: Value) -> Vec<Value> {
    let lasting = |r: &Value| r["kind"] == "question" || r["kind"] == "gate";
    let replaces = |newer: &Value, older: &Value| {
        older["uncertain"] != true
            && !lasting(newer)
            && !lasting(older)
            && newer["child"] == older["child"]
            && js_cmp(at(older), at(newer)).is_le()
            && (older["kind"] == newer["kind"]
                || older["kind"] == "waiting"
                || (is_explicit(&older["kind"]) && is_explicit(&newer["kind"])))
    };
    if pending.iter().any(|kept| {
        kept["id"] == report["id"]
            || (js_cmp(at(kept), at(&report)).is_gt() && replaces(kept, &report))
    }) {
        return pending.to_vec();
    }
    let mut next: Vec<Value> = pending
        .iter()
        .filter(|kept| !replaces(&report, kept))
        .cloned()
        .collect();
    next.push(report);
    next
}

/// `withLatest`: `report` kept as its child's newest when it says something and is newer.
pub(crate) fn with_latest(latest: &mut Map<String, Value>, report: &Value) {
    let Some(child) = report["child"].as_str() else {
        return;
    };
    let newer = latest
        .get(child)
        .is_none_or(|kept| js_cmp(at(kept), at(report)).is_le());
    if crate::shared::formats::js_json::truthy(&report["message"]) && newer {
        latest.insert(child.to_owned(), report.clone());
    }
}

/// `collect(records, now)`: every child's new hook events and endings read into the pending
/// reports, and what sessions no longer in `records` left forgotten: the next state, and what is
/// pending.
pub fn collect(
    state: &Value,
    records: &[Value],
    now: &str,
    events: &Path,
) -> Option<(Value, Vec<Value>)> {
    let since = state["since"].as_str().unwrap_or(now).to_owned();
    let known: HashSet<&str> = records.iter().filter_map(|r| r["id"].as_str()).collect();
    let mut pending: Vec<Value> = state["pending"].as_array()?.clone();
    let mut latest = state["latest"].as_object()?.clone();
    let mut offsets = Map::new();
    let mut active: Map<String, Value> = Map::new();
    let mut ended: Vec<Value> = state["ended"]
        .as_array()?
        .iter()
        .filter(|id| id.as_str().is_some_and(|id| known.contains(id)))
        .cloned()
        .collect();
    for child in records.iter().filter(|r| reports_to_parent(r)) {
        if !known.contains(child["parent"].as_str().unwrap_or_default()) {
            continue;
        }
        let id = child["id"].as_str()?;
        if let Some(seen) = state["active"]
            .get(id)
            .filter(|s| crate::shared::formats::js_json::truthy(s))
        {
            active.insert(id.into(), seen.clone());
        }
        let from = match state["offsets"].get(id) {
            None => 0,
            Some(n) => {
                let n = n.as_f64()?;
                (n >= 0.0 && n.fract() == 0.0 && n < 9e15).then_some(n as u64)?
            }
        };
        let (found, offset) = crate::hooks::events::scan(events, id, from)?;
        offsets.insert(id.into(), json!(offset));
        for e in &found {
            let event_at = e["at"].as_str()?;
            let last = active.get(id).and_then(Value::as_str).unwrap_or_default();
            if last.is_empty() || js_cmp(event_at, last).is_gt() {
                active.insert(id.into(), json!(event_at));
            }
            if js_cmp(event_at, &since).is_lt() {
                // `event.at >= since && eventReport`: no report, but its time read.
                continue;
            }
            let Some(report) = event_report(child, e)? else {
                continue;
            };
            let said = &state["explicit"][id];
            if report["kind"] == "finished"
                && !said.is_null()
                && js_cmp(at(&report), at(said)).is_ge()
            {
                continue;
            }
            with_latest(&mut latest, &report);
            pending = add_report(&pending, report);
        }
        let ended_at = child["endedAt"].as_str().filter(|s| !s.is_empty());
        if let Some(ended_at) = ended_at
            && !ended.iter().any(|e| e == id)
        {
            ended.push(json!(id));
            if js_cmp(ended_at, &since).is_ge() {
                pending = add_report(&pending, ended_report(child)?);
            }
        }
    }
    let parent_of = |child: &str| -> Option<Option<String>> {
        let r = records.iter().find(|r| r["id"] == child)?;
        Some(r["parent"].as_str().map(str::to_owned))
    };
    let to_parent_now = |mut r: Value| -> Value {
        if let Some(Some(parent)) = parent_of(r["child"].as_str().unwrap_or_default())
            && r["parent"] != parent.as_str()
        {
            r["parent"] = json!(parent);
        }
        r
    };
    let pending: Vec<Value> = pending
        .into_iter()
        .map(|r| {
            if r["kind"] != "gate" {
                return to_parent_now(r);
            }
            let (id, parent) = (r["id"].as_str().unwrap_or_default(), r["parent"].as_str());
            match crate::sessions::board::successors::successor(
                records,
                id,
                parent.unwrap_or_default(),
            ) {
                Some(now) if Some(now.as_str()) != parent => {
                    let mut r = r;
                    r["parent"] = json!(now);
                    r["child"] = json!(now);
                    r
                }
                _ => r,
            }
        })
        .filter(|r| {
            known.contains(r["parent"].as_str().unwrap_or_default())
                && known.contains(r["child"].as_str().unwrap_or_default())
        })
        .collect();
    let kept = |map: &Value| -> Option<Map<String, Value>> {
        Some(
            map.as_object()?
                .iter()
                .filter(|(child, _)| known.contains(child.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        )
    };
    let questions: Vec<Value> = state["questions"]
        .as_array()?
        .iter()
        .cloned()
        .map(to_parent_now)
        .filter(|q| {
            known.contains(q["parent"].as_str().unwrap_or_default())
                && known.contains(q["child"].as_str().unwrap_or_default())
        })
        .collect();
    let latest = kept(&Value::Object(latest))?;
    let next = json!({
        "since": since,
        "offsets": offsets,
        "active": active,
        "ended": ended,
        "pending": pending,
        "explicit": kept(&state["explicit"])?,
        "questions": questions,
        "latest": latest,
    });
    let pending = pending.iter().map(shaped).collect::<Option<Vec<_>>>()?;
    Some((next, pending))
}

/// `claim(ids)` over `state`: the next state, and the reports taken off the pending list.
pub fn claim(mut state: Value, ids: &[String]) -> Option<(Value, Vec<Value>)> {
    let all = state["pending"].as_array()?.clone();
    let taken = |r: &Value| {
        r["uncertain"] != true
            && r["id"]
                .as_str()
                .is_some_and(|id| ids.iter().any(|i| i == id))
    };
    let claimed: Vec<Value> = all.iter().filter(|r| taken(r)).cloned().collect();
    state["pending"] = Value::Array(all.into_iter().filter(|r| !taken(r)).collect());
    Some((state, claimed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_report_of_a_kind_replaces_the_older_and_a_question_stays() {
        let r = |id: &str, kind: &str, at: &str| json!({"id": id, "child": "c", "kind": kind, "at": at});
        let pending = add_report(&[], r("a", "waiting", "1"));
        let pending = add_report(&pending, r("b", "finished", "2"));
        assert_eq!(pending.len(), 1);
        let pending = add_report(&pending, r("q", "question", "3"));
        let pending = add_report(&pending, r("c", "finished", "1"));
        let ids: Vec<&str> = pending.iter().filter_map(|p| p["id"].as_str()).collect();
        assert_eq!(ids, ["b", "q"]);
    }
}
