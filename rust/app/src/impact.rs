//! `impact` and `impact mark` (impact/service.ts `impactService`, report.ts `impactReport`): the
//! Decision log (decision_log.rs) and the vault's write receipts (receipts.rs) of the last days, as
//! Moments per session under one sentence, each session named and followed from its record and
//! hooks (impact_records.rs). A record, log line or time this port is not sure of, and paths or
//! times collate.rs cannot order, go to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use std::collections::HashMap;

use crate::decision_log::{Entry, Filter};
use crate::dispatch::Call;
use crate::impact_records::ImpactRecord;
use crate::output::{fail, say_data, usage_error};

const DAY_MS: i64 = 86_400_000;
const EMPTY_IMPACT: &str = "Nothing yet. Moments appear when Mesa catches a question, brings a note in, stops a command or keeps a note.";
const WRITE_KINDS: [&str; 3] = ["capture", "vault-change", "decision"];
const FOLDED: [&str; 5] = ["agreed", "unsure", "failed", "skipped", "repeated"];
/// Object.prototype's names: a lookup of one in a JS record finds a function, not `undefined`.
const PROTO: [&str; 12] = [
    "constructor",
    "toString",
    "toLocaleString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// lib/format.ts `counted`.
fn counted(n: usize, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

/// `DECIDERS`.
fn decider(by: &str) -> &'static str {
    match by {
        "jev" => "Jev",
        "clef" => "CLEF",
        _ => "Rules",
    }
}

/// `words`: a state the model placed, in a person's words.
fn words(state: Option<&str>) -> String {
    let Some(state) = state else {
        return "unknown".into();
    };
    match state {
        "waiting-question" => "waiting on your answer",
        "waiting-permission" => "waiting for your permission",
        other => other,
    }
    .into()
}

fn waiting(state: Option<&str>) -> bool {
    matches!(state, Some("waiting-question" | "waiting-permission"))
}

struct Group {
    id: Option<String>,
    name: String,
    project: Option<String>,
    moments: Vec<Map<String, Value>>,
    folded: [usize; 5],
    model: Option<String>,
}

impl Group {
    fn json(&self) -> Value {
        let folded: Map<String, Value> = FOLDED
            .iter()
            .zip(self.folded)
            .map(|(k, n)| (k.to_string(), json!(n)))
            .collect();
        let mut g = Map::new();
        g.insert("id".into(), json!(self.id));
        g.insert("name".into(), json!(self.name));
        g.insert("project".into(), json!(self.project));
        g.insert("moments".into(), json!(self.moments));
        g.insert("folded".into(), Value::Object(folded));
        if let Some(model) = &self.model {
            g.insert("model".into(), json!(model));
        }
        Value::Object(g)
    }

    /// `foldedText`.
    fn folded_text(&self) -> Option<String> {
        let [agreed, unsure, failed, skipped, repeated] = self.folded;
        let model = self.model.as_deref().map_or("the model", decider);
        let parts: Vec<String> = [
            (agreed > 0).then(|| {
                format!(
                    "{} where {model} agreed with the rules",
                    counted(agreed, "check")
                )
            }),
            (unsure > 0).then(|| format!("{unsure} unsure")),
            (failed > 0).then(|| format!("{failed} with no answer")),
            (skipped > 0).then(|| format!("{} with no matching note", counted(skipped, "prompt"))),
            (repeated > 0)
                .then(|| format!("{} whose note it already had", counted(repeated, "prompt"))),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!parts.is_empty()).then(|| format!("+ {}", parts.join(", ")))
    }
}

/// `group`: the session's group, made on first use (named for its id, with no record).
fn group<'a>(
    groups: &'a mut Vec<Group>,
    records: &HashMap<String, ImpactRecord>,
    id: Option<&str>,
    project: Option<&str>,
) -> &'a mut Group {
    let at = match groups.iter().position(|g| g.id.as_deref() == id) {
        Some(at) => at,
        None => {
            let record = id.and_then(|id| records.get(id));
            groups.push(Group {
                id: id.map(str::to_owned),
                name: record
                    .map_or(id.unwrap_or("Outside a session"), |r| &r.name)
                    .to_owned(),
                project: record
                    .map(|r| r.project.as_str())
                    .or(project)
                    .map(str::to_owned),
                moments: Vec::new(),
                folded: [0; 5],
                model: None,
            });
            groups.len() - 1
        }
    };
    &mut groups[at]
}

fn outcome(kind: &str, text: &str) -> Value {
    json!({"kind": kind, "text": text})
}

fn brought(note: Option<&str>, count: u64) -> String {
    let into = if count > 1 {
        format!("{count} prompts")
    } else {
        "the prompt".into()
    };
    format!("Brought {} into {into}", note.unwrap_or("undefined"))
}

/// `logMoment`: the Moment, and the summary count it adds to (an index into caught, corrected,
/// notesIn, checked, stopped).
fn log_moment(
    e: &Entry,
    record: Option<&ImpactRecord>,
    opened: &[&Entry],
) -> Option<(Map<String, Value>, usize)> {
    let answer = e.text("answer");
    let mut m = Map::new();
    for key in ["id", "at", "site", "question", "by"] {
        m.insert(key.into(), e.fields.get(key)?.clone());
    }
    if let Some(answer) = answer.filter(|a| !a.is_empty())
        && let Some(probabilities) = e.fields.get("probabilities")
    {
        if PROTO.contains(&answer) {
            return None;
        }
        if let Some(p) = probabilities.get(answer) {
            m.insert("confidence".into(), crate::yaml::number(p.as_f64()?)?);
        }
    }
    let note = e.text("note");
    let site = e.text("site")?;
    let count = match site {
        "supervision" => {
            if answer.is_some_and(|a| PROTO.contains(&a)) {
                return None;
            }
            m.insert(
                "title".into(),
                json!(format!("Saw it was {}", words(answer))),
            );
            if let Some(rules) = e
                .text("rules")
                .filter(|r| !r.is_empty() && Some(*r) != answer)
            {
                m.insert("rulesAlone".into(), json!(rules));
            }
            m.insert("outcome".into(), placement(e, answer, record)?);
            if waiting(answer) { 0 } else { 1 }
        }
        "relevance" => {
            m.insert("title".into(), json!(brought(note, 1)));
            if let Some(note) = note {
                m.insert("notes".into(), json!([note]));
            }
            // noteOutcome: opened after the advice, by the Vault server or a tool input naming it.
            let seen = opened.iter().any(|o| {
                o.text("session") == e.text("session") && o.text("note") == note && o.at() >= e.at()
            }) || note.is_some_and(|n| {
                !n.is_empty()
                    && record.is_some_and(|r| {
                        r.tool_inputs
                            .iter()
                            .any(|(at, input)| at.as_str() >= e.at() && names_note(input, n))
                    })
            });
            let found = if seen {
                outcome("opened", "The agent opened the note")
            } else if record.is_some_and(|r| r.ended) {
                outcome("not-opened", "Sent as an excerpt, never opened")
            } else {
                Value::Null
            };
            m.insert("outcome".into(), found);
            2
        }
        "evidence" => {
            m.insert(
                "title".into(),
                json!("Asked for proof before calling it done"),
            );
            m.insert("outcome".into(), Value::Null);
            3
        }
        _ => {
            let verb = if answer == Some("block") {
                "Stopped"
            } else {
                "Asked first"
            };
            let reason = e.text("reason").unwrap_or("the guardrail");
            m.insert("title".into(), json!(format!("{verb}: {reason}")));
            let found = if e.status() == "overridden" {
                let how = e.text("override").unwrap_or("undefined");
                outcome("overridden", &format!("You went ahead ({how})"))
            } else {
                outcome("not-overridden", "You did not override it")
            };
            m.insert("outcome".into(), found);
            4
        }
    };
    Some((m, count))
}

/// `placementOutcome`: the person's next prompt after a wait, else a hook's state within ten
/// minutes; `None` for a time this cannot place.
fn placement(e: &Entry, answer: Option<&str>, record: Option<&ImpactRecord>) -> Option<Value> {
    let Some(record) = record else {
        return Some(Value::Null);
    };
    let at = crate::records::utc_ms(e.at())?;
    if waiting(answer) {
        let Some(next) = record.prompts.iter().find(|p| p.as_str() > e.at()) else {
            return Some(Value::Null);
        };
        let ms = crate::records::utc_ms(next)? - at;
        // Math.round, then no less than 0.
        let minutes = ((ms as f64 / 60_000.0 + 0.5).floor() as i64).max(0);
        let text = format!("You answered {minutes} min later");
        return Some(json!({"kind": "answered", "minutes": minutes, "text": text}));
    }
    for (when, state) in &record.hook_states {
        if when.as_str() > e.at() && crate::records::utc_ms(when)? <= at + 10 * 60_000 {
            return Some(if Some(*state) == answer {
                outcome("hook-agreed", "A hook agreed later")
            } else {
                outcome(
                    "hook-disagreed",
                    &format!("A hook said {} later", words(Some(state))),
                )
            });
        }
    }
    Some(Value::Null)
}

/// `namesNote`: whether `input` names `note` as a whole path, no path character around it.
fn names_note(input: &str, note: &str) -> bool {
    let path_char =
        |b: Option<&u8>| b.is_some_and(|b| b.is_ascii_alphanumeric() || b"_./-".contains(b));
    let bytes = input.as_bytes();
    let mut from = 0;
    while let Some(found) = input.get(from..).and_then(|rest| rest.find(note)) {
        let i = from + found;
        let before = i.checked_sub(1).and_then(|j| bytes.get(j));
        if !path_char(before) && !path_char(bytes.get(i + note.len())) {
            return true;
        }
        from = i + input[i..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// `writtenNotes`: the notes a receipt wrote to the vault, else none.
fn written_notes(r: &crate::receipts::Receipt) -> Option<Vec<String>> {
    if r.status != "ok" {
        return Some(Vec::new());
    }
    Some(match r.kind.as_deref() {
        Some("capture") => match r.outputs.get("notes") {
            // String(note) of anything but text is the original's.
            Some(Value::Array(notes)) => notes
                .iter()
                .map(|n| n.as_str().map(str::to_owned))
                .collect::<Option<_>>()?,
            _ => Vec::new(),
        },
        Some("vault-change" | "decision") => match r.outputs.get("target") {
            Some(Value::String(target)) => vec![target.clone()],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    })
}

/// The vault's write receipts as `listReceipts` filters them for the report, newest first.
fn receipts(
    vault: &Path,
    since: &str,
    profile: &str,
    session: Option<&str>,
    project: Option<&str>,
) -> Option<Vec<crate::receipts::Receipt>> {
    // File names start with the UTC start time, compact: the first older one ends the list.
    let from: String = since[..19]
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect::<String>()
        + "Z";
    let mut found = Vec::new();
    for path in crate::receipts::files(vault)? {
        let name = path.rsplit('/').next()?;
        if name.get(..from.len())? < from.as_str() {
            break;
        }
        let r = crate::receipts::read(vault, &path)?;
        let field = |k: &str| r.fields.get(k).and_then(Value::as_str);
        if session.is_some_and(|s| field("session") != Some(s))
            || project.is_some_and(|p| field("project") != Some(p))
            || !r.kind.as_deref().is_some_and(|k| WRITE_KINDS.contains(&k))
            || field("profile") != Some(profile)
            || r.started.as_str() < since
        {
            continue;
        }
        found.push(r);
    }
    Some(found)
}

/// `localeCompare` where collate.rs is sure of it.
fn ordered(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    crate::collate::locale_cmp(a, b)
}

pub fn report(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let days = match call.values.value("days") {
        None => 7,
        Some(days) if crate::checks::whole_number(days) => {
            crate::schema::js_trim(days).parse::<i64>().ok()?
        }
        Some(days) => {
            return Some(usage_error(
                json,
                &format!("--days must be a whole number, not {days}"),
            ));
        }
    };
    let project = call.values.value("project").filter(|p| !p.is_empty());
    let session = call.values.value("session").filter(|s| !s.is_empty());
    if let Some(project) = project
        && let Err(code) = crate::projects::opened(call, project)?
    {
        return Some(code);
    }
    let sessions = crate::profile::path(call, "sessions")?;
    if let Some(session) = session {
        // store.get: an unknown id is not_found; a record that does not read is the original's.
        if let Some(code) = crate::lookups::session(call, session) {
            return Some(code);
        }
        crate::records::get(Path::new(&sessions), session)?;
    }
    let since_ms = crate::state::now_ms().checked_sub(days.checked_mul(DAY_MS)?)?;
    if since_ms < 0 {
        return None;
    }
    let since = crate::state::iso(since_ms);
    let dir = crate::profile::path(call, "decisionLog")?;
    let filter = Filter {
        since: Some(&since),
        session,
        project,
    };
    let entries = crate::decision_log::read(Path::new(&dir), &filter)?;
    // configIfAny: no config, no receipts.
    let config = crate::config::load(Path::new(&crate::profile::path(call, "config")?))?;
    let vault = config.as_ref().and_then(|c| c["vault"].as_str());
    let profile = crate::profile::name(call)?;
    let receipts = match vault {
        Some(vault) if Path::new(vault).exists() => {
            receipts(Path::new(vault), &since, &profile, session, project)?
        }
        _ => Vec::new(),
    };
    // The sessions they name that have a record: its name, prompts and hooks.
    let named: Vec<&str> = entries
        .iter()
        .filter_map(|e| e.text("session"))
        .chain(
            receipts
                .iter()
                .filter_map(|r| r.fields.get("session").and_then(Value::as_str)),
        )
        .collect();
    let events = crate::profile::path(call, "events")?;
    let records =
        crate::impact_records::gather(&named, Path::new(&sessions), Path::new(&events), vault)?;

    let mut groups: Vec<Group> = Vec::new();
    let mut summary = [0usize; 6];
    let mut marks: Vec<(&str, Option<&str>)> = Vec::new();
    let mut opened: Vec<&Entry> = Vec::new();
    let mut decisions: Vec<&Entry> = Vec::new();
    for e in &entries {
        match e.status() {
            "opened" => opened.push(e),
            "marked" => {
                let moment = e.text("moment")?;
                if !marks.iter().any(|(m, _)| *m == moment) {
                    marks.push((moment, e.text("mark")));
                }
            }
            _ => decisions.push(e),
        }
    }
    let mark_of = |id: &str| {
        marks
            .iter()
            .find(|(m, _)| *m == id)
            .and_then(|(_, mark)| *mark)
    };
    for e in decisions.into_iter().rev() {
        let g = group(&mut groups, &records, e.text("session"), e.text("project"));
        let by = e.text("by")?;
        if by != "rules" {
            g.model = Some(by.to_owned());
        }
        if e.fields.get("changed") != Some(&Value::Bool(true)) {
            let key = if e.fields.get("repeat") == Some(&Value::Bool(true)) {
                4
            } else if e.text("site") == Some("relevance") && e.status() == "accepted" {
                3
            } else {
                match e.status() {
                    "abstained" => 1,
                    "unavailable" => 2,
                    "skipped" => 3,
                    _ => 0,
                }
            };
            g.folded[key] += 1;
            continue;
        }
        let note = e.text("note");
        if e.text("site") == Some("relevance")
            && let Some(note) = note
            && let Some(same) = g.moments.iter_mut().find(|m| {
                m["site"] == "relevance"
                    && m.get("notes").and_then(|n| n.get(0)) == Some(&json!(note))
            })
        {
            let count = same.get("promptCount").and_then(Value::as_u64).unwrap_or(1) + 1;
            same.insert("promptCount".into(), json!(count));
            same.insert("title".into(), json!(brought(Some(note), count)));
            continue;
        }
        let record = e.text("session").and_then(|s| records.get(s));
        let (mut moment, count) = log_moment(e, record, &opened)?;
        let mark = mark_of(e.text("id")?);
        if let Some(mark) = mark {
            moment.insert("marked".into(), json!(mark));
        } else {
            summary[count] += 1;
        }
        g.moments.push(moment);
    }
    for r in &receipts {
        let notes = written_notes(r)?;
        if notes.is_empty() {
            continue;
        }
        let capture = r.kind.as_deref() == Some("capture");
        let title = if capture {
            format!("Kept {} when it ended", counted(notes.len(), "note"))
        } else {
            format!("Saved {}", notes[0])
        };
        let mut moment = Map::new();
        moment.insert("id".into(), json!(r.id));
        moment.insert("at".into(), json!(r.started));
        moment.insert("site".into(), json!("vault"));
        moment.insert(
            "question".into(),
            json!("What should the vault keep from this session?"),
        );
        moment.insert("title".into(), json!(title));
        moment.insert("by".into(), json!("rules"));
        moment.insert("notes".into(), json!(notes));
        moment.insert("outcome".into(), Value::Null);
        if let Some(mark) = mark_of(&r.id) {
            moment.insert("marked".into(), json!(mark));
        } else {
            summary[5] += notes.len();
        }
        let field = |k: &str| r.fields.get(k).and_then(Value::as_str);
        group(&mut groups, &records, field("session"), field("project"))
            .moments
            .push(moment);
    }
    // Every time compared below must collate; then the sorts are sure.
    let at = |m: &Map<String, Value>| m["at"].as_str().unwrap_or_default().to_owned();
    for g in &groups {
        for m in &g.moments {
            ordered(&at(m), "")?;
        }
    }
    let cmp = |a: &str, b: &str| ordered(a, b).unwrap_or(std::cmp::Ordering::Equal);
    for g in &mut groups {
        g.moments.sort_by(|a, b| cmp(&at(a), &at(b)));
    }
    let sessions = groups
        .iter()
        .filter(|g| g.moments.iter().any(|m| !m.contains_key("marked")))
        .count();
    let last = |g: &Group| g.moments.last().map(at).unwrap_or_default();
    groups.sort_by(|a, b| cmp(&last(b), &last(a)));

    let sentence = sentence(&summary, sessions, days, project);
    let mut text = vec![sentence.clone()];
    for g in &groups {
        text.push(String::new());
        let shown = g.project.as_deref().filter(|p| !p.is_empty());
        text.push(format!(
            "{}{}",
            g.name,
            shown.map_or(String::new(), |p| format!(" ({p})"))
        ));
        for m in &g.moments {
            let clock = match crate::receipts::when(&at(m))? {
                Some((_, clock)) => clock,
                None => return None,
            };
            let rules = m.get("rulesAlone").and_then(Value::as_str);
            let then = m["outcome"]["text"].as_str();
            text.push(format!(
                "  {clock}  {}{}{}",
                m["title"].as_str()?,
                rules.map_or(String::new(), |r| format!(" (rules: {r})")),
                then.map_or(String::new(), |t| format!(". {t}")),
            ));
        }
        if let Some(line) = g.folded_text() {
            text.push(format!("  {line}"));
        }
    }
    let mut data = Map::new();
    data.insert("days".into(), json!(days));
    data.insert("since".into(), json!(since));
    if let Some(project) = project {
        data.insert("project".into(), json!(project));
    }
    if let Some(session) = session {
        data.insert("session".into(), json!(session));
    }
    let names = [
        "caught",
        "corrected",
        "notesIn",
        "checked",
        "stopped",
        "kept",
    ];
    let mut counts: Map<String, Value> = names
        .iter()
        .zip(summary)
        .map(|(k, n)| (k.to_string(), json!(n)))
        .collect();
    counts.insert("sessions".into(), json!(sessions));
    data.insert("summary".into(), Value::Object(counts));
    data.insert("sentence".into(), json!(sentence));
    data.insert("sessions".into(), groups.iter().map(Group::json).collect());
    Some(say_data(json, &Value::Object(data), &text.join("\n")))
}

/// `impactSentence`.
fn sentence(s: &[usize; 6], sessions: usize, days: i64, project: Option<&str>) -> String {
    let parts: Vec<String> = [
        (s[0] > 0).then(|| format!("caught {} the rules missed", counted(s[0], "question"))),
        (s[1] > 0).then(|| format!("corrected {}", counted(s[1], "session state"))),
        (s[2] > 0).then(|| format!("brought {} into prompts", counted(s[2], "vault note"))),
        (s[3] > 0).then(|| {
            format!(
                "asked for proof {} work was called done",
                counted(s[3], "time")
            )
        }),
        (s[4] > 0).then(|| format!("stopped {}", counted(s[4], "risky command"))),
        (s[5] > 0).then(|| format!("kept {}", counted(s[5], "note"))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let Some((tail, head)) = parts.split_last() else {
        return EMPTY_IMPACT.into();
    };
    let list = if head.is_empty() {
        tail.clone()
    } else {
        format!("{} and {tail}", head.join(", "))
    };
    let days = counted(usize::try_from(days).unwrap_or(usize::MAX), "day");
    let within = project.map_or(String::new(), |p| format!(" in {p}"));
    format!(
        "In the last {days}{within}, Mesa {list}, across {}.",
        counted(sessions, "session")
    )
}

/// `impact mark`: `momentOf`, then one `marked` line appended to the Decision log.
pub fn mark(call: &Call) -> Option<ExitCode> {
    let moment = call.one("moment")?;
    let dir = crate::profile::path(call, "decisionLog")?;
    let none = Filter {
        since: None,
        session: None,
        project: None,
    };
    let entries = crate::decision_log::read(Path::new(&dir), &none)?;
    let line = entries.iter().find(|e| {
        e.is_decision()
            && e.text("id") == Some(moment)
            && e.fields.get("changed") == Some(&Value::Bool(true))
    });
    let (session, project) = match line {
        Some(e) => (
            e.fields.get("session")?.clone(),
            e.fields.get("project")?.clone(),
        ),
        None => {
            let config = match crate::config::open(call)? {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            let vault = Path::new(config["vault"].as_str()?);
            let named = format!("-{moment}.md");
            let file = crate::receipts::files(vault)?
                .into_iter()
                .find(|p| p.ends_with(&named));
            let receipt = match file {
                Some(path) => Some(crate::receipts::read(vault, &path)?),
                None => None,
            };
            // A receipt is a Moment only when it wrote notes to the vault.
            let wrote = match &receipt {
                Some(r) => !written_notes(r)?.is_empty(),
                None => false,
            };
            let (Some(r), true) = (receipt, wrote) else {
                let message = format!("no Moment with id {moment}; see mesa impact --json");
                return Some(fail(call.json, "not_found", &message));
            };
            let field = |k: &str| r.fields.get(k).cloned().unwrap_or(Value::Null);
            (field("session"), field("project"))
        }
    };
    let undo = call.values.given("undo");
    let mark = if undo {
        Value::Null
    } else {
        json!("not-right")
    };
    let ms = crate::state::now_ms();
    let at = crate::state::iso(ms);
    let mut line = Map::new();
    line.insert("id".into(), json!(crate::receipt_write::ulid(ms)?));
    line.insert("at".into(), json!(at));
    line.insert("session".into(), session);
    line.insert("project".into(), project);
    line.insert("status".into(), json!("marked"));
    line.insert("moment".into(), json!(moment));
    line.insert("mark".into(), mark.clone());
    // Best effort, as core's append: a log that cannot be written never fails the mark.
    let _ = append(Path::new(&dir), &at[..7], &Value::Object(line).to_string());
    let text = if undo {
        format!("cleared the mark on {moment}")
    } else {
        format!("marked {moment} not right")
    };
    Some(say_data(
        call.json,
        &json!({"moment": moment, "mark": mark}),
        &text,
    ))
}

/// `decisionLog.append`: the folder made 0700, one line appended to `<YYYY-MM>.jsonl` (0600 new).
fn append(dir: &Path, month: &str, line: &str) -> Option<()> {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .ok()?;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(dir.join(format!("{month}.jsonl")))
        .ok()?;
    file.write_all(format!("{line}\n").as_bytes()).ok()
}
