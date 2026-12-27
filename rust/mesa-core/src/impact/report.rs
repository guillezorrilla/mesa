//! `impact` (impact/service.ts `impactService().report`, report.ts `impactReport`): the
//! Decision log (decisions/log.rs) and the vault's write receipts (receipts/store.rs) of the last days, as
//! Moments per session under one sentence, each session named and followed from its record and
//! hooks (impact/records.rs). A record, log line or time this port is not sure of, and paths or
//! times shared/text/collate.rs cannot order, go to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use std::collections::HashMap;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::decisions::log::{self, Entry, Filter};
use crate::impact::records::ImpactRecord;

const DAY_MS: i64 = 86_400_000;
const EMPTY_IMPACT: &str = "Nothing yet. Moments appear when Mesa catches a question, brings a note in, stops a command or keeps a note.";
const WRITE_KINDS: [&str; 3] = ["capture", "vault-change", "decision"];
const FOLDED: [&str; 5] = ["agreed", "unsure", "failed", "skipped", "repeated"];

/// lib/format.ts `counted`.
pub fn counted(n: usize, noun: &str) -> String {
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

/// A string of the Decision log (held as decision_log::Entry::text holds it) as JSON writes it.
fn js(text: &str) -> Value {
    crate::shared::formats::js_json::held_text(text)
}

/// The group's id held as the log's strings are; its name and project as JS strings.
struct Group {
    id: Option<String>,
    name: Value,
    project: Option<Value>,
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
        g.insert("id".into(), self.id.as_deref().map_or(Value::Null, js));
        g.insert("name".into(), self.name.clone());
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

/// `group`: the session's group, made on first use (named for its id, with no record); `id` and
/// `project` held as the log's strings are.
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
                name: match (record, id) {
                    (Some(r), _) => json!(r.name),
                    (None, Some(id)) => js(id),
                    (None, None) => json!("Outside a session"),
                },
                project: match record {
                    Some(r) => Some(json!(r.project)),
                    None => project.map(js),
                },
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
        if crate::shared::formats::js_json::PROTO.contains(&answer) {
            return None;
        }
        if let Some(p) = probabilities.get(answer) {
            m.insert(
                "confidence".into(),
                crate::shared::formats::yaml::number(crate::shared::formats::js_json::num(p)?)?,
            );
        }
    }
    let note = e.text("note");
    let site = e.text("site")?;
    let count = match site {
        "supervision" => {
            if answer.is_some_and(|a| crate::shared::formats::js_json::PROTO.contains(&a)) {
                return None;
            }
            m.insert("title".into(), js(&format!("Saw it was {}", words(answer))));
            if let Some(rules) = e
                .text("rules")
                .filter(|r| !r.is_empty() && Some(*r) != answer)
            {
                m.insert("rulesAlone".into(), js(rules));
            }
            m.insert("outcome".into(), placement(e, answer, record)?);
            if waiting(answer) { 0 } else { 1 }
        }
        "relevance" => {
            m.insert("title".into(), js(&brought(note, 1)));
            if let Some(note) = note.filter(|n| !n.is_empty()) {
                m.insert("notes".into(), Value::Array(vec![js(note)]));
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
            m.insert("title".into(), js(&format!("{verb}: {reason}")));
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
    let at = crate::shared::formats::schema::iso_ms(e.at())?;
    if waiting(answer) {
        let Some(next) = record.prompts.iter().find(|p| p.as_str() > e.at()) else {
            return Some(Value::Null);
        };
        let ms = crate::shared::formats::schema::iso_ms(next)? - at;
        // Math.round, then no less than 0.
        let minutes = ((ms as f64 / 60_000.0 + 0.5).floor() as i64).max(0);
        let text = format!("You answered {minutes} min later");
        return Some(json!({"kind": "answered", "minutes": minutes, "text": text}));
    }
    for (when, state) in &record.hook_states {
        if when.as_str() > e.at()
            && crate::shared::formats::schema::iso_ms(when)? <= at + 10 * 60_000
        {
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

/// `namesNote`: whether `input` names `note` (held as the log's strings are) as a whole path, no
/// path character around it. `input` is JSON text, which holds no lone surrogate.
fn names_note(input: &str, note: &str) -> bool {
    let Some(note) = crate::shared::formats::js_json::held_plain(note) else {
        return false;
    };
    let note = note.as_str();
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
pub(crate) fn written_notes(r: &crate::receipts::store::Receipt) -> Option<Vec<String>> {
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
) -> Option<Vec<crate::receipts::store::Receipt>> {
    // File names start with the UTC start time, compact: the first older one ends the list.
    let from: String = since[..19]
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect::<String>()
        + "Z";
    let mut found = Vec::new();
    for path in crate::receipts::store::files(vault)? {
        let name = path.rsplit('/').next()?;
        if name.get(..from.len())? < from.as_str() {
            break;
        }
        let r = crate::receipts::store::read(vault, &path)?;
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

pub fn report(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let days = match call.values.value("days") {
        None => 7,
        Some(days) if crate::cli::checks::whole_number(days) => {
            // INFALLIBLE: whole_number keeps it to 2^53, well inside i64.
            crate::shared::formats::schema::js_trim(days)
                .parse::<i64>()
                .expect("a whole number")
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
        && let Err(code) = crate::projects::registry::open_project(call, project)
    {
        return Some(code);
    }
    let sessions = crate::profile::context::path_of(call, "sessions");
    if let Some(session) = session {
        // store.get: an unknown id is not_found; a record that does not read is the original's.
        if let Some(code) = crate::sessions::record::lookups::session(call, session) {
            return Some(code);
        }
        if let Err(failure) = crate::sessions::record::store::record(Path::new(&sessions), session)
        {
            return Some(failure.answer(json));
        }
    }
    // `new Date(now - days * DAY).toISOString()`: past Date's range it throws.
    let since_ms = days
        .checked_mul(DAY_MS)
        .and_then(|back| crate::shared::state::now_ms().checked_sub(back))
        .filter(|ms| *ms >= -8_640_000_000_000_000);
    let Some(since_ms) = since_ms else {
        return Some(fail(json, "internal", "Invalid time value"));
    };
    let since = crate::shared::state::iso(since_ms);
    let dir = crate::profile::context::path_of(call, "decisionLog");
    let filter = Filter {
        since: Some(&since),
        session,
        project,
    };
    let entries = crate::decisions::log::read(Path::new(&dir), &filter)?;
    // configIfAny: no config, no receipts.
    let config = match crate::profile::config::read(Path::new(&crate::profile::context::path_of(
        call, "config",
    ))) {
        Ok(config) => config,
        Err(failure) => return Some(failure.answer(json)),
    };
    let vault = config.as_ref().and_then(|c| c["vault"].as_str());
    let profile = crate::profile::context::current(call);
    let receipts = match vault {
        Some(vault) if Path::new(vault).exists() => {
            receipts(Path::new(vault), &since, &profile, session, project)?
        }
        _ => Vec::new(),
    };
    let held = crate::shared::formats::js_json::hold;
    // The sessions they name that have a record: its name, prompts and hooks. A record's id is a
    // session id (profile::is_session_id), so one held with an escape names none.
    let receipt_sessions: Vec<String> = receipts
        .iter()
        .filter_map(|r| r.fields.get("session").and_then(Value::as_str).map(held))
        .collect();
    let named: Vec<&str> = entries
        .iter()
        .filter_map(|e| e.text("session"))
        .chain(receipt_sessions.iter().map(String::as_str))
        .filter(|id| crate::shared::formats::js_json::held_plain(id).as_deref() == Some(*id))
        .collect();
    let events = crate::profile::context::path_of(call, "events");
    let records =
        crate::impact::records::gather(&named, Path::new(&sessions), Path::new(&events), vault)?;

    let mut groups: Vec<Group> = Vec::new();
    let mut summary = [0usize; 6];
    let history = log::marks(Path::new(&dir), project)?;
    let mut marks: HashMap<_, _> = super::lessons::latest(&history).collect();
    for (id, legacy) in super::lessons::latest(&entries) {
        marks.entry(id).or_insert(legacy);
    }
    let mut eligible = HashMap::new();
    let mut scan = super::lessons::Eligibility::default();
    // The UI renders Moments oldest first. Spend the privacy budget on recent feedback first.
    let mut check = |mark: &Entry| {
        mark.text("mark").is_some_and(|reason| reason != "helpful")
            && mark.text("lesson").is_none()
            && mark.text("project").is_some_and(|p| {
                let session = mark.text("session");
                *eligible
                    .entry((session.map(str::to_owned), p.to_owned()))
                    .or_insert_with(|| {
                        super::lessons::can_remember(Path::new(&sessions), session, p, &mut scan)
                    })
            })
    };
    for (_, mark) in super::lessons::latest(&history) {
        if session.is_none_or(|s| mark.text("session") == Some(s)) {
            check(mark);
        }
    }
    let mut apply = |moment: &mut Map<String, Value>, id: &str| {
        if let Some(mark) = marks.get(id)
            && let Some(reason) = mark.text("mark")
        {
            moment.insert("marked".into(), json!(reason));
            if let Some(path) = mark.text("lesson") {
                moment.insert("lesson".into(), json!(path));
            }
            if check(mark) {
                moment.insert("lessonProject".into(), json!(mark.text("project")));
            }
            if reason == "outdated"
                && let Some(path) = moment.get("notes").and_then(|notes| notes[0].as_str())
                && marks.values().any(|e| {
                    e.text("lesson") == Some(path)
                        && vault.is_some_and(|v| super::lessons::current(v, e).is_some())
                })
            {
                moment.insert("replaces".into(), json!(path));
            }
            return reason != "helpful";
        }
        false
    };
    let mut opened: Vec<&Entry> = Vec::new();
    let mut decisions: Vec<&Entry> = Vec::new();
    for e in &entries {
        match e.status() {
            "opened" => opened.push(e),
            "marked" => {}
            _ => decisions.push(e),
        }
    }
    for e in decisions.into_iter().rev() {
        let g = group(&mut groups, &records, e.text("session"), e.text("project"));
        // `if (e.by !== 'rules') model = e.by`
        match e.text("by") {
            Some("rules") => {}
            by => g.model = by.map(str::to_owned),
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
                m["site"] == "relevance" && m.get("notes").and_then(|n| n.get(0)) == Some(&js(note))
            })
        {
            let count = same.get("promptCount").and_then(Value::as_u64).unwrap_or(1) + 1;
            same.insert("promptCount".into(), json!(count));
            same.insert("title".into(), js(&brought(Some(note), count)));
            continue;
        }
        let record = e.text("session").and_then(|s| records.get(s));
        let (mut moment, count) = log_moment(e, record, &opened)?;
        if !apply(&mut moment, e.text("id")?) {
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
        if !apply(&mut moment, &held(&r.id)) {
            summary[5] += notes.len();
        }
        let field = |k: &str| r.fields.get(k).and_then(Value::as_str).map(held);
        group(
            &mut groups,
            &records,
            field("session").as_deref(),
            field("project").as_deref(),
        )
        .moments
        .push(moment);
    }
    let at = |m: &Map<String, Value>| m["at"].as_str().unwrap_or_default().to_owned();
    let cmp = crate::shared::text::collate::locale_cmp;
    for g in &mut groups {
        g.moments.sort_by(|a, b| cmp(&at(a), &at(b)));
    }
    let sessions = groups
        .iter()
        .filter(|g| {
            g.moments
                .iter()
                .any(|m| m.get("marked").is_none_or(|v| v == "helpful"))
        })
        .count();
    let last = |g: &Group| g.moments.last().map(at).unwrap_or_default();
    groups.sort_by(|a, b| cmp(&last(b), &last(a)));

    let sentence = sentence(&summary, sessions, days, project);
    let mut text = vec![sentence.clone()];
    for g in &groups {
        text.push(String::new());
        let shown = g
            .project
            .as_ref()
            .and_then(crate::shared::formats::js_json::lossy)
            .filter(|p| !p.is_empty());
        text.push(format!(
            "{}{}",
            crate::shared::formats::js_json::lossy(&g.name).unwrap_or_default(),
            shown.map_or(String::new(), |p| format!(" ({p})"))
        ));
        for m in &g.moments {
            let clock = match crate::receipts::store::when(&at(m))? {
                Some((_, clock)) => clock,
                None => return None,
            };
            let rules = m
                .get("rulesAlone")
                .and_then(crate::shared::formats::js_json::lossy);
            let then = m["outcome"]["text"].as_str();
            text.push(format!(
                "  {clock}  {}{}{}",
                crate::shared::formats::js_json::lossy(&m["title"]).unwrap_or_default(),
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
    if let Some(vault) = vault {
        let failures = super::failures::groups(call, vault, &filter, &history, None);
        // The source can age out of the period or lose its transcript. Keep Undo reachable.
        let retained:Vec<_>=super::lessons::latest(&history)
            .filter(|(id,m)|m.text("lesson").is_some()
                && session.is_none_or(|s|m.text("session")==Some(s))
                && !failures.iter().any(|f|f["remembered"]==*id)
                && !groups.iter().flat_map(|g|&g.moments).any(|moment|moment["id"]==*id)
            )
            .map(|(id,m)|json!({"source":id,"project":m.text("project"),"when":m.text("when"),"lesson":m.text("lesson"),
                "unavailable":super::lessons::current(vault,m).is_none()})).collect();
        if !retained.is_empty() {
            data.insert("lessons".into(), Value::Array(retained));
        }
        if !failures.is_empty() {
            for f in &failures {
                text.push(format!(
                    "{} failures: {} ({}) in {} [{}]",
                    f["count"], f["operation"], f["reason"], f["project"], f["id"]
                ));
            }
            data.insert("failures".into(), json!(failures));
        }
    }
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
