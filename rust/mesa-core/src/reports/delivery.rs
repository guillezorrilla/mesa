//! Child reports on their way to a parent (reports/report-delivery.ts over reports.ts): each
//! child's news collected with its hold (`heldUntil`, `isQuiet`), the ones due now (`dueNow`),
//! and a parent's own at its turn's end (`reportsAtTurnEnd`). reports/prompt.rs words them.

use std::path::Path;

use serde_json::{Value, json};

use crate::reports::ledger;
use crate::reports::prompt::{prompt, text};
use crate::sessions::input::handoff::{self, Outcome};
use crate::sessions::input::queue::CONTEXT_CHARS;

/// reports.ts `QUIET_HOLD_SECONDS`.
const QUIET_HOLD_SECONDS: f64 = 900.0;
/// The longest a `done` report waits for its siblings, from when it was made.
const DONE_HOLD_SECONDS: f64 = 120.0;
/// How much of a parent's hook log, from its end, tells how its last turn went.
const LOG_TAIL: u64 = 256 << 10;
/// How long a parent's news waits for the person to answer its question.
const QUESTION_HOLD_SECONDS: f64 = 900.0;

/// `Date.parse` of a time core writes: NaN for none or an empty one; `None` for a text this port
/// does not read as Date.parse does.
fn parsed(at: Option<&str>) -> Option<f64> {
    match at {
        None | Some("") => Some(f64::NAN),
        Some(at) => Some(crate::shared::formats::schema::iso_ms(at)? as f64),
    }
}

/// `Math.max`: NaN when either is.
fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `heldUntil`: when a held report may go out alone, if it is held at `now`.
fn held_until(
    report: &Value,
    last: Option<&str>,
    hold: f64,
    now: f64,
    quiet: bool,
) -> Option<Option<String>> {
    if hold <= 0.0 || (report["kind"] != "finished" && !quiet) {
        return Some(None);
    }
    let seconds = if quiet {
        hold.max(QUIET_HOLD_SECONDS)
    } else {
        hold
    };
    let at = report["at"].as_str();
    let idle_since = js_max(parsed(at)?, parsed(last.or(at))?);
    let until = idle_since + seconds * 1000.0;
    Some((until > now).then(|| crate::shared::state::iso(until.trunc() as i64)))
}

/// When a `done` report may go out alone, if it is held at `now`: while another child of its
/// parent works, unless a child of the parent waits on a person (`prompted`) or the parent's turn
/// ended since. The state is the record's own, so a stale one holds it no longer than the limit.
fn done_held_until(
    report: &Value,
    records: &[Value],
    prompted: &[Value],
    events: &Path,
    hold: f64,
    now: f64,
) -> Option<Option<String>> {
    let parent = &report["parent"];
    let sibling_works = records.iter().any(|r| {
        r["parent"] == *parent
            && r["id"] != report["child"]
            && ledger::reports_to_parent(r)
            && !crate::shared::formats::js_json::truthy(&r["endedAt"])
            && r["lastState"]["state"] == "working"
    });
    let at = parsed(report["at"].as_str())?;
    let until = at + hold.min(DONE_HOLD_SECONDS) * 1000.0;
    let held = until > now
        && sibling_works
        && !prompted.contains(parent)
        && turn_ended(events, parent.as_str()?).is_none_or(|ended| (ended as f64) < at);
    Some(held.then(|| crate::shared::state::iso(until.trunc() as i64)))
}

/// When `parent`'s main agent last ended a turn, from its hook log.
fn turn_ended(events: &Path, parent: &str) -> Option<i64> {
    let log = crate::hooks::events::read_tail(events, parent, Some(LOG_TAIL))?;
    let stop = log
        .iter()
        .rfind(|e| e["event"] == "Stop" && crate::hooks::events::parent(e))?;
    crate::shared::formats::schema::iso_ms(stop["at"].as_str()?)
}

/// Whether an `ended` report says nothing its parent needs: its child already reported done or
/// failed, or the parent stopped it (`stoppedBy`). It never wakes the parent alone (#1445).
fn ended_quietly(report: &Value, state: &Value, records: &[Value]) -> bool {
    let child = report["child"].as_str().unwrap_or_default();
    let said = state["explicit"][child]["kind"].as_str();
    report["kind"] == "ended"
        && (matches!(said, Some("done" | "failed"))
            || records
                .iter()
                .any(|r| r["id"] == child && r["stoppedBy"] == report["parent"]))
}

/// `collectAll`'s holds over what `collect` gave: each held report with `heldUntil`, and
/// `rides` when it is a quiet or `done` one that goes beside its parent's next news; a quiet
/// `ended` one rides with no `heldUntil`, as it never goes alone.
fn with_holds(
    pending: Vec<Value>,
    state: &Value,
    records: &[Value],
    events: &Path,
    hold: f64,
    now: &str,
) -> Option<Vec<Value>> {
    let (quiet_ended, pending): (Vec<Value>, Vec<Value>) = pending
        .into_iter()
        .partition(|r| ended_quietly(r, state, records));
    let riding = quiet_ended.into_iter().map(|mut r| {
        r["rides"] = json!(true);
        r
    });
    if hold <= 0.0 {
        return Some(pending.into_iter().chain(riding).collect());
    }
    let now_ms = crate::shared::formats::schema::iso_ms(now)? as f64;
    let briefed = |child: &str| {
        records
            .iter()
            .any(|r| r["id"] == child && crate::shared::formats::js_json::truthy(&r["brief"]))
    };
    // The parents of children on a prompt now; a `waiting` report outlives its prompt's answer.
    let prompted: Vec<Value> = pending
        .iter()
        .filter(|r| r["kind"] == "waiting")
        .filter(|r| {
            records
                .iter()
                .any(|c| c["id"] == r["child"] && crate::sessions::input::send::waiting(c))
        })
        .map(|r| r["parent"].clone())
        .collect();
    pending
        .into_iter()
        .map(|mut report| {
            if report["kind"] == "done" {
                let until = done_held_until(&report, records, &prompted, events, hold, now_ms)?;
                if let Some(until) = until {
                    report["heldUntil"] = json!(until);
                    report["rides"] = json!(true);
                }
                return Some(report);
            }
            let child = report["child"].as_str().unwrap_or_default().to_owned();
            let last = state["active"].get(&child).and_then(Value::as_str);
            let quiet =
                report["kind"] == "waiting" || (report["kind"] == "finished" && briefed(&child));
            let Some(until) = held_until(&report, last, hold, now_ms, quiet)? else {
                return Some(report);
            };
            let rides = quiet && held_until(&report, last, hold, now_ms, false)?.is_none();
            report["heldUntil"] = json!(until);
            if rides {
                report["rides"] = json!(true);
            }
            Some(report)
        })
        .chain(riding.map(Some))
        .collect()
}

/// `collectAll`: every child's news collected into the ledger, written, with their holds; the
/// state written beside it. Core's error for a ledger that is not JSON; `None` for the original.
pub fn collect_all(
    file: &Path,
    events: &Path,
    records: &[Value],
    hold: f64,
) -> Option<Result<(Vec<Value>, Value), String>> {
    let now = crate::shared::state::now_iso();
    let collected = ledger::change(file, |state| {
        let (next, pending) = ledger::collect(&state, records, &now, events)?;
        Some((next.clone(), (pending, next)))
    })?;
    let (pending, next) = match collected {
        Ok(found) => found,
        Err(message) => return Some(Err(message)),
    };
    let held = with_holds(pending, &next, records, events, hold, &now)?;
    Some(Ok((held, next)))
}

/// `dueNow`: each report not held, and each held or riding one that rides with its parent's due
/// news.
pub fn due_now(reports: &[Value]) -> Vec<Value> {
    let alone =
        |r: &Value| r["uncertain"] != true && r.get("heldUntil").is_none() && r["rides"] != true;
    let woken: Vec<&Value> = reports
        .iter()
        .filter(|r| alone(r))
        .map(|r| &r["parent"])
        .collect();
    reports
        .iter()
        .filter(|r| {
            alone(r)
                || (r["uncertain"] != true && r["rides"] == true && woken.contains(&&r["parent"]))
        })
        .cloned()
        .collect()
}

/// A question `parent`'s last turn ended on, unanswered: news typed now would bury it.
pub struct Asked {
    /// Whether its news still waits for the person, who has had under `QUESTION_HOLD_SECONDS`.
    pub waits: bool,
}

/// The question `parent` waits on the person for, from its hook log: its last turn ended on one
/// (`asksPerson`) and nothing has started a turn since.
pub fn asked(events: &Path, parent: &str) -> Option<Asked> {
    let log = crate::hooks::events::read_tail(events, parent, Some(LOG_TAIL))?;
    let last = log.iter().rfind(|e| {
        let agent = e.get("agent").and_then(Value::as_str).unwrap_or_default();
        crate::hooks::events::parent(e)
            && (e["event"] == "Stop"
                || crate::hooks::events::state(agent, e) == Some(Some("working"))
                || (e["event"] == "SessionStart" && e["payload"]["source"] == "clear"))
    })?;
    if last["event"] != "Stop" || last.get("asksPerson") != Some(&json!(true)) {
        return None;
    }
    let since = crate::shared::formats::schema::iso_ms(last["at"].as_str()?)?;
    let waited = (crate::shared::state::now_ms() - since) as f64 / 1000.0;
    Some(Asked {
        waits: waited < QUESTION_HOLD_SECONDS,
    })
}

/// Those of `due` whose prompt Claude Code gives its agent whole, one at least: the oldest, the ones
/// that woke the parent before the ones riding along. The rest stay pending.
fn fitting(mut due: Vec<Value>) -> Option<Vec<Value>> {
    due.sort_by(|a, b| {
        let rides = |r: &Value| r["rides"] == true;
        rides(a)
            .cmp(&rides(b))
            .then_with(|| crate::shared::text::collate::locale_cmp(&text(a, "at"), &text(b, "at")))
    });
    while due.len() > 1 && prompt(&due)?.encode_utf16().count() > CONTEXT_CHARS {
        due.pop();
    }
    Some(due)
}

/// labels.ts `contextTokens`: the share of the window used, in tokens.
pub fn context_tokens(context: &Value) -> Option<Value> {
    let used = context["used"].as_f64()?;
    let window = context["window"].as_f64()?;
    let tokens = ((used.min(100.0) / 100.0) * window + 0.5).floor();
    Some(crate::shared::formats::js_json::number(tokens))
}

/// Whether `parent` has a child reporting to it now: most Stops end here.
pub fn has_children(records: &[Value], parent: &str) -> bool {
    records.iter().any(|r| r["parent"] == parent)
}

/// The reports due now, `parent`'s or every parent's, read without writing: none when nothing is
/// due, or when the ledger does not read (reportsAtTurnEnd's failure is none).
pub fn due_dry(
    file: &Path,
    events: &Path,
    records: &[Value],
    hold: f64,
    parent: Option<&str>,
) -> Option<Vec<Value>> {
    let state = match ledger::read(file)? {
        Err(_) => return Some(Vec::new()),
        Ok(state) => state,
    };
    let state = match state {
        Some(state) => state,
        None => ledger::empty()?,
    };
    let now = crate::shared::state::now_iso();
    let (next, pending) = ledger::collect(&state, records, &now, events)?;
    let mine: Vec<Value> = with_holds(pending, &next, records, events, hold, &now)?
        .into_iter()
        .filter(|r| parent.is_none_or(|p| r["parent"] == p))
        .collect();
    Some(due_now(&mine))
}

/// A child can quote a decision in an explicit report or in its final reply.
pub(super) fn protect_parent(dir: &Path, parent: &str, reports: &[Value]) -> Option<()> {
    if reports.iter().any(|report| {
        report["child"]
            .as_str()
            .is_some_and(|id| crate::sessions::record::privacy::protected(dir, id))
    }) {
        crate::sessions::record::privacy::protect(dir, parent)?;
    }
    Some(())
}

/// Manual reads outside a Mesa window are the person's. Only the intended agent may see private news.
pub(crate) fn visible(dir: &Path, child: &str, parent: Option<&str>) -> bool {
    let Some(agent) = crate::profile::context::agent() else {
        return true;
    };
    !crate::sessions::record::privacy::protected(dir, child)
        || (parent == Some(&agent)
            && crate::sessions::record::privacy::protect(dir, &agent).is_some())
}

/// Reports and terminal output can carry the same worker reply.
pub(crate) fn filter_replies(
    dir: &Path,
    row: &mut serde_json::Map<String, Value>,
    parent: Option<&str>,
) {
    const FIELDS: [&str; 4] = ["report", "lastReply", "finalReply", "lastOutput"];
    if FIELDS.iter().any(|key| row.contains_key(*key))
        && let Some(child) = row.get("id").and_then(Value::as_str)
        && !visible(dir, child, parent)
    {
        for key in FIELDS {
            row.shift_remove(key);
        }
    }
}

pub(crate) fn idle_confidence(record: &Value, threshold: f64) -> Option<f64> {
    let last = &record["lastState"];
    last["confidence"]
        .as_f64()
        .filter(|c| last["state"] == "idle" && *c >= threshold)
}

/// The parent's own hook or native queue takes the same guarded batch, once.
pub(crate) fn handoff(
    call: &crate::cli::dispatch::Call,
    dir: &Path,
    turn: &crate::hooks::plan::TurnReports,
    via: &str,
    write: impl FnOnce(&str, &[&str]) -> Outcome,
) -> Option<Vec<String>> {
    let parent = turn.parent.as_str();
    // Nothing is sent to a session while the managed config is broken or a sign-in is missing; the
    // reports wait.
    crate::signin::may_work().ok()?;
    let file = crate::profile::context::path_of(call, "reports");
    let events = crate::profile::context::path_of(call, "events");
    let record = crate::sessions::record::store::get(dir, parent).map(Value::Object)?;
    let project = record["project"].as_str()?;
    let claimed = claim_at_hook(
        Path::new(&file),
        Path::new(&events),
        &turn.records,
        turn.hold,
        parent,
        |text, ids, claimed| {
            if allowed(call, project, text) && protect_parent(dir, parent, claimed).is_some() {
                write(text, ids)
            } else {
                Outcome::Retry
            }
        },
    )?;
    if claimed.is_empty() {
        return None;
    }
    let prompt = prompt(&claimed)?;

    let mut outputs = json!({
        "via": via,
        "chars": prompt.encode_utf16().count(),
        "confidence": turn.idle_confidence.unwrap_or(1.0),
    });
    let mut decisions = Vec::new();
    if let Some(confidence) = turn.idle_confidence {
        let (choice, _) = crate::sessions::board::faro::state_answer("idle", confidence);
        outputs["probabilities"] = choice["probabilities"].clone();
        decisions = crate::receipts::decision_entries::decision_entries(
            &json!({"backend":"rules","answers":[choice]}),
        );
    }
    if let Some(tokens) = record.get("context").and_then(context_tokens) {
        outputs["contextTokens"] = tokens;
    }
    let ids: Vec<String> = claimed
        .iter()
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect();
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "decision",
        summary: format!(
            "Gave {} child reports to session {parent} via {via}",
            claimed.len()
        ),
        project: Some(project.to_owned()),
        session: Some(parent.to_owned()),
        decisions,
        inputs: json!({"session": parent, "reports": ids}),
        outputs,
        ..Default::default()
    };
    if let (Some(vault), Some(argv)) = (
        crate::receipts::write::vault_for(call),
        crate::cli::dispatch::argv(),
    ) {
        let profile = crate::profile::context::name(call).unwrap_or_default();
        let _ = crate::receipts::write::kept(vault, &profile, &argv, action);
    }
    Some(ids)
}

fn allowed(call: &crate::cli::dispatch::Call, project: &str, text: &str) -> bool {
    let scope = (project != crate::sessions::record::store::GENERAL_PROJECT).then_some(project);
    text.encode_utf16().count() <= CONTEXT_CHARS
        && crate::decisions::guardrail::check(call, text, scope)
            .is_some_and(|c| c.verdict == "allow")
}

pub(super) fn hook_ready(
    call: &crate::cli::dispatch::Call,
    record: &Value,
    pending: &[Value],
) -> bool {
    let mine = pending
        .iter()
        .filter(|r| r["parent"] == record["id"])
        .cloned()
        .collect();
    fitting(mine)
        .and_then(|batch| prompt(&batch))
        .is_some_and(|text| allowed(call, record["project"].as_str().unwrap_or_default(), &text))
}

/// `reportsAtTurnEnd`'s claim: `parent`'s due reports collected and claimed, written; none when
/// nothing is due or the ledger does not read.
fn claim_at_hook(
    file: &Path,
    events: &Path,
    records: &[Value],
    hold: f64,
    parent: &str,
    write: impl FnOnce(&str, &[&str], &[Value]) -> Outcome,
) -> Option<Vec<Value>> {
    let Ok((pending, _)) = collect_all(file, events, records, hold)? else {
        return Some(Vec::new());
    };
    let mine: Vec<Value> = pending
        .into_iter()
        .filter(|r| r["parent"] == parent)
        .collect();
    let due = fitting(due_now(&mine))?;
    let ids: Vec<String> = due
        .iter()
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect();
    if ids.is_empty() {
        return Some(Vec::new());
    }
    match ledger::change(file, |state| {
        let (next, claimed) = ledger::claim(state.clone(), &ids)?;
        let ids = claimed
            .iter()
            .filter_map(|r| r["id"].as_str())
            .collect::<Vec<_>>();
        let text = prompt(&claimed)?;
        if !handoff::checkpoint(file, state.clone(), &ids) {
            return None;
        }
        match write(&text, &ids, &claimed) {
            Outcome::Accepted => Some((next, claimed)),
            Outcome::Retry => Some((state, Vec::new())),
            Outcome::Uncertain => None,
        }
    })? {
        Ok(claimed) => Some(claimed),
        Err(_) => Some(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: &str = "2026-09-28T12:00:00.000Z";

    fn child(id: &str, state: &str) -> Value {
        json!({"id": id, "parent": "p1a2b3c4", "kind": "interactive", "agent": "claude",
            "brief": true, "lastState": {"state": state}})
    }

    fn news(child: &str, kind: &str) -> Value {
        json!({"id": format!("{child}:{kind}"), "parent": "p1a2b3c4", "child": child,
            "kind": kind, "at": NOON})
    }

    /// The pending reports with their holds, `seconds` after noon.
    fn held(pending: &[Value], records: &[Value], hold: f64, seconds: i64) -> Vec<Value> {
        let now = crate::shared::formats::schema::iso_ms(NOON).unwrap() + seconds * 1000;
        let (now, nowhere) = (crate::shared::state::iso(now), Path::new("/nonexistent"));
        with_holds(pending.to_vec(), &json!({}), records, nowhere, hold, &now).unwrap()
    }

    #[test]
    fn a_done_report_waits_two_minutes_at_most_while_a_sibling_works() {
        let crew = [child("a1a1a1a1", "working"), child("b2b2b2b2", "working")];
        let done = [news("a1a1a1a1", "done")];
        let waits = held(&done, &crew, 300.0, 119);
        assert_eq!(waits[0]["heldUntil"], "2026-09-28T12:02:00.000Z");
        assert!(due_now(&waits).is_empty());
        assert_eq!(due_now(&held(&done, &crew, 300.0, 120)).len(), 1);
        assert_eq!(due_now(&held(&done, &crew, 60.0, 60)).len(), 1);
        assert_eq!(due_now(&held(&done, &crew, 0.0, 0)).len(), 1);
    }

    #[test]
    fn a_done_report_goes_at_once_with_no_other_child_working() {
        let mut ended = child("b2b2b2b2", "working");
        ended["endedAt"] = json!(NOON);
        let mut anothers = child("b2b2b2b2", "working");
        anothers["parent"] = json!("q1a2b3c4");
        let mut headless = child("b2b2b2b2", "working");
        headless["kind"] = json!("headless");
        for other in [child("b2b2b2b2", "idle"), ended, anothers, headless] {
            let crew = [child("a1a1a1a1", "working"), other];
            let sent = held(&[news("a1a1a1a1", "done")], &crew, 120.0, 0);
            assert!(sent[0].get("heldUntil").is_none(), "{crew:?}");
        }
    }

    #[test]
    fn news_the_parent_must_act_on_takes_the_held_done_reports_along() {
        let crew = [
            child("a1a1a1a1", "idle"),
            child("b2b2b2b2", "idle"),
            child("c3c3c3c3", "working"),
        ];
        for kind in ["question", "failed", "blocked", "gate"] {
            let pending = [news("a1a1a1a1", "done"), news("b2b2b2b2", kind)];
            let sent = held(&pending, &crew, 120.0, 0);
            assert!(sent[1].get("heldUntil").is_none(), "{kind}");
            assert_eq!(due_now(&sent).len(), 2, "{kind}");
        }
        let pending = [news("a1a1a1a1", "done"), news("b2b2b2b2", "waiting")];
        assert!(due_now(&held(&pending, &crew, 120.0, 0)).is_empty());
        let mut asks = crew.clone();
        asks[1] = child("b2b2b2b2", "waiting-permission");
        assert_eq!(due_now(&held(&pending, &asks, 120.0, 0)).len(), 2);
        // Another parent's news takes nothing along.
        let mut others = news("d4d4d4d4", "failed");
        others["parent"] = json!("q1a2b3c4");
        let sent = held(&[news("a1a1a1a1", "done"), others], &crew, 120.0, 0);
        assert_eq!(due_now(&sent).len(), 1);
    }

    #[test]
    fn a_done_report_goes_once_its_parents_turn_ended_after_it() {
        let dir = std::env::temp_dir().join(format!("mesa-done-hold-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let crew = [child("a1a1a1a1", "idle"), child("b2b2b2b2", "working")];
        let due_after = |stop: &str| {
            let line = format!("{{\"event\":\"Stop\",\"at\":\"{stop}\"}}\n");
            std::fs::write(dir.join("p1a2b3c4.jsonl"), line).unwrap();
            let done = vec![news("a1a1a1a1", "done")];
            let now = "2026-09-28T12:00:10.000Z";
            due_now(&with_holds(done, &json!({}), &crew, &dir, 120.0, now).unwrap()).len()
        };
        assert_eq!(due_after("2026-09-28T11:59:59.000Z"), 0);
        assert_eq!(due_after("2026-09-28T12:00:05.000Z"), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_turn_ends_with_the_oldest_reports_that_fit() {
        let report = |n: usize| json!({"child": "ab12cd34", "childName": "tide", "kind": "question", "question": "q-1", "message": "x".repeat(2000), "at": format!("2026-09-28T12:00:0{n}.000Z")});
        let due: Vec<Value> = (0..8).rev().map(report).collect();
        let fits = fitting(due.clone()).unwrap();
        assert_eq!(fits.len(), 4);
        assert_eq!(fits[0]["at"], "2026-09-28T12:00:00.000Z");
        let mut riding = due.clone();
        riding
            .iter_mut()
            .skip(1)
            .for_each(|r| r["rides"] = json!(true));
        assert_eq!(fitting(riding).unwrap()[0]["at"], due[0]["at"]);
        assert!(prompt(&fits).unwrap().len() <= CONTEXT_CHARS);
        assert_eq!(fitting(due[..1].to_vec()).unwrap().len(), 1);
    }
}
