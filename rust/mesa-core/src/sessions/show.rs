//! `mesa show <session>` (sessions/service/inspect.ts `show`, the CLI's commands/show.ts): the
//! record with its readings refreshed after a board look (sessions/board/look.rs `rows` of `all`), whether
//! it is alive and who placed its state, its instruction hook (native/instructions.ts
//! `instructionStatus`), vault (`vaultStatus`) and decision tool and advice (native/decision-status.ts
//! `decisionStatus`), where it reports now (`parentNowOf`) and how deep it nests (`depthOf`).
//! An agent in a Mesa window reads each status as its state (board/agent-view.ts `agentShown`).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::hooks::file::Judged;

/// decisions/evaluate.ts `NO_MODEL`.
const NO_MODEL: &str = "no decision model: add a key with mesa decisions key set";

fn status(state: &str, reason: &str) -> Value {
    json!({"state": state, "reason": reason})
}

/// A hook file's status, or why it does not read (hooksStatus throws; the status says so).
fn hooks(agent: &str, home: &Path, me: &[String]) -> Judged<Value> {
    if agent == "codex" {
        return crate::hooks::codex::status(&crate::hooks::codex::home(home), me);
    }
    if agent == "antigravity" {
        return crate::agents::antigravity::status(home, me);
    }
    let file = crate::hooks::install::claude(home);
    Some(
        crate::hooks::file::load(&file.path)?
            .map(|loaded| crate::hooks::file::status_of(&file, &loaded.settings, me)),
    )
}

const UNREADABLE: &str = "Native hook configuration could not be read";

/// `instructionStatus` of a Claude Code or Codex session, its identity unchanged.
fn instructions(agent: &str, hooks: &Result<Value, String>) -> Value {
    let Ok(h) = hooks else {
        return status("conflicting", UNREADABLE);
    };
    if agent == "antigravity" {
        return if h["stale"] == true {
            status(
                "conflicting",
                "Mesa PreInvocation hook is stale; run mesa hooks install",
            )
        } else if h["installed"] == true {
            status("configured", "PreInvocation hook is configured")
        } else {
            status("missing", "Run mesa hooks install")
        };
    }
    if h["stale"] == true {
        status(
            "conflicting",
            "Mesa hooks are stale; run mesa hooks install",
        )
    } else if h["events"]["SessionStart"] != true {
        status("missing", "Run mesa hooks install")
    } else if agent == "codex" && h["trusted"]["SessionStart"] != true {
        status("conflicting", "Review and trust the Mesa hook in Codex")
    } else {
        status("configured", "SessionStart hook is configured")
    }
}

/// Why Mesa cannot tell a new session of `agent` anything as it starts, when it cannot.
pub(crate) fn untold(agent: &str, home: &Path, me: &[String]) -> Option<String> {
    let said = instructions(agent, &hooks(agent, home, me)?);
    (said["state"] != "configured").then(|| said["reason"].as_str().unwrap_or_default().to_owned())
}

/// `decisionStatus`: the decision tool and automatic advice, each with when it was last seen.
fn decisions(
    r: &Value,
    (model, opted): (&str, bool),
    state: &Value,
    identity_changed: bool,
    hooks: &Judged<Value>,
) -> Option<Value> {
    let off = state.get("off") == Some(&Value::Bool(true));
    let disabled = if r["agent"] == "terminal" {
        Some(status("unsupported", "A plain terminal runs no agent"))
    } else if model == "none" {
        Some(status("disabled", NO_MODEL))
    } else if off {
        Some(status("disabled", "Turned off for this session"))
    } else {
        None
    };
    let seen = |mut s: Value, key: &str| {
        if let Some(at) = state["seen"].get(key) {
            s["observedAt"] = at.clone();
        }
        s
    };
    let tool = match &disabled {
        Some(why) => why.clone(),
        None => seen(
            status(
                "configured",
                "mesa decisions evaluate, through the mesa skill",
            ),
            "tool",
        ),
    };
    let advice = if let Some(why) = disabled {
        why
    } else if crate::decisions::status::site_mode(model, "relevance", opted).0 != "automatic" {
        status(
            "disabled",
            &format!("{model} is not proven for automatic advice yet; on demand only"),
        )
    } else if identity_changed {
        status(
            "conflicting",
            "Another native conversation took over; reopen through Mesa",
        )
    } else {
        match hooks.clone()? {
            Err(_) => status("conflicting", UNREADABLE),
            // Antigravity's hooks carry no prompt: its advice is the goal's, asked as it starts.
            Ok(_) if r["agent"] == "antigravity" && !crate::shared::js_json::truthy(&r["goal"]) => {
                return Some(
                    json!({"tool": tool, "advice": status("unsupported", "Antigravity hooks carry no prompt; it needs a saved goal")}),
                );
            }
            Ok(_) if r["agent"] == "antigravity" && r["kind"] != "interactive" => {
                return Some(
                    json!({"tool": tool, "advice": status("unsupported", "Antigravity's advice is the goal's answer asked as its window starts; a skill run asks none")}),
                );
            }
            Ok(h) if r["agent"] == "antigravity" => {
                if h["stale"] == true {
                    status(
                        "conflicting",
                        "Mesa hooks are stale; run mesa hooks install",
                    )
                } else if h["installed"] == true {
                    status(
                        "configured",
                        "PreInvocation re-sends the goal's ready advice",
                    )
                } else {
                    status("missing", "Run mesa hooks install")
                }
            }
            Ok(h) if h["events"]["UserPromptSubmit"] != true => {
                if h["stale"] == true {
                    status(
                        "conflicting",
                        "Mesa hooks are stale; run mesa hooks install",
                    )
                } else {
                    status("missing", "Run mesa hooks install")
                }
            }
            Ok(h) if r["agent"] == "codex" && h["trusted"]["UserPromptSubmit"] != true => {
                status("conflicting", "Review and trust the Mesa hook in Codex")
            }
            Ok(_) => status("configured", "UserPromptSubmit adds advice to the turn"),
        }
    };
    Some(json!({"tool": tool, "advice": seen(advice, "advice")}))
}

/// report-delivery.ts `keptReport`: `child`'s newest explicit report as `mesa show` gives it.
fn kept_report(call: &Call, child: &str) -> Option<Option<Value>> {
    let file = crate::profile::context::path(call, "reports")?;
    let ledger = crate::reports::ledger::read(Path::new(&file))?.ok()?;
    let Some(said) = ledger.as_ref().and_then(|l| l["explicit"].get(child)) else {
        return Some(None);
    };
    let mut out = json!({"kind": said["kind"]});
    if crate::shared::js_json::truthy(&said["outcome"]) {
        out["outcome"] = said["outcome"].clone();
    }
    out["at"] = said["at"].clone();
    out["message"] = json!(said["message"].as_str().unwrap_or_default());
    for key in ["files", "details"] {
        if crate::shared::js_json::truthy(&said[key]) {
            out[key] = said[key].clone();
        }
    }
    Some(Some(out))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let id = call.one("session")?;
    let dir = crate::profile::context::path(call, "sessions")?;
    let dir = Path::new(&dir);
    // store.get: no record is core's not_found, one that does not read its reason.
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let rows = match crate::sessions::board::look::rows(call, "all")? {
        Ok(rows) => rows,
        Err(failed) => return Some(failed.print(call.json)),
    };
    let row = rows.iter().find(|r| r["id"] == id);
    // refreshReadings: a record it cannot write keeps its last reading.
    let found = Value::Object(crate::sessions::record::store::get(dir, id)?);
    let patch = crate::sessions::board::readings::changes(&found)?;
    if !patch.is_empty() {
        let _ = crate::sessions::record::store::update(dir, id, |_| patch)?;
    }
    let current = crate::sessions::record::store::get(dir, id)?;
    let agent = current.get("agent")?.as_str()?.to_owned();
    // An Antigravity window's newest conversation, which a /clear changes.
    let newest = if agent == "antigravity" {
        let logs = crate::profile::context::path(call, "logs")?;
        let log = Path::new(&logs).join(format!("{id}.agy.log"));
        crate::hooks::antigravity::conversation(log.to_str()?, true)
    } else {
        None
    };
    let events = crate::profile::context::path(call, "events")?;
    let events = crate::hooks::events::read(Path::new(&events), id)?;
    let identity = |name: &str| events.iter().any(|e| e["event"] == name);
    let changed = identity("SessionIdentityChanged")
        || current
            .get("agentSessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .zip(newest.as_deref())
            .is_some_and(|(own, newest)| own != newest);
    let ambiguous = !changed && identity("SessionIdentityAmbiguous");
    let records: Vec<Value> = crate::sessions::record::store::readable(dir)?
        .into_iter()
        .map(Value::Object)
        .collect();
    let now: std::collections::HashMap<String, Option<String>> =
        crate::sessions::board::look::parents_now(&records)
            .into_iter()
            .collect();
    let up_of = |id: &str| now.get(id).cloned().flatten();
    let mut seen = std::collections::HashSet::from([id.to_owned()]);
    let mut depth = 0;
    let mut up = up_of(id);
    while let Some(p) = up.filter(|p| !seen.contains(p)) {
        depth += 1;
        seen.insert(p.clone());
        up = records
            .iter()
            .any(|r| r["id"] == p.as_str())
            .then(|| up_of(&p))
            .flatten();
    }
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let me = crate::shared::self_path::me()?;
    // A terminal's instruction status reads Claude Code's hooks, as instructionStatus does.
    let hooks = hooks(&agent, Path::new(&home), &me);
    let instructions = if changed {
        status(
            "conflicting",
            "Native conversation changed after /clear; reopen through Mesa",
        )
    } else if ambiguous {
        status(
            "conflicting",
            "Another native conversation started; /clear or nested Codex is ambiguous; reopen through Mesa",
        )
    } else {
        instructions(&agent, &hooks.clone()?)
    };
    let (model, opted) = crate::decisions::status::model_of(call)?;
    let decisions_dir = crate::profile::context::path(call, "decisions")?;
    let state = match crate::decisions::session_decisions::read(&decisions_dir, id)? {
        Ok(s) => s,
        Err(message) => return Some(fail(call.json, "invalid_config", &message)),
    };
    let current_value = Value::Object(current.clone());
    let decisions = decisions(
        &current_value,
        (&model, opted),
        &state,
        changed || ambiguous,
        &hooks,
    )?;
    let mut shown = current;
    shown.insert(
        "alive".into(),
        row.map_or(json!(false), |r| r["alive"].clone()),
    );
    let supervision = match row {
        Some(r) if r["managed"] == true => r["supervision"].clone(),
        _ => json!({"source": "rules"}),
    };
    shown.insert("supervision".into(), supervision);
    shown.insert("instructions".into(), instructions);
    shown.insert(
        "vault".into(),
        if agent == "terminal" {
            status("unsupported", "A plain terminal runs no agent")
        } else {
            status(
                "configured",
                "The mesa vault commands, through the mesa-vault skill",
            )
        },
    );
    shown.insert("decisions".into(), decisions);
    // keptReport: its newest explicit report, delivered or not.
    if let Some(report) = kept_report(call, id)? {
        shown.insert("report".into(), report);
    }
    if shown.contains_key("parent") {
        let parent_now = up_of(id).map_or(Value::Null, Value::from);
        shown.insert("parentNow".into(), parent_now);
    }
    shown.insert("depth".into(), json!(depth));
    let shown = Value::Object(shown);
    let text = crate::shared::yaml::stringify(&shown)?;
    let (caller, _) = crate::sessions::input::send::caller(call, dir)?;
    let data = if !call.values.given("full") && caller.is_some() {
        let mut agent_view = shown.clone();
        for key in ["instructions", "vault"] {
            agent_view[key] = shown[key]["state"].clone();
        }
        agent_view["decisions"] = json!({
            "tool": shown["decisions"]["tool"]["state"],
            "advice": shown["decisions"]["advice"]["state"],
        });
        agent_view
    } else {
        shown
    };
    Some(say_data(call.json, &data, text.trim_end()))
}
