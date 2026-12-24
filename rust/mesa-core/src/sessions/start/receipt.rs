//! A session start's receipt: kept when the agent starts with its checks off or a guardrail let the
//! start through, and the one of a start the guardrail stopped.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::agents::command as agents;
use crate::agents::permission_modes;
use crate::cli::dispatch::Call;
use crate::sessions::start::launch::{Ctx, GENERAL};
use crate::sessions::start::open::Open;

type Record = Map<String, Value>;

/// lifecycle.ts `open`'s receipt inputs, the goal as receiptText cuts it (`short`).
fn open_inputs(o: &Open, short: Option<&str>) -> Map<String, Value> {
    let mut inputs = Map::new();
    if let Some(p) = o.project {
        inputs.insert("project".into(), json!(p));
    }
    if o.general {
        inputs.insert("general".into(), json!(true));
    }
    inputs.insert("agent".into(), o.agent.map_or(Value::Null, |a| json!(a)));
    for (key, value) in [("mode", o.mode), ("model", o.model), ("effort", o.effort)] {
        if let Some(v) = value {
            inputs.insert(key.into(), json!(v));
        }
    }
    if o.background {
        inputs.insert("background".into(), json!(true));
    }
    if let Some(v) = o.view {
        inputs.insert("view".into(), json!(v));
    }
    if let Some(s) = short {
        inputs.insert("goal".into(), json!(s));
    }
    if let Some(share) = &o.share {
        inputs.insert("fromShare".into(), json!(share.id));
    }
    if let Some(p) = o.parent {
        inputs.insert("parent".into(), json!(p));
    }
    if o.no_parent {
        inputs.insert("noParent".into(), json!(true));
    }
    if o.worker {
        inputs.insert("worker".into(), json!(true));
    }
    if let Some(a) = o.after {
        inputs.insert("after".into(), json!(a));
    }
    if let Some(b) = &o.branch {
        inputs.insert("branch".into(), json!(b));
    }
    if let Some(b) = o.base {
        inputs.insert("base".into(), json!(b));
    }
    if let Some(c) = o.checkout {
        inputs.insert("checkout".into(), json!(c));
    }
    if let Some(c) = o.cwd {
        inputs.insert("cwd".into(), json!(c));
    }
    if !o.with.is_empty() {
        inputs.insert("with".into(), json!(o.with));
    }
    inputs
}

/// The start's guardrail receipt (session-receipt.ts `startedReceipt`, recorder.ts `succeeded`):
/// kept when the agent starts with flags that turn off its checks (launchGuardrail); its
/// `{id, path}` or null, and the warning when it cannot be written.
pub(super) fn receipt(ctx: &Ctx, o: &Open, r: &Record) -> Option<(Value, Option<String>)> {
    let given = o.goal.as_deref();
    let inputs = |short: Option<&str>| open_inputs(o, short);
    let mut outputs = Map::new();
    outputs.insert("window".into(), r["tmux"]["window"].clone());
    if let Some(id) = r.get("agentSessionId") {
        outputs.insert("agentSessionId".into(), id.clone());
    }
    outputs.insert("lastState".into(), r["lastState"].clone());
    outputs.insert(
        "parent".into(),
        r.get("parent").cloned().unwrap_or(Value::Null),
    );
    if let Some(w) = r.get("worktree") {
        outputs.insert("worktree".into(), w.clone());
    }
    if let Some(a) = r.get("additional") {
        outputs.insert("additional".into(), a.clone());
    }
    let project = r["project"].as_str()?;
    let summary = format!(
        "Opened session {} on {}",
        r["id"].as_str()?,
        crate::sessions::record::store::project_label(project)
    );
    let agent = r["agent"].as_str();
    let receipt = Receipt {
        session: None,
        agent_named: agent,
        given,
        inputs: &inputs,
        decided: o.decided,
    };
    kept_receipt(ctx, r, &receipt, outputs, summary)
}

/// What a started session's receipt says beyond its record (`guardrail_receipt`'s words).
pub(crate) struct Receipt<'a> {
    pub session: Option<&'a str>,
    pub agent_named: Option<&'a str>,
    pub given: Option<&'a str>,
    pub inputs: &'a dyn Fn(Option<&str>) -> Map<String, Value>,
    /// The guardrail's decision and override (`Open::decided`).
    pub decided: Option<(&'a Value, Option<&'static str>)>,
}

/// session-receipt.ts `launchGuardrail`: an interactive agent's launch flags that turn off its
/// checks, and the sandbox widened for its additional projects, under the profile's `agents`.
pub(crate) fn launch_guardrail(agents_config: &Value, r: &Record) -> Map<String, Value> {
    let mut out = Map::new();
    let agent = r["agent"].as_str().unwrap_or_default();
    if r["kind"] != "interactive" || agent == "terminal" || r["lastState"]["state"] == "queued" {
        return out;
    }
    let agents_config = &permission_modes::session_defaults(
        agents_config,
        r.get("permissionMode").and_then(Value::as_str),
    );
    let truthy = |k: &str| {
        r.get(k)
            .is_some_and(crate::shared::formats::js_json::truthy)
    };
    if truthy("resumedFrom") && truthy("backgroundId") {
        return out;
    }
    let mode = r.get("mode").and_then(Value::as_str);
    let flags = agents::dangerous_flags(agent, agents_config, mode);
    if !flags.is_empty() {
        out.insert("dangerousFlags".into(), json!(flags.join(" ")));
    }
    if agents::sandbox_override(
        agent,
        agents_config,
        &crate::sessions::start::additional::dirs(r),
    ) {
        out.insert(
            "sandboxOverride".into(),
            json!("read-only to workspace-write"),
        );
    }
    out
}

/// recorder.ts `failed` for `open` stopped by the guardrail on its goal: its blocked receipt, with
/// the decision, written or not; best effort.
pub fn blocked_receipt(call: &Call, o: &Open, decision: &Value, message: &str) -> Option<()> {
    let goal = o.goal.as_deref().unwrap_or_default();
    let config = crate::profile::config::loaded(call).ok()?;
    let secrets = crate::decisions::guardrail::secrets(Some(&config))?;
    let (short, argv) = crate::receipts::write::receipt_text(goal, &secrets)?;
    let vault = crate::receipts::write::vault_for(call)?.ok()?;
    let error = json!({"code": "guardrail_blocked", "message": crate::shared::text::redact::text(message, &secrets)});
    let action = crate::receipts::write::Action {
        kind_type: "session",
        kind: "guardrail",
        summary: format!(
            "Could not open a session on {}",
            o.project.unwrap_or("General")
        ),
        project: None,
        session: None,
        actor: None,
        agent: None,
        status: "blocked",
        decisions: crate::receipts::decision_entries::decision_entries(decision),
        inputs: Value::Object(open_inputs(o, o.goal.as_ref().map(|_| short.as_str()))),
        outputs: json!({"error": error}),
        cost: None,
    };
    let profile = crate::profile::context::current(call);
    crate::receipts::write::write(
        &vault,
        &profile,
        &argv,
        action,
        crate::shared::state::now_ms(),
    );
    Some(())
}

/// A started session's receipt (session-receipt.ts `recordStart`, recorder.ts `succeeded`), kept
/// as a guardrail receipt only when its launch turns the agent's checks off (launchGuardrail):
/// `inputs` given the goal as receiptText cuts it, `outputs` before the dangerous flags; `agent`
/// the receipt names (the started session's, unless the action names none), and its `session`
/// (the started one's, unless the action names another).
#[allow(clippy::too_many_arguments)]
pub(crate) fn guardrail_receipt(
    ctx: &Ctx,
    r: &Record,
    session: Option<&str>,
    agent_named: Option<&str>,
    given: Option<&str>,
    inputs: &dyn Fn(Option<&str>) -> Map<String, Value>,
    outputs: Map<String, Value>,
    summary: String,
) -> Option<(Value, Option<String>)> {
    let receipt = Receipt {
        session,
        agent_named,
        given,
        inputs,
        decided: None,
    };
    kept_receipt(ctx, r, &receipt, outputs, summary)
}

/// `guardrail_receipt`, also kept when the guardrail's override let the start through (receipt
/// policy.ts `keepSuccess`), with its decision.
fn kept_receipt(
    ctx: &Ctx,
    r: &Record,
    receipt: &Receipt,
    mut outputs: Map<String, Value>,
    summary: String,
) -> Option<(Value, Option<String>)> {
    let Receipt {
        session,
        agent_named,
        given,
        inputs,
        decided,
    } = *receipt;
    let how = decided.and_then(|(_, how)| how);
    let guard = launch_guardrail(&ctx.config["agents"], r);
    if guard.is_empty() && how.is_none() {
        return Some((Value::Null, None));
    }
    let Some(vault) = ctx.config["vault"].as_str().map(str::to_owned) else {
        return Some((
            Value::Null,
            Some("no receipt: the profile has no vault yet".into()),
        ));
    };
    if !crate::receipts::write::accepts_mesa_writes(Path::new(&vault))? {
        return Some((
            Value::Null,
            Some(format!(
                "no receipt: {vault} is not a vault; run mesa vault init"
            )),
        ));
    }
    let secrets = crate::decisions::guardrail::secrets(Some(&ctx.config))?;
    // receiptText: the goal the person gave, redacted and cut to 80 characters, in inputs and argv.
    let (short, argv) = crate::receipts::write::receipt_text(given.unwrap_or_default(), &secrets)?;
    let short = given.map(|_| short);
    outputs.extend(guard);
    if let Some(how) = how {
        outputs.insert("override".into(), json!(how));
    }
    let project = r["project"].as_str()?;
    let action = crate::receipts::write::Action {
        kind_type: "session",
        kind: "guardrail",
        summary,
        project: (project != GENERAL).then(|| project.to_owned()),
        session: Some(session.unwrap_or(r["id"].as_str()?).to_owned()),
        actor: None,
        agent: agent_named.map(str::to_owned),
        status: "ok",
        decisions: decided.map_or_else(Vec::new, |(d, _)| {
            crate::receipts::decision_entries::decision_entries(d)
        }),
        inputs: Value::Object(inputs(short.as_deref())),
        outputs: Value::Object(outputs),
        cost: None,
    };
    let ms = crate::shared::state::now_ms();
    let written =
        crate::receipts::write::write(Path::new(&vault), &ctx.profile, &argv, action, ms)?;
    Some((written, None))
}
