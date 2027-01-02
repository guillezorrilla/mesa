//! `mesa reports [session]` (reports/report-delivery.ts `list`, the CLI's commands/reports.ts):
//! the pending child reports and open questions, every parent's or one's, collected first from
//! the children's hook logs when reports are on. Idle Chat delivery uses the host socket.
//! Terminal parents use their own hook or the native Codex queue.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::reports::ledger;

/// Deliver a batch to an eligible parent. Claim it before the handoff so concurrent
/// callbacks cannot deliver it again.
fn deliver(call: &Call, dir: &Path) -> Option<ExitCode> {
    let json = call.json;
    // Before any is claimed.
    if let Err(refused) = crate::signin::may_work() {
        return Some(refused.answer(json));
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if config["sessions"]["childReports"] != true {
        let message =
            "child reports are off; turn them on with mesa config set sessions.childReports true";
        return Some(fail(json, "usage", message));
    }
    // The app delivers with no scheduler on: a bot hears here that its proposal expired. One that
    // cannot be read holds up no report: mesa bots proposals says why.
    let _ = crate::bots::proposals::store::expire(call);
    // And the answer of another bot it asked.
    if crate::profile::context::window_id().is_none() {
        let _ = crate::bots::passes::turns::settle(call);
    }
    let file = PathBuf::from(crate::profile::context::path_of(call, "reports"));
    let events = PathBuf::from(crate::profile::context::path_of(call, "events"));
    let Some(records) = ledger::reporting_records(dir) else {
        return Some(fail(json, "internal", &unlisted(dir)));
    };
    // ConfigSchema gives reportHoldSeconds and the threshold numbers.
    let hold = config["sessions"]["reportHoldSeconds"]
        .as_f64()
        .unwrap_or_default();
    let threshold = config["decisions"]["threshold"]
        .as_f64()
        .unwrap_or_default();
    let collected = match collected(&file, &events, &records, hold) {
        Ok((collected, _)) => collected,
        Err(failure) => return Some(failure.answer(json)),
    };
    let pending = crate::reports::delivery::due_now(&collected);
    let held: Vec<Value> = collected
        .into_iter()
        .filter(|r| !pending.contains(r) && visible(dir, r))
        .collect();
    let mut deliveries: Vec<Value> = Vec::new();
    if !pending.is_empty() {
        let hosted = pending.iter().any(|item| {
            records
                .iter()
                .any(|r| r["id"] == item["parent"] && r["view"] == "structured")
        });
        let board = if hosted {
            match crate::sessions::board::look::delivery(call) {
                Some(Ok(rows)) => rows,
                Some(Err(failed)) => return Some(failed.print(json)),
                None => return Some(fail(json, "internal", "the board does not read")),
            }
        } else {
            Vec::new()
        };
        let mut parents: Vec<&str> = Vec::new();
        for r in &pending {
            let parent = r["parent"].as_str().unwrap_or_default();
            if !parents.contains(&parent) {
                parents.push(parent);
            }
        }
        for parent in parents {
            let ids: Vec<String> = pending
                .iter()
                .filter(|r| r["parent"] == parent)
                .filter_map(|r| r["id"].as_str().map(str::to_owned))
                .collect();
            let asked = crate::reports::delivery::asked(&events, parent);
            if let Some(r) = records.iter().find(|r| {
                r["id"] == parent && r["view"] != "structured" && r.get("endedAt").is_none()
            }) {
                // Keep ownership in the ledger so a successor can claim the same news.
                let wake = crate::reports::delivery::idle_confidence(r, threshold)
                    .filter(|_| asked.is_none());
                let reason = if asked.as_ref().is_some_and(|a| a.waits) {
                    "the parent asked the person a question"
                } else if !crate::reports::delivery::hook_ready(call, r, &pending) {
                    "The guardrail or hook size limit prevents automatic delivery. Read pending news with mesa reports --json"
                } else if let Some(confidence) = wake
                    && let Some(thread) = crate::agents::codex::queue::idle(call, r)
                    && matches!(crate::bots::home::held::paused_home(call, r), Ok(None))
                    && let Ok(Some(pane)) = crate::sessions::window::tmux::found_window(call, r)
                    && pane["dead"] != true
                    && pane["command"] == "codex"
                {
                    use crate::sessions::input::handoff::Outcome;
                    let turn = crate::hooks::plan::TurnReports {
                        parent: parent.to_owned(),
                        records: records.clone(),
                        hold,
                        idle_confidence: Some(confidence),
                    };
                    let mut attempted = Vec::new();
                    let sent = crate::reports::delivery::handoff(
                        call,
                        dir,
                        &turn,
                        "codex queue",
                        |text, batch| {
                            attempted.extend(batch.iter().map(|id| (*id).to_owned()));
                            if thread.accepted(text) {
                                Outcome::Accepted
                            } else {
                                Outcome::Uncertain
                            }
                        },
                    );
                    if let Some(sent) = sent {
                        deliveries.push(json!({"session":parent,"status":"delivered","via":"codex-queue","reports":sent,
                            "state":r["lastState"]["state"],"confidence":r["lastState"]["confidence"]}));
                        continue;
                    }
                    if !attempted.is_empty() {
                        deliveries.push(json!({"session":parent, "status":"uncertain","reports":attempted,
                            "reason":crate::sessions::input::handoff::UNCERTAIN,
                            "state":r["lastState"]["state"],"confidence":r["lastState"]["confidence"]}));
                        continue;
                    }
                    "Check pending news with mesa reports --json"
                } else {
                    // The signal carries no news. Only the owning hook can claim it.
                    if wake.is_some() && crate::hooks::rewake::eligible(call, r) {
                        crate::hooks::rewake::notify(dir, parent);
                    }
                    "Terminal news waits for the parent's next agent hook. Read pending news with mesa reports --json"
                };
                deliveries.push(json!({"session": parent, "reports": ids, "status": "waiting",
                    "state": r["lastState"]["state"], "confidence": r["lastState"]["confidence"], "reason": reason}));
                continue;
            }
            let row = board
                .iter()
                .find(|r| r["id"] == parent && crate::pr_events::scan::sendable(r));
            let placed = row.and_then(|row| {
                crate::sessions::input::idle_delivery::idle_placement(row, threshold)
            });
            let (row, placement) = match (row, placed) {
                (Some(row), Some(Ok(placement))) => (row, placement),
                (Some(_), Some(Err(mut waiting))) => {
                    waiting.insert("reports".into(), json!(ids));
                    deliveries.push(Value::Object(waiting));
                    continue;
                }
                _ => {
                    // Over, or no agent to type into: they wait, for a successor or a resume.
                    let seen = board
                        .iter()
                        .find(|r| r["managed"] == true && r["id"] == parent)
                        .map(|r| r["lastState"].clone())
                        .or_else(|| {
                            crate::sessions::record::store::get(dir, parent)
                                .and_then(|r| r.get("lastState").cloned())
                        })
                        .unwrap_or_else(|| json!({"state": "done", "confidence": 1}));
                    deliveries.push(json!({
                        "session": parent,
                        "reports": ids,
                        "status": "waiting",
                        "state": seen["state"],
                        "confidence": seen["confidence"],
                        "reason": "the parent is over or has no agent to type into",
                    }));
                    continue;
                }
            };
            let waits = asked.as_ref().is_some_and(|a| a.waits);
            // The person's own answer, to a decision or a proposal, is what the question waits for:
            // it goes alone, and the other news stays held.
            let answers: Vec<String> = pending
                .iter()
                .filter(|r| r["parent"] == parent && r["kind"] == "gate")
                .filter_map(|r| r["id"].as_str().map(str::to_owned))
                .collect();
            let ids = if waits && !answers.is_empty() {
                answers
            } else if waits {
                deliveries.push(json!({
                    "session": parent,
                    "reports": ids,
                    "status": "waiting",
                    "state": row["lastState"]["state"],
                    "confidence": row["lastState"]["confidence"],
                    "reason": "the parent asked the person a question; its news waits for the answer, 15 minutes at most",
                }));
                continue;
            } else {
                ids
            };
            let claimed = match ledger::change(&file, |state| ledger::claim(state, &ids)) {
                Some(Ok(claimed)) => claimed,
                Some(Err(message)) => return Some(fail(json, "invalid_config", &message)),
                None => return Some(crate::profile::fresh::unchanged(&file).answer(json)),
            };
            // Another mesa claimed them since: its pass delivers them.
            if claimed.is_empty() {
                continue;
            }
            let claimed_ids: Vec<Value> = claimed.iter().map(|r| r["id"].clone()).collect();
            let mut outputs = serde_json::Map::new();
            if let Some(tokens) = crate::sessions::record::store::get(dir, parent)
                .and_then(|r| {
                    r.get("context")
                        .filter(|c| crate::shared::formats::js_json::truthy(c))
                        .cloned()
                })
                .and_then(|c| crate::reports::delivery::context_tokens(&c))
            {
                outputs.insert("contextTokens".into(), tokens);
            }
            let what = crate::sessions::input::idle_delivery::What {
                summary: format!("Sent {} child reports to session {parent}", claimed.len()),
                inputs: json!({"session": parent, "reports": claimed_ids}),
                prompt: match asked {
                    Some(_) => crate::reports::prompt::prompt_after_question(&claimed),
                    None => crate::reports::prompt::prompt(&claimed),
                }
                .unwrap_or_default(),
                outputs,
            };
            // A send refused as it said so itself (a view that could not open) typed nothing.
            let delivered = crate::cli::output::quietly(|| {
                super::delivery::protect_parent(dir, parent, &claimed)?;
                crate::sessions::input::idle_delivery::deliver_idle(call, row, &placement, what)
            });
            let mut delivery = delivered.unwrap_or_else(|| {
                let reason = crate::cli::output::last_failure().map_or_else(
                    || "the session could not be sent to".to_owned(),
                    |(_, message)| message,
                );
                let mut failed = serde_json::Map::new();
                failed.insert("session".into(), row["id"].clone());
                failed.insert("state".into(), row["lastState"]["state"].clone());
                failed.insert("confidence".into(), row["lastState"]["confidence"].clone());
                failed.insert("status".into(), json!("failed"));
                failed.insert("reason".into(), json!(reason));
                failed
            });
            if delivery["status"] == "failed" {
                let back = claimed.clone();
                let released = ledger::change(&file, |mut state| {
                    let mut pending = state["pending"].as_array().cloned().unwrap_or_default();
                    for r in back {
                        pending = ledger::add_report(&pending, r);
                    }
                    state["pending"] = Value::Array(pending);
                    Some((state, ()))
                });
                if !matches!(released, Some(Ok(()))) {
                    return Some(crate::profile::fresh::unchanged(&file).answer(json));
                }
            }
            delivery.insert("reports".into(), json!(claimed_ids));
            deliveries.push(Value::Object(delivery));
        }
    }
    let mut text: Vec<String> = deliveries
        .iter()
        .map(|d| {
            let s = |k: &str| d[k].as_str().unwrap_or_default();
            let reason = d["reason"]
                .as_str()
                .map(|r| format!(" ({r})"))
                .unwrap_or_default();
            let count = d["reports"].as_array().map_or(0, Vec::len);
            format!("{}: {} {count} reports{reason}", s("session"), s("status"))
        })
        .collect();
    text.extend(held.iter().map(line));
    let data = json!({"deliveries": deliveries, "held": held});
    Some(say_data(json, &data, &text.join("\n")))
}

/// `collectAll`, or core's error for a ledger that is not JSON or does not read.
fn collected(
    file: &Path,
    events: &Path,
    records: &[Value],
    hold: f64,
) -> Result<(Vec<Value>, Value), crate::cli::output::Failure> {
    match crate::reports::delivery::collect_all(file, events, records, hold) {
        Some(Ok(read)) => Ok(read),
        Some(Err(message)) => Err(crate::cli::output::Failure::new("invalid_config", message)),
        None => Err(crate::profile::fresh::unchanged(file)),
    }
}

/// `unlisted` for the sessions folder.
fn unlisted(dir: &Path) -> String {
    crate::cli::commands::unlisted(&dir.display().to_string())
}

/// The CLI's `line`: one pending report.
fn line(r: &Value) -> String {
    let s = |k: &str| r[k].as_str().unwrap_or_default();
    let more = |k: &str| match r[k].as_str().filter(|v| !v.is_empty()) {
        Some(v) => format!(" {v}"),
        None => String::new(),
    };
    let held = match r["heldUntil"].as_str().filter(|v| !v.is_empty()) {
        _ if r["uncertain"] == true => format!(" {}", crate::sessions::input::handoff::UNCERTAIN),
        Some(until) if r["rides"] == true => {
            format!(" held until {until}, or with the next report")
        }
        Some(until) => format!(" held until {until}"),
        None if r["rides"] == true => " held for the next report".into(),
        None => String::new(),
    };
    format!(
        "{} <- {} ({}) {}{}{}{} {}{held}",
        s("parent"),
        s("child"),
        s("childName"),
        s("kind"),
        more("outcome"),
        more("tool"),
        more("state"),
        s("at"),
    )
}

fn visible(dir: &Path, report: &Value) -> bool {
    super::delivery::visible(
        dir,
        report["child"].as_str().unwrap_or_default(),
        report["parent"].as_str(),
    )
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let dir = PathBuf::from(crate::profile::context::path_of(call, "sessions"));
    if call.values.given("deliver") {
        return deliver(call, &dir);
    }
    let parent = call.one("session");
    if let Some(parent) = parent {
        match crate::sessions::record::store::find(&dir, parent) {
            Some(Ok(Some(_))) => {}
            Some(Ok(None)) => {
                let message = format!("no session {parent}; see mesa sessions");
                return Some(fail(call.json, "not_found", &message));
            }
            _ => {
                let failure = crate::cli::commands::unreadable(&dir, parent);
                return Some(failure.answer(call.json));
            }
        }
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // ConfigSchema gives both settings their defaults.
    let enabled = config["sessions"]["childReports"] == true;
    let file = PathBuf::from(crate::profile::context::path_of(call, "reports"));
    let read = if enabled {
        let Some(records) = ledger::reporting_records(&dir) else {
            return Some(fail(call.json, "internal", &unlisted(&dir)));
        };
        let events = crate::profile::context::path_of(call, "events");
        let hold = config["sessions"]["reportHoldSeconds"]
            .as_f64()
            .unwrap_or_default();
        collected(&file, Path::new(&events), &records, hold)
    } else {
        match ledger::read(&file) {
            Some(Ok(state)) => {
                let state = state.or_else(ledger::empty).unwrap_or_default();
                Ok((
                    state["pending"].as_array().cloned().unwrap_or_default(),
                    state,
                ))
            }
            Some(Err(message)) => Err(crate::cli::output::Failure::new("invalid_config", message)),
            None => Err(crate::profile::fresh::unchanged(&file)),
        }
    };
    let (reports, state) = match read {
        Ok(read) => read,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let mine = |r: &&Value| parent.is_none_or(|p| r["parent"] == p) && visible(&dir, r);
    let reports: Vec<Value> = reports.iter().filter(mine).cloned().collect();
    let mut questions: Vec<Value> = crate::reports::ledger::open_questions(&state)
        .filter(mine)
        .cloned()
        .collect();
    questions.sort_by(|a, b| {
        let at = |q: &Value| q["at"].as_str().unwrap_or_default().to_owned();
        crate::shared::text::collate::locale_cmp(&at(a), &at(b))
    });
    let mut lines = vec![if enabled {
        "child reports: on".to_owned()
    } else {
        "child reports: off (sessions.childReports)".to_owned()
    }];
    lines.extend(reports.iter().map(line));
    lines.extend(questions.iter().map(|q| {
        let s = |k: &str| q[k].as_str().unwrap_or_default();
        format!(
            "{} <- {} ({}) asks {}",
            s("parent"),
            s("child"),
            s("childName"),
            s("id")
        )
    }));
    let data = json!({"enabled": enabled, "reports": reports, "questions": questions});
    Some(say_data(call.json, &data, &lines.join("\n")))
}
