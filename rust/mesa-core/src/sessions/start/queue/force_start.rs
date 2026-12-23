//! `mesa force-start` (the service's `forceStart` over sessions/start/queue.ts `startQueued`, the
//! CLI's commands/force-start.ts): a queued session started now, the way `mesa open` starts one,
//! claimed under the dependency lock and its record's, marked failed when its start fails, with its
//! additional projects (`pending.with`) checked again and given their worktrees.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::command as agents;
use crate::cli::dispatch::Call;
use crate::cli::output::{fail, usage_error};
use crate::sessions::start::launch::{Ctx, Refusal};

/// CLAIM_MS: how old a claim is before another start may take it over.
const CLAIM_MS: i64 = 30_000;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let sessions = crate::profile::context::path_of(call, "sessions");
    let queued = match crate::sessions::record::store::record(Path::new(&sessions), id) {
        Ok(queued) => queued,
        Err(failure) => return Some(failure.answer(json)),
    };
    if queued["lastState"]["state"] != "queued" {
        return Some(usage_error(json, &format!("session {id} is not queued")));
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let ctx = Ctx::new(call, config)?;
    // The record schema requires both.
    let text = |k: &str| queued.get(k).and_then(Value::as_str).unwrap_or_default();
    let agent = text("agent").to_owned();
    // Everything the start needs, read before the claim; its refusal is said after it, as core's.
    let project = text("project").to_owned();
    let prepared = prepare(call, &ctx, &queued, &project, &agent)?;
    let record = match start_queued(&ctx, &queued, None, prepared)? {
        Ok(Some((record, warning))) => (record, warning),
        Ok(None) => {
            let message = format!("session {id} is already starting");
            return Some(usage_error(json, &message));
        }
        Err((code, message)) => return Some(fail(json, code, &message)),
    };
    let (record, warning) = record;
    let record = crate::sessions::record::store::edit(Path::new(&sessions), id, |r| {
        r.shift_remove("after");
        true
    })
    .unwrap_or(record);
    let inputs = |_: Option<&str>| {
        let mut inputs = Map::new();
        inputs.insert("id".into(), json!(id));
        inputs.insert("force".into(), json!(true));
        inputs
    };
    let mut outputs = Map::new();
    outputs.insert("window".into(), record["tmux"]["window"].clone());
    if let Some(a) = record.get("agentSessionId") {
        outputs.insert("agentSessionId".into(), a.clone());
    }
    outputs.insert("lastState".into(), record["lastState"].clone());
    outputs.insert(
        "parent".into(),
        record.get("parent").cloned().unwrap_or(Value::Null),
    );
    if let Some(w) = record.get("worktree") {
        outputs.insert("worktree".into(), w.clone());
    }
    let summary = format!("Started queued session {id} now");
    let (receipt, unkept) = crate::sessions::start::open::guardrail_receipt(
        &ctx, &record, None, None, None, &inputs, outputs, summary,
    )?;
    let warning = crate::sessions::start::launch::join_warnings(warning, unkept);
    let mut data = record;
    data.insert("receipt".into(), receipt);
    let text = match &warning {
        Some(w) => {
            data.insert("warning".into(), json!(w));
            format!("{id}\nwarning: {w}")
        }
        None => id.to_owned(),
    };
    Some(crate::cli::output::say_data(
        json,
        &Value::Object(data),
        &text,
    ))
}

/// `startQueued` of `queued` with what `prepare` settled: claimed under the dependency lock
/// (only while it still waits on `expected_after`, when given), its window started unless a killed
/// start left one, then idle; `Ok(None)` when another start has it; a start that fails leaves it
/// failed and ended, and is core's refusal.
pub fn start_queued(
    ctx: &Ctx,
    queued: &Map<String, Value>,
    expected_after: Option<&str>,
    prepared: Result<Prepared, Refusal>,
) -> Option<Result<Option<Woke>, Refusal>> {
    // It stays queued while the Managed config is broken: nobody's work ends for that.
    if let Err(refusal) = &prepared
        && refusal.0 == "managed_invalid"
    {
        return Some(Err(refusal.clone()));
    }
    let now = crate::shared::state::now_ms();
    let at = crate::shared::state::iso(now);
    // INFALLIBLE: a UUID only needs /dev/urandom.
    let uuid = crate::shared::state::uuid().expect("a UUID");
    // The record schema requires both.
    let text = |k: &str| queued.get(k).and_then(Value::as_str).unwrap_or_default();
    let (id, agent) = (text("id"), text("agent").to_owned());
    let sessions = &ctx.sessions;
    let mut claimed_here = false;
    let mut terminal = false;
    let lock = Path::new(&sessions).join(".dependencies.lock");
    let claimed = crate::shared::state::locked_at(&lock, || {
        crate::sessions::record::store::edit(Path::new(&sessions), id, |current| {
            let startable = current["lastState"]["state"] == "queued"
                && current.get("pending").is_some_and(|p| {
                    p.get("claimedAt").is_none_or(|c| {
                        c.as_str()
                            .and_then(crate::shared::formats::schema::iso_ms)
                            .is_some_and(|ms| now - ms >= CLAIM_MS)
                    })
                });
            if !startable || expected_after.is_some_and(|a| current.get("after") != Some(&json!(a)))
            {
                return true;
            }
            if current["agent"] == "terminal" {
                terminal = true;
                return false;
            }
            claimed_here = true;
            let mut pending = current["pending"].clone();
            pending["claimedAt"] = json!(at);
            current.insert("pending".into(), pending);
            let own = current.get("agentSessionId").cloned();
            match own.or_else(|| (current["agent"] == "claude").then(|| json!(uuid))) {
                Some(a) if current.get("background") != Some(&json!(true)) => {
                    current.insert("agentSessionId".into(), a);
                }
                _ => {
                    current.shift_remove("agentSessionId");
                }
            }
            true
        })
    })?;
    if terminal {
        let message = "plain terminal sessions cannot be queued".to_owned();
        return Some(Err(("usage", message)));
    }
    let claimed = claimed?;
    if !claimed_here {
        return Some(Ok(None));
    }
    let failed = |refusal: Refusal| {
        crate::sessions::record::store::edit(Path::new(&sessions), id, |r| {
            r.shift_remove("pending");
            r.shift_remove("agentSessionId");
            r.insert("endedAt".into(), json!(at));
            r.insert(
                "lastState".into(),
                json!({"state": "failed", "confidence": 1, "at": at, "source": "mesa"}),
            );
            true
        });
        Some(Err(refusal))
    };
    let prepared = match prepared {
        Ok(p) => p,
        Err(refusal) => return failed(refusal),
    };
    // A start killed after its window opened left that window: it is this session's.
    let session = claimed["tmux"]["session"].as_str().unwrap_or_default();
    let window = claimed["tmux"]["window"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let running = match crate::sessions::window::tmux::list_windows(&ctx.socket, Some(session)) {
        Some(crate::sessions::window::tmux::Listed::Rows(rows)) => {
            rows.iter().any(|w| w["window"] == window.as_str())
        }
        Some(crate::sessions::window::tmux::Listed::Missing) => {
            let message = "tmux not found on PATH; install with `brew install tmux`";
            return failed(("tmux_unavailable", message.into()));
        }
        None => return failed(("internal", format!("could not start session {id}"))),
    };
    let warning = if running {
        None
    } else {
        let model = claimed
            .get("model")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let effort = claimed
            .get("effort")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let launch = agents::Launch {
            defaults: &crate::agents::permission_modes::session_defaults(
                &ctx.config["agents"],
                claimed.get("permissionMode").and_then(Value::as_str),
            ),
            model: model.as_deref(),
            effort: effort.as_deref(),
            reads: None,
        };
        let command = |r: &Map<String, Value>| {
            let text = |k: &str| r.get(k).and_then(Value::as_str);
            let start = agents::Start {
                id: text("id")?,
                logs: &ctx.logs,
                agent_session_id: text("agentSessionId"),
                goal: text("goal"),
                mode: text("mode"),
                disallowed: &[],
                dirs: &crate::sessions::start::additional::dirs(r),
            };
            agents::start_command(&agent, &launch, &start)
        };
        let worktree = match prepared.worktree {
            Some(Err(refusal)) => return failed(refusal),
            Some(Ok(planned)) => Some(planned),
            None => None,
        };
        let start = crate::sessions::start::launch::Start {
            carried: prepared.carried,
            additional: prepared.additional,
            worktree,
            project: prepared.dir.as_deref(),
            skills: prepared.skills,
            codex_untrusted: prepared.codex_untrusted,
            command: &command,
            in_place: false,
        };
        match crate::sessions::start::launch::start(ctx, claimed, &start) {
            Ok((_, warning)) => warning,
            Err(refusal) => return failed(refusal),
        }
    };
    let record = crate::sessions::record::store::edit(Path::new(&sessions), id, |r| {
        r.shift_remove("pending");
        r.insert("startedAt".into(), json!(at));
        r.insert(
            "lastState".into(),
            json!({"state": "idle", "confidence": 0.6, "at": at, "source": "mesa"}),
        );
        true
    })?;
    Some(Ok(Some((record, warning))))
}

/// A started record and its start's warning.
pub type Woke = (Map<String, Value>, Option<String>);

/// What startQueued settles before its window: the project's folder, the agent ready, the window a
/// killed start left (then nothing starts), the worktree to make, skills and Codex's hooks.
pub struct Prepared {
    dir: Option<String>,
    /// The worktree's checks, used only when no window is left.
    worktree: Option<Result<crate::worktrees::create::Planned, Refusal>>,
    skills: Option<crate::skills::service::Linker>,
    codex_untrusted: Option<Result<bool, String>>,
    /// Its additional projects' worktrees to make, and those a killed start made already.
    additional: Vec<crate::sessions::start::additional::Extra>,
    carried: Vec<(String, crate::skills::service::Linker)>,
}

/// launchProject (its mesa.yaml restored when gone), readyAgent, additionalProjects and the
/// worktrees' checks, in core's order: core's refusal, or `None` for a step that could not be taken.
pub fn prepare(
    call: &Call,
    ctx: &Ctx,
    queued: &Map<String, Value>,
    project: &str,
    agent: &str,
) -> Option<Result<Prepared, Refusal>> {
    // launchProject's findProject, which a General session's name never matches.
    let dir = match crate::receipts::record_scope::project_path(call, project) {
        Ok(dir) => Some(dir),
        Err(failure) => return Some(Err((failure.code, failure.message))),
    };
    if let Some(dir) = &dir {
        if let Err(failure) = crate::projects::registry::restore(dir, project) {
            return Some(Err((failure.code, failure.message)));
        }
        if let Err(failure) = crate::projects::registry::project_full(dir) {
            return Some(Err((failure.code, failure.message)));
        }
    }
    if let Some(why) = crate::sessions::start::open::probe(agent) {
        return Some(Err((why.code, why.message)));
    }
    let pending = queued.get("pending").unwrap_or(&Value::Null);
    let worktree = match pending["branch"].as_str() {
        Some(branch) => {
            let base = pending["base"].as_str();
            let mut planned =
                crate::worktrees::create::plan(call, &ctx.config, project, branch, base)?;
            // setupBesideFor: a `setupWhile: parallel` setup runs in a Setup session.
            if let (Ok(planned), Some(dir)) = (&mut planned, &dir)
                && crate::worktrees::create::beside(&ctx.config, dir)?
            {
                planned.leave_setup();
            }
            Some(planned)
        }
        None => None,
    };
    let skills = match &dir {
        Some(_) => Some(crate::skills::service::linker(call, project)?),
        None => None,
    };
    let codex_untrusted = crate::sessions::start::open::codex_untrusted(ctx, agent)?;
    let carried = crate::sessions::start::additional::carried(call, queued)?;
    let additional = match extras(call, ctx, queued, project, dir.as_deref())? {
        Ok(additional) => additional,
        Err(refusal) => return Some(Err(refusal)),
    };
    Some(Ok(Prepared {
        dir,
        worktree,
        skills,
        codex_untrusted,
        additional,
        carried,
    }))
}

/// `additionalProjects` for `pending.with`, checked again (a project may have gone, or its setup
/// changed, since it was queued), each planned on the session's branch unless a killed start made it.
fn extras(
    call: &Call,
    ctx: &Ctx,
    queued: &Map<String, Value>,
    project: &str,
    dir: Option<&str>,
) -> Option<Result<Vec<crate::sessions::start::additional::Extra>, Refusal>> {
    let names: Vec<&str> = queued
        .get("pending")
        .and_then(|p| p["with"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let Some(dir) = dir.filter(|_| !names.is_empty()) else {
        return Some(Ok(Vec::new()));
    };
    if let Err(failure) = crate::sessions::start::additional::checked(call, project, &names) {
        return Some(Err((failure.code, failure.message)));
    }
    let made = crate::sessions::start::additional::carried_projects(queued);
    let names: Vec<&str> = names.into_iter().filter(|n| !made.contains(n)).collect();
    let pending = queued.get("pending").unwrap_or(&Value::Null);
    let Some(branch) = pending["branch"]
        .as_str()
        .or_else(|| queued.get("worktree")?["branch"].as_str())
    else {
        let message = "additional projects need the session worktree first".to_owned();
        return Some(Err(("internal", message)));
    };
    let base = pending["base"].as_str();
    let beside = crate::worktrees::create::beside(&ctx.config, dir)?;
    Some(
        crate::sessions::start::additional::plan(call, &ctx.config, &names, branch, base)?.map(
            |mut extras| {
                if beside {
                    extras.iter_mut().for_each(|e| e.planned.leave_setup());
                }
                extras
            },
        ),
    )
}
