//! `git push` and `git pull` (git/service.ts `sync` over git/sync.ts `gitTracking` and
//! `syncGit`): the branch's configured upstream, the guardrail on `git <action> <remote>
//! <upstream>`, then HEAD pushed to it or a fast-forward pulled into a clean checkout. A guardrail
//! receipt is kept when the guardrail stopped it or a person overrode it (receipts/policy.ts).

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::guardrail_gate::Gate;
use crate::output::fail_with;
use crate::schema::js_trim;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.arg("project");
    let action = call.name.strip_prefix("git ").unwrap_or_default();
    let checkout = match crate::git::selected_checkout(call, project)? {
        Ok(checkout) => checkout,
        Err(code) => return Some(code),
    };
    let target = match crate::git::tracked(checkout) {
        Ok(target) => target,
        Err(failed) => return Some(failed.print(json)),
    };
    let s = |k: &str| target[k].as_str().unwrap_or_default().to_owned();
    let (branch, remote, upstream) = (s("branch"), s("remote"), s("upstream"));
    // The receipt's place and words, settled before the gate logs.
    let config = match crate::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let secrets = crate::config::secrets(&config);
    let vault = crate::receipt_write::vault_for(call)?;
    let profile = crate::profile::current(call);
    // The front door read the arguments as UTF-8 to make this call.
    let argv = crate::dispatch::argv().unwrap_or_default();
    let mut inputs = Map::new();
    inputs.insert("project".into(), json!(project));
    if let Some(checkout) = call.values.value("checkout") {
        inputs.insert("checkout".into(), json!(checkout));
    }
    inputs.insert("action".into(), json!(action));
    inputs.insert("yes".into(), json!(call.values.given("yes")));
    let (check, gate) = crate::guardrail_gate::pass(
        call,
        action,
        &format!("{remote}/{upstream}"),
        &format!("git {action} {remote} {upstream}"),
        Some(project),
        true,
    )?;
    let receipt =
        |summary: String, project: Option<String>, status, outputs| crate::receipt_write::Action {
            kind_type: "action",
            kind: "guardrail",
            summary,
            project,
            status,
            decisions: crate::receipt_write::decision_entries(&check.decision),
            inputs: Value::Object(inputs.clone()),
            outputs,
            ..Default::default()
        };
    let override_ = match gate {
        Gate::Through(o) => o,
        Gate::Blocked(message) => {
            // recorder.ts `failed`: a guardrail stop keeps its receipt, written or not.
            if let Ok(vault) = &vault {
                let error = json!({"code": "guardrail_blocked", "message": crate::redact::text(&message, &secrets)});
                let summary = format!("Could not {action} {project}");
                let a = receipt(summary, None, "blocked", json!({"error": error}));
                crate::receipt_write::write(vault, &profile, &argv, a, crate::state::now_ms());
            }
            return Some(fail_with(
                json,
                "guardrail_blocked",
                &message,
                Some(check.value()),
            ));
        }
    };
    let synced = match sync(&target, action, &remote, &upstream) {
        Ok(synced) => synced,
        Err(failed) => return Some(failed.print(json)),
    };
    let mut data = target.clone();
    data["action"] = json!(action);
    data["before"] = json!(synced.0);
    data["after"] = json!(synced.1);
    data["output"] = json!(synced.2);
    let kept = match override_ {
        Some(o) => {
            data["override"] = json!(o);
            let summary = if action == "push" {
                format!("push {branch} to {remote}/{upstream}")
            } else {
                format!("pull {branch} from {remote}/{upstream}")
            };
            let outputs = json!({"remote": remote, "upstream": upstream, "before": synced.0, "after": synced.1, "override": o});
            let a = receipt(summary, Some(project.to_owned()), "", outputs);
            crate::receipt_write::kept(vault, &profile, &argv, a)
        }
        None => (Value::Null, None),
    };
    let text = if action == "push" {
        format!("pushed {branch} to {remote}/{upstream}")
    } else {
        format!("pulled {remote}/{upstream} into {branch}")
    };
    Some(crate::receipt_write::recorded(json, data, &text, kept))
}

/// `syncGit`: HEAD before and after, and git's output, trimmed; or core's refusal.
fn sync(
    target: &Value,
    action: &str,
    remote: &str,
    upstream: &str,
) -> Result<(String, String, String), crate::tmux::Failed> {
    let usage = |m: String| crate::tmux::Failed::new("usage", m);
    let cwd = target["checkout"]["path"].as_str().unwrap_or_default();
    let head = crate::git::command(cwd, &["rev-parse", "--verify", "HEAD"], 5)?;
    if !head.ok {
        return Err(usage(format!("cannot {action} without a commit")));
    }
    if action == "pull" {
        let status = crate::git::command(cwd, &["status", "--porcelain=v1", "-z"], 5)?;
        if !status.ok {
            let detail = status.detail().unwrap_or_default();
            return Err(usage(format!(
                "cannot check the checkout before pull: {detail}"
            )));
        }
        if !status.stdout.is_empty() {
            return Err(usage(
                "commit or stash checkout changes before pulling".into(),
            ));
        }
    }
    let to = format!("HEAD:refs/heads/{upstream}");
    let args: [&str; 4] = if action == "push" {
        ["push", "--porcelain", remote, &to]
    } else {
        ["pull", "--ff-only", remote, upstream]
    };
    let result = crate::git::command(cwd, &args, 120)?;
    if !result.ok {
        let detail = result.detail().unwrap_or_default();
        return Err(usage(format!(
            "cannot {action} {remote}/{upstream}: {detail}"
        )));
    }
    let before = js_trim(&head.stdout).to_owned();
    let after = if action == "pull" {
        let updated = crate::git::command(cwd, &["rev-parse", "--verify", "HEAD"], 5)?;
        if !updated.ok {
            let message = format!("{action} succeeded but HEAD is unreadable");
            return Err(crate::tmux::Failed::new("internal", message));
        }
        js_trim(&updated.stdout).to_owned()
    } else {
        before.clone()
    };
    Ok((before, after, js_trim(&result.stdout).to_owned()))
}
