//! automations/actions.ts `automationAction`: a queued run's action through its owner, behind the
//! guardrail with the run's approval and no force, kept in an `automation` receipt with the
//! trigger's Decision and the guardrail's: `send`, `open`, `skill`, `refresh` and `ask`.

use std::path::Path;

use serde_json::{Value, json};

use crate::automations::holder::{WAITING, to_holder};
use crate::automations::run_event::{event_of, with_event};
use crate::bots::goals::wake;
use crate::bots::waits::wake as waits;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// What an action did: its result and warning, or its failure.
pub type Done = Result<(Value, Option<String>), Failure>;

/// The failure a quiet call said, as the run's.
pub fn quiet_failure() -> Failure {
    let (_, message) = crate::cli::output::last_failure()
        .unwrap_or_else(|| (String::new(), "the ticket could not be read".to_owned()));
    Failure::internal(message)
}

/// `automationAction` for `run`: what the ledger keeps as its result, or the status the run takes
/// (`pending` when the guardrail asked, `queued` while it waits for a busy session, `skipped` for a
/// bot's preset or schedule that is not to run now, else `failed`) with the failure's message redacted; `None` before anything is done for the original's.
pub fn automation(call: &Call, run: &Value) -> Option<Result<Value, (&'static str, String)>> {
    let rule = &run["rule"];
    let (name, action) = (rule["name"].as_str()?, rule["run"].as_str()?);
    let project = rule["project"].as_str()?;
    let approved = run["approved"] == true;
    let config = crate::profile::config::loaded(call).ok()?;
    let secrets = crate::profile::config::secrets(&config);
    let home = std::env::var("HOME").ok()?;
    let vault = crate::receipts::write::vault_for(call)?;
    let profile = crate::profile::context::current(call);
    let argv = crate::cli::dispatch::argv()?;
    let mut decisions = Vec::new();
    if crate::shared::formats::js_json::truthy(&run["trigger"]["decision"]) {
        decisions =
            crate::receipts::decision_entries::decision_entries(&run["trigger"]["decision"]);
    }
    let mut inputs = json!({
        "automation": {"rule": name, "run": run["id"]},
        "trigger": run["trigger"],
        "action": action,
        "approved": approved,
    });
    if let Some(via) = run.get("via") {
        inputs["via"] = via.clone();
    }
    // An event rule's receipt names the event it ran for.
    if let Some(event) = event_of(&run["trigger"]) {
        inputs["event"] = json!(event);
    }
    let receipt = |status: &'static str, summary: String, outputs: Value, decisions: Vec<Value>| {
        crate::receipts::write::Action {
            kind_type: "action",
            kind: "automation",
            summary,
            project: scope(project).map(str::to_owned),
            session: None,
            agent: None,
            actor: None,
            status,
            decisions,
            inputs: inputs.clone(),
            outputs,
            cost: None,
        }
    };
    let kept = rule["bot"]
        .as_str()
        .and_then(|bot| crate::bots::store::get(call, bot).ok())
        .and_then(|bot| crate::bots::projects::keep(&bot, project, "run a rule").err());
    let built = match (rule["preset"].as_str(), rule["bot"].as_str()) {
        _ if kept.is_some() => kept.map(Err),
        (Some(preset), Some(bot)) => Some(wake::prompt(call, bot, preset)),
        // Its ticket is read once the bot can take it.
        (None, Some(bot)) if run["trigger"]["kind"] == "asked" => Some(
            crate::automations::to_bot::ready(call, bot, None)
                .and_then(|()| crate::bots::asks::prompt::text(call, rule, &run["trigger"])),
        ),
        // A schedule asks, not the person, and what a monitor read already is not read again. One
        // that waited was looked at when it came.
        (None, Some(bot))
            if (run["trigger"]["kind"] == "cron" || run["trigger"].get("look").is_some())
                && run["trigger"].get("excerpt").is_none()
                && !approved
                && run.get("reason").is_none() =>
        {
            wake::affords(call, bot).err().map(Err)
        }
        _ => None,
    };
    let (text, refused) = match built {
        Some(Ok(text)) => (Some(text), None),
        Some(Err(failure)) => (None, Some(failure)),
        None => (None, None),
    };
    let text = text.unwrap_or_else(|| match (rule["prompt"].as_str(), rule["goal"].as_str()) {
        (Some(prompt), _) => prompt.to_owned(),
        (None, Some(goal)) => goal.to_owned(),
        _ => format!(
            "{action} {}",
            rule["skill"].as_str().unwrap_or("imported items")
        ),
    });
    let text = if rule.get("monitor").is_some() {
        super::monitor::prompt(rule, &run["trigger"])
    } else {
        with_event(&text, &run["trigger"])
    };
    let target = rule["session"].as_str().unwrap_or(project);
    let done = match action {
        _ if refused.is_some() => Err(refused?),
        "send" => send(call, rule, approved, &text, target, &mut decisions)?,
        "open" => open(call, run, approved, &text, target, &mut decisions)?,
        "skill" => skill(call, run, approved, &text, target, &mut decisions)?,
        "refresh" => refresh(call, run, approved, &text, target, &mut decisions)?,
        "ask" => ask(call, run, approved, &text, &mut decisions)?,
        _ => return None,
    };
    match done {
        Ok((result, own)) => {
            let (kept, written) = crate::receipts::write::kept(
                vault,
                &profile,
                &argv,
                receipt(
                    "",
                    format!("Automation {name}: {action}"),
                    result.clone(),
                    decisions,
                ),
            );
            let mut data = result;
            data["automationReceipt"] = kept;
            if let Some(w) = crate::sessions::start::launch::join_warnings(own, written) {
                data["warning"] = json!(w);
            }
            Some(Ok(data))
        }
        Err(failure) => {
            crate::profile::managed::receipt::unasked(call, failure.code, &failure.message);
            let message = crate::shared::text::redact::whole(&failure.message, &home, &secrets);
            // Nothing was done: no receipt until the run is tried again, and none for a skip.
            if failure.code == wake::SKIPPED {
                return Some(Err(("skipped", message)));
            }
            if failure.code == WAITING && rule["preset"] == "heartbeat" {
                return Some(Err(("skipped", wake::BUSY.to_owned())));
            }
            if failure.code == WAITING {
                return Some(Err(("queued", message)));
            }
            if let Ok(vault) = &vault {
                let blocked = ["guardrail_blocked", "managed_blocked"].contains(&failure.code);
                let status = if blocked { "blocked" } else { "failed" };
                let error = json!({"error": {"code": failure.code, "message": message}});
                let a = receipt(
                    status,
                    format!("Automation {name} failed"),
                    error,
                    decisions,
                );
                crate::receipts::write::write(
                    vault,
                    &profile,
                    &argv,
                    a,
                    crate::shared::state::now_ms(),
                );
            }
            let ask = failure
                .details
                .as_ref()
                .is_some_and(|d| d["verdict"] == "ask")
                && failure.code == "guardrail_blocked";
            Some(Err((if ask { "pending" } else { "failed" }, message)))
        }
    }
}

/// The project a rule's action is checked and kept under: none in General.
fn scope(project: &str) -> Option<&str> {
    Some(project).filter(|p| *p != crate::sessions::record::store::GENERAL_PROJECT)
}

/// The `ask` action: the rule's prompt to its bot, once the bot's Home can take it, or the chat that
/// made a wait.
fn ask(
    call: &Call,
    run: &Value,
    approved: bool,
    text: &str,
    decisions: &mut Vec<Value>,
) -> Option<Done> {
    let rule = &run["rule"];
    let bot = rule["bot"].as_str()?;
    let check = rule.get("monitor").map(|_| run);
    let ready = match rule["when"] == "once" {
        true => waits::ready(call, run),
        false if check.is_some() => Ok(None),
        false => crate::automations::to_bot::ready(call, bot, None).map(|()| None),
    };
    let chat = match ready {
        Ok(chat) => chat,
        Err(failure) => return Some(Err(failure)),
    };
    if let Err(failure) = gate(call, rule, approved, text, bot, decisions)? {
        return Some(Err(failure));
    }
    let monitor_key = if check.is_some() && rule["when"] == "cron" {
        let record = match crate::bots::store::get(call, bot) {
            Ok(record) => record,
            Err(e) => return Some(Err(e)),
        };
        Some(super::monitor::checks::key(&record, rule))
    } else {
        None
    };
    let mut asked = crate::cli::output::quietly(|| match &chat {
        Some(chat) => waits::tell(call, chat, text, approved),
        None => crate::automations::to_bot::ask(call, bot, text, approved, check),
    });
    // Its Home was started and took nothing yet: a wait comes once, so it is sent when that can.
    if rule["when"] == "once"
        && let Err(failure) = &mut asked
        && failure.code == "timeout"
    {
        failure.code = crate::automations::holder::WAITING;
    }
    if let (Ok((result, _)), Some(key)) = (&mut asked, monitor_key) {
        result["monitorKey"] = json!(key);
    }
    Some(asked)
}

/// The guardrail's gate on the action, its Decision kept; a stop as the failure.
fn gate(
    call: &Call,
    rule: &Value,
    approved: bool,
    text: &str,
    target: &str,
    decisions: &mut Vec<Value>,
) -> Option<Result<(), Failure>> {
    let (action, project) = (rule["run"].as_str()?, rule["project"].as_str()?);
    let (check, gate) = crate::decisions::guardrail::gate::pass_with(
        call,
        action,
        target,
        text,
        scope(project),
        [false, approved, false],
    )?;
    decisions.extend(crate::receipts::decision_entries::decision_entries(
        &check.decision,
    ));
    Some(match gate {
        crate::decisions::guardrail::gate::Gate::Through(_) => Ok(()),
        crate::decisions::guardrail::gate::Gate::Blocked(message) => {
            Err(Failure::new("guardrail_blocked", message).with(check.value()))
        }
    })
}

/// The `open` action: a session of the rule's project with its goal, the run kept on its record.
fn open(
    call: &Call,
    run: &Value,
    approved: bool,
    text: &str,
    target: &str,
    decisions: &mut Vec<Value>,
) -> Option<Done> {
    let rule = &run["rule"];
    if let Err(failure) = gate(call, rule, approved, text, target, decisions)? {
        return Some(Err(failure));
    }
    let config = crate::profile::config::loaded(call).ok()?;
    let trigger = &run["trigger"];
    let project = rule["project"].as_str()?;
    // A pull request's branch: its holder is told, else a worktree on it starts.
    let branch = trigger["branch"]
        .as_str()
        .filter(|_| trigger["kind"] == "pr");
    if let Some(branch) = branch
        && let Some(told) = to_holder(call, &config, run, project, branch, text)?
    {
        return Some(told);
    }
    // A ticket's session starts as `mesa open --from <id>` does, the rule's goal after it.
    let (goal, from, notes) = match event_of(trigger).filter(|_| trigger["kind"] == "ticket") {
        Some(id) => {
            let goal = rule["goal"].as_str();
            let built = crate::cli::output::quietly(|| {
                crate::sources::imports::from_item(call, project, id, goal, None, false, true)
            })?;
            match built {
                Ok((goal, item, warning)) => (goal, Some(item), warning),
                Err(_) => return Some(Err(quiet_failure())),
            }
        }
        None => (Some(text.to_owned()), None, None),
    };
    let o = crate::sessions::start::open::Open {
        worker: false,
        project: Some(rule["project"].as_str()?),
        general: false,
        agent: Some(rule["agent"].as_str().unwrap_or("claude")),
        mode: None,
        model: None,
        effort: None,
        view: None,
        goal,
        parent: None,
        no_parent: false,
        after: None,
        branch: branch.map(str::to_owned),
        base: None,
        background: false,
        with: Vec::new(),
        from,
        attach: false,
        checkout: None,
        worktree: None,
        decided: None,
        cwd: None,
        automation: Some(json!({"rule": rule["name"], "run": run["id"]})),
        review: None,
        bot: None,
        slack: None,
        advisor: None,
        share: None,
    };
    Some(
        match crate::sessions::start::open::opened(call, config, &o)? {
            crate::sessions::start::open::Opened::Started(record, receipt, warning, _) => Ok((
                json!({"session": record.get("id")?, "receipt": receipt}),
                crate::sessions::start::launch::join_warnings(notes, warning),
            )),
            crate::sessions::start::open::Opened::Refused(failure) => Err(failure),
            // Said only for --with, which an automation never gives.
            crate::sessions::start::open::Opened::Said(_) => {
                Err(Failure::internal("the session did not open"))
            }
        },
    )
}

/// The `send` action: the rule's prompt to its session, which must be the rule's project's.
fn send(
    call: &Call,
    rule: &Value,
    approved: bool,
    text: &str,
    target: &str,
    decisions: &mut Vec<Value>,
) -> Option<Done> {
    if let Err(failure) = gate(call, rule, approved, text, target, decisions)? {
        return Some(Err(failure));
    }
    let id = rule["session"].as_str()?;
    let dir = crate::profile::context::path_of(call, "sessions");
    // store.get
    let session = match crate::sessions::record::store::find(Path::new(&dir), id)? {
        Ok(Some(session)) => session,
        Ok(None) => return Some(Err(Failure::new("not_found", format!("no session {id}")))),
        Err(()) => {
            return Some(Err(crate::sessions::record::lookups::session_failure(
                call, id,
            )?));
        }
    };
    if session.get("project") != Some(&rule["project"]) {
        let message = "automation target belongs to another project";
        return Some(Err(Failure::new("usage", message)));
    }
    let flags = crate::sessions::input::send::Flags {
        yes: approved,
        no_from: true,
        ..Default::default()
    };
    Some(
        match crate::sessions::input::send::sent_with(call, id, text, None, flags)? {
            Ok(done) => Ok((
                json!({"session": id, "receipt": done.receipt}),
                done.warning,
            )),
            Err(crate::sessions::input::send::Refused::Failed(failure)) => Err(failure),
        },
    )
}

/// The `refresh` action: the rule's project's imports refreshed changed-only, with notes unless the
/// rule turns them off; a notes run that failed fails it.
fn refresh(
    call: &Call,
    run: &Value,
    approved: bool,
    text: &str,
    target: &str,
    decisions: &mut Vec<Value>,
) -> Option<Done> {
    let rule = &run["rule"];
    if let Err(failure) = gate(call, rule, approved, text, target, decisions)? {
        return Some(Err(failure));
    }
    let options = crate::sources::imports::refresh::Options {
        changed_only: true,
        agent: Some(rule["agent"].as_str().unwrap_or("claude").to_owned()),
        yes: Some(approved),
        automation: Some(json!({"rule": rule["name"], "run": run["id"]})),
    };
    let notes = rule["notes"].as_bool().unwrap_or(true);
    let project = rule["project"].as_str()?;
    let done = match crate::sources::imports::refresh::run(call, project, &[], notes, &options)? {
        Ok(done) => done,
        Err(failure) => return Some(Err(failure)),
    };
    let r = &done.result;
    let failed = |n: &Value| n["ok"] == false;
    if failed(&r["notes"])
        || r["notesRuns"]
            .as_array()
            .is_some_and(|runs| runs.iter().any(failed))
    {
        let reason = r["notes"]["reason"]
            .as_str()
            .unwrap_or("refresh notes failed");
        return Some(Err(Failure::internal(reason)));
    }
    let mut result =
        json!({"checked": r["checked"], "skipped": r["skipped"], "refreshed": r["refreshed"]});
    if let Some(retried) = r.get("notesRetried") {
        result["notesRetried"] = retried.clone();
    }
    let (receipt, warning) = done.recorded;
    result["receipt"] = receipt;
    Some(Ok((result, warning)))
}

/// The `skill` action: the rule's skill run headless on its project with its args, waited on;
/// a run that is not ok fails with its reason.
fn skill(
    call: &Call,
    run: &Value,
    approved: bool,
    text: &str,
    target: &str,
    decisions: &mut Vec<Value>,
) -> Option<Done> {
    let rule = &run["rule"];
    if let Err(failure) = gate(call, rule, approved, text, target, decisions)? {
        return Some(Err(failure));
    }
    let config = crate::profile::config::open(call)?.ok()?;
    let args: Vec<String> = rule["args"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let input = crate::sessions::run::skill::RunInput {
        skill: rule["skill"].as_str()?,
        project: Some(rule["project"].as_str()?),
        session: None,
        agent: Some(rule["agent"].as_str().unwrap_or("claude")),
        args: &args,
        input: None,
        code: None,
        model: None,
        flags: false,
        yes: approved,
        automation: Some(json!({"rule": rule["name"], "run": run["id"]})),
        detached: false,
    };
    Some(
        match crate::sessions::run::skill::run_text(call, config, &input, &|_| Some(()))? {
            Ok(done) if done.get("ok") == Some(&json!(true)) => Ok((
                json!({"session": done["session"], "receipt": done["receipt"]}),
                done.get("warning")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            )),
            Ok(done) => {
                let reason = done.get("reason").and_then(Value::as_str);
                Err(Failure::internal(reason.unwrap_or("skill run failed")))
            }
            Err(failure) => Err(failure),
        },
    )
}
