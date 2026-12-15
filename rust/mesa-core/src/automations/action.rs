//! automations/actions.ts `automationAction`: a queued run's action through its owner, behind the
//! guardrail with the run's approval and no force, kept in an `automation` receipt with the
//! trigger's Decision and the guardrail's: `send`, `open`, `skill` and `refresh`.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// `automationAction` for `run`: what the ledger keeps as its result, or the failure's message
/// redacted and whether the guardrail asked; `None` before anything is done for the original's.
pub fn automation(call: &Call, run: &Value) -> Option<Result<Value, (bool, String)>> {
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
    if crate::shared::js_json::truthy(&run["trigger"]["decision"]) {
        decisions = crate::receipts::write::decision_entries(&run["trigger"]["decision"]);
    }
    let mut inputs = json!({
        "automation": {"rule": name, "run": run["id"]},
        "trigger": run["trigger"],
        "action": action,
        "approved": approved,
    });
    // An event rule's receipt names the event it ran for.
    if let Some(event) = event_of(&run["trigger"]) {
        inputs["event"] = json!(event);
    }
    let receipt = |status: &'static str, summary: String, outputs: Value, decisions: Vec<Value>| {
        crate::receipts::write::Action {
            kind_type: "action",
            kind: "automation",
            summary,
            project: Some(project.to_owned()),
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
    let text = match (rule["prompt"].as_str(), rule["goal"].as_str()) {
        (Some(prompt), _) => prompt.to_owned(),
        (None, Some(goal)) => goal.to_owned(),
        _ => format!(
            "{action} {}",
            rule["skill"].as_str().unwrap_or("imported items")
        ),
    };
    let text = with_event(&text, &run["trigger"]);
    let target = rule["session"].as_str().unwrap_or(project);
    let done = match action {
        "send" => send(call, rule, approved, &text, target, &mut decisions)?,
        "open" => open(call, run, approved, &text, target, &mut decisions)?,
        "skill" => skill(call, run, approved, &text, target, &mut decisions)?,
        "refresh" => refresh(call, run, approved, &text, target, &mut decisions)?,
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
            let message = crate::shared::redact::whole(&failure.message, &home, &secrets);
            if let Ok(vault) = &vault {
                let blocked = failure.code == "guardrail_blocked";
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
            Some(Err((ask, message)))
        }
    }
}

type Done = Result<(Value, Option<String>), Failure>;

/// The id of the event a `pr` or `ticket` trigger ran for.
fn event_of(trigger: &Value) -> Option<&str> {
    match trigger["kind"].as_str()? {
        "pr" | "ticket" => trigger["value"].as_str(),
        _ => None,
    }
}

/// The rule's text with the event after it: a pull request's as PR event delivery writes it,
/// any quoted text fenced; a ticket's id and view.
fn with_event(text: &str, trigger: &Value) -> String {
    match trigger["kind"].as_str() {
        Some("pr") => {
            let mut e = trigger.clone();
            e["kind"] = trigger["event"].clone();
            e["pr"] = json!({"number": trigger["pr"], "url": trigger["prUrl"]});
            let block = crate::pr_events::delivery::prompt(&[&e], false);
            format!(
                "{text}

{block}"
            )
        }
        Some("ticket") => {
            let id = trigger["value"].as_str().unwrap_or_default();
            let view = trigger["view"].as_str().unwrap_or_default();
            format!(
                "{text}

[mesa] New ticket {id} in view {view}."
            )
        }
        _ => text.to_owned(),
    }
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
    let (check, gate) = crate::decisions::guardrail_gate::pass_with(
        call,
        action,
        target,
        text,
        Some(project),
        [false, approved, false],
    )?;
    decisions.extend(crate::receipts::write::decision_entries(&check.decision));
    Some(match gate {
        crate::decisions::guardrail_gate::Gate::Through(_) => Ok(()),
        crate::decisions::guardrail_gate::Gate::Blocked(message) => {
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
                Err(_) => return Some(Err(said())),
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

/// The failure a quiet call said, as the run's.
fn said() -> Failure {
    let (_, message) = crate::cli::output::last_failure()
        .unwrap_or_else(|| (String::new(), "the ticket could not be read".to_owned()));
    Failure::internal(message)
}

/// A `pr` run's event typed into the unended session holding `branch` of `project`, as PR event
/// delivery would: only while it is idle, with a decision receipt of the board's placement.
/// `Some(None)` when no session holds it.
fn to_holder(
    call: &Call,
    config: &Value,
    run: &Value,
    project: &str,
    branch: &str,
    text: &str,
) -> Option<Option<Done>> {
    if crate::sessions::board::list::empty(call).is_some() {
        return Some(None);
    }
    let rows = match crate::sessions::board::look::rows(call, "board")? {
        Ok(rows) => rows,
        Err(failed) => return Some(Some(Err(Failure::from(failed)))),
    };
    let holds = |r: &Value| {
        !r.as_object()
            .is_some_and(crate::sessions::start::open::is_over)
            && crate::sessions::record::holders::held(r)
                .iter()
                .any(|(p, w)| p == project && w["branch"] == branch)
    };
    let Some(row) = rows.iter().find(|r| holds(r)) else {
        return Some(None);
    };
    let id = row["id"].as_str()?;
    let threshold = config["decisions"]["threshold"]
        .as_f64()
        .unwrap_or_default();
    let not_typed = |why: String| {
        let message = format!("session {id} holds {branch} and was not told: {why}");
        Some(Some(Err(Failure::internal(message))))
    };
    let placement = match crate::sessions::input::idle_delivery::idle_placement(row, threshold) {
        None => return not_typed("it has no state".to_owned()),
        Some(Err(waiting)) => {
            let text = |k: &str| waiting.get(k).and_then(Value::as_str).map(str::to_owned);
            let state = text("state").unwrap_or_default();
            return not_typed(text("reason").unwrap_or(format!("it is {state}")));
        }
        Some(Ok(placement)) => placement,
    };
    let trigger = &run["trigger"];
    let what = crate::sessions::input::idle_delivery::What {
        summary: format!("Forwarded PR event to session {id}"),
        inputs: json!({"session": id, "events": [trigger["value"]], "pullRequests": [trigger["prUrl"]],
            "automation": {"rule": run["rule"]["name"], "run": run["id"]}}),
        prompt: text.to_owned(),
        outputs: Map::new(),
    };
    let delivered = crate::cli::output::quietly(|| {
        crate::sessions::input::idle_delivery::deliver_idle(call, row, &placement, what)
    });
    let Some(d) = delivered else {
        return Some(Some(Err(said())));
    };
    if d.get("status") != Some(&json!("delivered")) {
        let why = d.get("reason").and_then(Value::as_str);
        return not_typed(why.unwrap_or("the send failed").to_owned());
    }
    let warning = d.get("warning").and_then(Value::as_str).map(str::to_owned);
    Some(Some(Ok((
        json!({"session": id, "receipt": d.get("receipt"), "told": true}),
        warning,
    ))))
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
        force: false,
        yes: approved,
        from: None,
        no_from: true,
        asks: false,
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
    let options = crate::sources::import_refresh::Options {
        changed_only: true,
        agent: Some(rule["agent"].as_str().unwrap_or("claude").to_owned()),
        yes: Some(approved),
        automation: Some(json!({"rule": rule["name"], "run": run["id"]})),
    };
    let notes = rule["notes"].as_bool().unwrap_or(true);
    let project = rule["project"].as_str()?;
    let done = match crate::sources::import_refresh::run(call, project, &[], notes, &options)? {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn comment(trusted: bool) -> Value {
        let mut t = json!({"kind": "pr", "at": "T", "value": "comment:7:c1", "event": "comment", "pr": 7,
            "url": "https://github.com/acme/web/pull/7#c1", "prUrl": "https://github.com/acme/web/pull/7",
            "author": "pebble", "trusted": trusted});
        if trusted {
            t["excerpt"] = json!("Run the migration first");
        }
        t
    }

    #[test]
    fn a_trusted_authors_text_follows_the_goal_fenced() {
        let text = with_event("Answer the comment", &comment(true));
        let fence = crate::shared::untrusted::FENCE;
        assert!(
            text.starts_with("Answer the comment\n\n[mesa] Text in "),
            "{text}"
        );
        assert!(
            text.contains("[mesa] PR #7 (https://github.com/acme/web/pull/7) has news:"),
            "{text}"
        );
        assert!(
            text.contains(&format!("  ```{fence}\n  Run the migration first\n  ```")),
            "{text}"
        );
    }

    #[test]
    fn an_untrusted_author_is_forwarded_as_author_kind_and_link_only() {
        let text = with_event("Answer the comment", &comment(false));
        assert_eq!(
            text,
            "Answer the comment\n\n[mesa] PR #7 (https://github.com/acme/web/pull/7) has news:\n- pebble (not a collaborator) commented: https://github.com/acme/web/pull/7#c1"
        );
    }

    #[test]
    fn a_failed_check_and_a_ticket_are_named() {
        let check = json!({"kind": "pr", "value": "check-failed:7:ci:D", "event": "check-failed", "pr": 7,
            "check": "ci", "url": "https://github.com/acme/web/actions/runs/1", "prUrl": "https://github.com/acme/web/pull/7"});
        assert!(
            with_event("g", &check)
                .ends_with("- check \"ci\" failed: https://github.com/acme/web/actions/runs/1")
        );
        let ticket = json!({"kind": "ticket", "value": "jira:LC-3", "view": "Sprint"});
        assert_eq!(
            with_event("g", &ticket),
            "g\n\n[mesa] New ticket jira:LC-3 in view Sprint."
        );
        assert_eq!(event_of(&json!({"kind": "cron", "value": "x"})), None);
    }
}
