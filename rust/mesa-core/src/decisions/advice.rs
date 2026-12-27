//! decisions/service.ts `advise` and `checkDone`: the Decision model's automatic advice inside a
//! turn (ADR-0019), within the per-turn deadline counted from the hook's own start. `advise` gives
//! a prompt (or the saved goal) its relevance advice; `check_done` asks the evidence site when a
//! turn's reply calls the work done. Each sends nothing on a miss, an abstention, a repeat or a
//! late model; each model ask is a Decision log line.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::decisions::evaluate::{Done, How, evaluate_with, saw};
use crate::vault::map::clip;

/// PER_TURN_MS and TURN_EXIT_MS: the whole hook stays inside 3 s, its work ending 200 ms early.
const PER_TURN_MS: i64 = 3_000;
const TURN_EXIT_MS: i64 = 200;
/// The most characters of advice one event carries (`ADVICE_CHARS`).
const ADVICE_CHARS: usize = 700;
/// How far back a session's sent advice is looked for (`ADVICE_DAYS`).
const ADVICE_DAYS: i64 = 30;
/// done-check.ts's packet room: PACKET_CHARS less the claim's, and one tool output's tail.
const EVIDENCE_ROOM: usize = 4096 - 400;
const OUTPUT_TAIL: usize = 400;

/// `turnDeadline`: the seconds a model may take, from what is left of the turn's budget.
fn remaining_ms() -> i64 {
    let now = crate::shared::state::now_ms();
    let started = crate::serve::served::started_iso()
        .and_then(|at| crate::shared::formats::schema::iso_ms(&at))
        .unwrap_or(now);
    started + PER_TURN_MS - TURN_EXIT_MS - now
}

fn turn_seconds() -> u64 {
    (remaining_ms() / 1000).max(1) as u64
}

/// The model in use, or `None` when assistance is off for `session` (`off`).
fn model_for(call: &Call, session: &Map<String, Value>) -> Option<(String, bool)> {
    let (model, opted) = crate::decisions::status::model_of(call)?;
    if model == "none" {
        return None;
    }
    let dir = crate::profile::context::path_of(call, "decisions");
    let state = crate::decisions::session_decisions::read(&dir, session["id"].as_str()?)?.ok()?;
    (state.get("off") != Some(&Value::Bool(true))).then_some((model, opted))
}

/// A JS string's last `n` UTF-16 units (`slice(-n)`).
fn last_units(text: &str, n: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&units[units.len().saturating_sub(n)..])
}

/// context.ts `notePath`: the vault path a `note:` source id names.
fn note_path(id: &Value) -> Option<&str> {
    id.as_str()?.strip_prefix("note:")
}

/// `advise`: the words to send for `query` (else the saved goal), or nothing.
pub fn advise(
    call: &Call,
    session: &Map<String, Value>,
    query: Option<&str>,
    speaking: bool,
) -> Option<String> {
    if speaking && let Some(prompt) = query.filter(|q| !q.trim().is_empty()) {
        use std::time::{Duration, Instant};
        let deadline = Instant::now() + Duration::from_millis(remaining_ms().clamp(0, 500) as u64);
        if let Some(lesson) = crate::impact::lessons::recall(
            call,
            session,
            crate::sessions::start::open::without_brief(prompt),
            deadline,
        ) {
            return Some(lesson);
        }
        if remaining_ms() < 1000 {
            return None;
        }
    }
    let goal = session.get("goal").and_then(Value::as_str);
    let asked = [query, goal]
        .into_iter()
        .flatten()
        .map(crate::shared::formats::schema::js_trim)
        .find(|s| !s.is_empty())?;
    let query = crate::sessions::start::open::without_brief(asked);
    let seconds = turn_seconds();
    let (model, opted) = model_for(call, session)?;
    if crate::decisions::status::site_mode(&model, "relevance", opted).0 != "automatic" {
        return None;
    }
    let how = How {
        automatic: true,
        seconds,
    };
    let request = json!({"site": "relevance", "query": query});
    let Done::Answer(context, _) = evaluate_with(call, session, &request, false, None, &how)?
    else {
        return None;
    };
    let evaluation = &context["evaluation"];
    let sources = context["sources"].as_array()?;
    let top = sources.iter().find(|s| s["id"] == evaluation["answer"]);
    // turnAdvice: the source the model was sure of, with its excerpt, in Mesa's fixed words.
    let advice = top
        .filter(|_| evaluation["status"] == "accepted" && evaluation["answer"] != "none")
        .and_then(|top| {
            let mode = if evaluation["experimental"] == true {
                "automatic, experimental"
            } else {
                "automatic"
            };
            let words = format!(
                "Mesa decision advice for this prompt ({mode}; advice only, it never acts): {}\n{}:{} (modified {}) \"{}\": {}",
                context["advice"].as_str().unwrap_or_default(),
                top["id"].as_str().unwrap_or_default(),
                top["line"],
                top["modified"].as_str().unwrap_or_default(),
                top["title"].as_str().unwrap_or_default(),
                top["excerpt"].as_str().unwrap_or_default()
            );
            // Never mark a truncated rule as delivered.
            (words.chars().count() <= ADVICE_CHARS).then_some(words)
        });
    let id = session["id"].as_str()?;
    let log = crate::profile::context::path_of(call, "decisionLog");
    let note = top.and_then(|t| note_path(&t["id"]));
    let advised = advice.is_some();
    let repeat = advised && note.is_some_and(|n| already_sent(Path::new(&log), id, n));
    let text = advice.filter(|_| !repeat);
    if text.is_some() {
        saw(
            &crate::profile::context::path_of(call, "decisions"),
            id,
            "advice",
        )?;
    }
    // adviceEntry: the note advised when sent or held back; the prompt is never kept.
    let mut entry = Map::new();
    entry.insert("site".into(), json!("relevance"));
    entry.insert("session".into(), json!(id));
    entry.insert(
        "project".into(),
        session.get("project").cloned().unwrap_or(Value::Null),
    );
    entry.insert(
        "question".into(),
        json!("Which vault note helps this prompt?"),
    );
    entry.insert("rules".into(), Value::Null);
    let answer = note_path(&evaluation["answer"])
        .or_else(|| evaluation["answer"].as_str())
        .map_or(Value::Null, |a| json!(a));
    entry.insert("answer".into(), answer);
    entry.insert("by".into(), json!(model));
    let status = if sources.is_empty() {
        json!("skipped")
    } else {
        evaluation["status"].clone()
    };
    entry.insert("status".into(), status);
    entry.insert("changed".into(), json!(text.is_some()));
    decided(&mut entry, evaluation);
    if let Some(n) = note.filter(|_| advised) {
        entry.insert("note".into(), json!(n));
    }
    if repeat {
        entry.insert("repeat".into(), json!(true));
    }
    crate::decisions::log::append(Path::new(&log), entry);
    text
}

/// The margin and a nonzero latency an entry keeps of its evaluation.
fn decided(entry: &mut Map<String, Value>, evaluation: &Value) {
    if let Some(m) = evaluation.get("margin") {
        entry.insert("margin".into(), m.clone());
    }
    if evaluation["latencyMs"].as_f64().is_some_and(|l| l != 0.0) {
        entry.insert("latencyMs".into(), evaluation["latencyMs"].clone());
    }
}

/// `alreadySent`: whether the session's advice of the last ADVICE_DAYS sent `note`.
fn already_sent(log: &Path, session: &str, note: &str) -> bool {
    let since =
        crate::shared::state::iso(crate::shared::state::now_ms() - ADVICE_DAYS * 86_400_000);
    let filter = crate::decisions::log::Filter {
        since: Some(&since),
        session: Some(session),
        project: None,
    };
    crate::decisions::log::monthly(log, &filter).is_some_and(|lines| {
        lines.iter().any(|e| {
            e.is_decision()
                && e.text("site") == Some("relevance")
                && e.fields.get("changed") == Some(&Value::Bool(true))
                && e.text("note") == Some(note)
        })
    })
}

/// `checkDone`: when `reply`, the turn's last, calls the work done, the evidence site asked over
/// what the turn ran; the words to continue the turn with when the model is sure the evidence is
/// missing, else nothing.
pub fn check_done(call: &Call, session: &Map<String, Value>, reply: &str) -> Option<String> {
    let seconds = turn_seconds();
    let agent = session.get("agent").and_then(Value::as_str)?;
    if !crate::hooks::due::claims_done(reply) || agent == "terminal" {
        return None;
    }
    let (model, _) = model_for(call, session)?;
    // sessionTranscript: an interactive session's native transcript.
    let native = session.get("agentSessionId").and_then(Value::as_str)?;
    if session.get("kind") != Some(&json!("interactive")) {
        return None;
    }
    let file = crate::usage::readers::transcript(agent, native)??;
    let evidence = turn_evidence(&crate::agents::reading::turns::read(&file, agent)?);
    if evidence.is_empty() {
        return None;
    }
    let claim = last_units(crate::shared::formats::schema::js_trim(reply), 300);
    let request = json!({"site": "evidence", "claim": claim, "evidence": evidence});
    let how = How {
        automatic: true,
        seconds,
    };
    let Done::Answer(data, _) = evaluate_with(call, session, &request, false, None, &how)? else {
        return None;
    };
    let e = &data["evaluation"];
    let p = e["probabilities"].as_f64();
    let text = (e["status"] == "accepted" && e["answer"] == false).then(|| {
        let how: Vec<String> = [
            e["model"].as_str().unwrap_or_default().to_owned(),
            p.map_or(String::new(), |p| {
                format!("p={} that it is shown", crate::shared::formats::js_json::to_fixed(p, 2))
            }),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
        let how = if how.is_empty() { String::new() } else { format!(" ({})", how.join(", ")) };
        format!(
            "Mesa decision advice (automatic; advice only, it never acts): the Decision model{how} does not see evidence in this turn that the work is done. Before ending, run the check that shows it (the test, the command, the page) and show its output, or say plainly what is not verified yet."
        )
    });
    let id = session["id"].as_str()?;
    if text.is_some() {
        saw(
            &crate::profile::context::path_of(call, "decisions"),
            id,
            "advice",
        )?;
    }
    // doneEntry: the reply is never kept.
    let mut entry = Map::new();
    entry.insert("site".into(), json!("evidence"));
    entry.insert("session".into(), json!(id));
    entry.insert(
        "project".into(),
        session.get("project").cloned().unwrap_or(Value::Null),
    );
    entry.insert(
        "question".into(),
        json!("Does this turn show the work it calls done?"),
    );
    entry.insert("rules".into(), Value::Null);
    let answer = match e["answer"] {
        Value::Bool(true) => json!("supported"),
        Value::Bool(false) => json!("unsupported"),
        _ => Value::Null,
    };
    entry.insert("answer".into(), answer);
    entry.insert("by".into(), json!(model));
    entry.insert("status".into(), e["status"].clone());
    entry.insert("changed".into(), json!(text.is_some()));
    if let Some(m) = e.get("margin") {
        entry.insert("margin".into(), m.clone());
    }
    if let Some(p) = p {
        let probabilities = json!({"supported": crate::shared::formats::js_json::number(p), "unsupported": crate::shared::formats::js_json::number(1.0 - p)});
        entry.insert("probabilities".into(), probabilities);
    }
    if e["latencyMs"].as_f64().is_some_and(|l| l != 0.0) {
        entry.insert("latencyMs".into(), e["latencyMs"].clone());
    }
    let log = crate::profile::context::path_of(call, "decisionLog");
    crate::decisions::log::append(Path::new(&log), entry);
    text
}

/// done-check.ts `turnEvidence`: each tool call and edit after the person's last prompt, the
/// newest that fit in a packet, oldest first; empty when the turn ran none.
fn turn_evidence(turns: &crate::agents::reading::turns::Turns) -> String {
    let prompt = turns
        .messages
        .iter()
        .rposition(|m| m.role == "user" && !m.tool && !m.mid_turn);
    let lines: Vec<String> = turns
        .steps
        .iter()
        .filter(|(_, before)| prompt.is_none_or(|p| *before > p))
        .filter_map(|(step, _)| step_line(step))
        .collect();
    let mut kept = Vec::new();
    let mut room = EVIDENCE_ROOM;
    for line in lines.iter().rev() {
        let size = line.encode_utf16().count() + 1;
        if size > room {
            break;
        }
        kept.push(line.as_str());
        room -= size;
    }
    kept.reverse();
    kept.join("\n")
}

/// `stepLine`: a tool call with its target, whether it failed and its output's end; an edit.
fn step_line(step: &crate::agents::reading::turns::Step) -> Option<String> {
    use crate::agents::reading::turns::StepKind;
    match &step.kind {
        StepKind::Edit {
            path,
            added,
            removed,
            ..
        } => Some(format!("edited {path} (+{added} -{removed})")),
        StepKind::Tool {
            name,
            target,
            output,
            ..
        } => {
            let failed = if step.status == "failed" {
                " (failed)"
            } else {
                ""
            };
            let output = crate::shared::formats::schema::js_trim(output);
            let shown = if output.encode_utf16().count() > OUTPUT_TAIL {
                format!("...{}", last_units(output, OUTPUT_TAIL))
            } else {
                output.to_owned()
            };
            let tail = if shown.is_empty() {
                String::new()
            } else {
                format!("\n{shown}")
            };
            Some(format!("{name}: {}{failed}{tail}", clip(target, 200)))
        }
        StepKind::Thought { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_and_notes_as_js_does() {
        assert_eq!(last_units("abcdef", 3), "def");
        assert_eq!(last_units("ab", 3), "ab");
        assert_eq!(note_path(&json!("note:a/b.md")), Some("a/b.md"));
        assert_eq!(note_path(&json!("hub")), None);
    }
}
