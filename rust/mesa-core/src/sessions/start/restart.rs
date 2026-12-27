//! Reopening the same session on a switch, wake or resume.

use std::path::Path;

use serde_json::{Map, Value};

use super::launch::Ctx;
use crate::agents::command as agents;

/// Codex and Antigravity assign their own ids. Until the first message an ordinary
/// session can reopen in the same folder without a native conversation.
pub(crate) fn empty(r: &Map<String, Value>) -> bool {
    r.get("kind").is_some_and(|v| v == "interactive")
        && matches!(
            r.get("agent").and_then(Value::as_str),
            Some("codex" | "antigravity")
        )
        && ![
            "goal",
            "forkOf",
            "adopted",
            "pending",
            "after",
            "bot",
            "permissionMode",
        ]
        .iter()
        .any(|k| r.contains_key(*k))
        && !r
            .get("events")
            .and_then(Value::as_array)
            .is_some_and(|events| events.iter().any(|e| e["type"] == "send"))
}

/// A prompt typed in the terminal is recorded by the hook alone.
pub(super) fn unprompted(ctx: &Ctx, r: &Map<String, Value>) -> bool {
    empty(r)
        && r.get("id").and_then(Value::as_str).is_some_and(|id| {
            crate::hooks::events::read(&Path::new(&ctx.sessions).join("events"), id)
                .is_some_and(|events| !events.iter().any(|e| e["event"] == "UserPromptSubmit"))
        })
}

/// Carry the conversation and settings after the previous process has stopped.
pub(super) fn prepare(
    ctx: &Ctx,
    old: &Map<String, Value>,
    next: &mut Map<String, Value>,
    folder: &str,
) {
    let text = |key: &str| old.get(key)?.as_str();
    let Some(agent) = text("agent") else { return };
    if text("view") == Some("structured") {
        // Codex assigns a thread id before it writes a rollout. ACP can do the same.
        if let Some(id) = next.get("agentSessionId").and_then(Value::as_str)
            && (agent == "codex" && next.get("view").is_some_and(|v| v == "terminal")
                || unprompted(ctx, old))
            && crate::usage::readers::transcript(agent, id) == Some(None)
        {
            next.shift_remove("agentSessionId");
        }
        return;
    }
    if !next.contains_key("agentSessionId")
        && let Some(id) = crate::sessions::board::look::own_session_id(
            &ctx.home,
            Path::new(&ctx.logs),
            Path::new(&ctx.sessions),
            old,
            folder,
        )
    {
        next.insert("agentSessionId".into(), id.into());
    }
    if old.contains_key("permissionMode") || old.contains_key("bot") {
        return;
    }
    let since = crate::sessions::host::mode_kept::started_at(old)
        .max(text("startedAt").unwrap_or_default());
    let codex = next
        .get("agentSessionId")
        .and_then(Value::as_str)
        .filter(|_| agent == "codex")
        .and_then(|id| crate::usage::readers::transcript(agent, id).flatten())
        .and_then(|file| crate::agents::reading::codex_rollout::settings(&file, since));
    let context = old
        .get("context")
        .filter(|c| c["at"].as_str().is_some_and(|at| at >= since));
    // A resumed Claude conversation can predate this window. Only trust the
    // matching native transcript when the cached turn predates this process.
    let resumed = next
        .get("agentSessionId")
        .and_then(Value::as_str)
        .filter(|_| {
            agent == "claude"
                && context.is_none()
                && next.get("view").is_some_and(|v| v == "structured")
        })
        .and_then(|id| crate::usage::readers::transcript(agent, id).flatten())
        .and_then(|file| crate::sessions::board::readings::claude_context(&file).flatten());
    let Some(turn) = codex.as_ref().or(context).or(resumed.as_ref()) else {
        return;
    };
    if let Some(model) = turn["model"].as_str()
        && agents::session_model_refusal(agent, Some(model), None).is_none()
        && (agent != "claude" || !next.contains_key("model"))
    {
        next.insert("model".into(), model.into());
    }
    if let Some(level) = turn["effort"].as_str()
        && agents::efforts(agent).contains(&level)
        && (agent != "claude" || !next.contains_key("effort"))
    {
        next.insert("effort".into(), level.into());
    }
    if agent == "codex"
        && let Some(preset) = crate::agents::permission_modes::CODEX_PRESETS
            .iter()
            .find(|p| turn["approval_policy"] == p.1 && turn["sandbox_policy"]["type"] == p.3)
        && may_restore(&ctx.config["agents"]["codex"], next, preset.0, preset.3)
        && crate::profile::managed::agents::mode(agent, preset.0).is_ok()
    {
        next.insert("agentMode".into(), preset.0.into());
    }
}

/// A rollout may narrow a launch setting. A partial or custom profile is not a preset.
fn may_restore(profile: &Value, next: &Map<String, Value>, preset: &str, sandbox: &str) -> bool {
    if let Some(saved) = next.get("agentMode") {
        return saved == "full-access" || saved == preset || preset == "read-only";
    }
    profile.get("sandbox").is_none_or(|s| s == sandbox)
        && (preset != "full-access" || profile["approvalPolicy"] != "on-request")
}

/// One terminal launch for switch, wake and resume. An empty Claude session has a
/// reserved id, but --resume needs a transcript. Never replay the original goal.
pub(super) fn command(
    ctx: &Ctx,
    r: &Map<String, Value>,
    folder: &str,
    deny: &[String],
) -> Option<String> {
    let text = |key: &str| r.get(key)?.as_str();
    let agent = text("agent")?;
    let id = text("id")?;
    let mode = text("mode");
    let dirs = &crate::sessions::start::additional::dirs(r);
    let reads = crate::bots::home::reads::of(r);
    let launch = agents::Launch {
        defaults: &crate::agents::permission_modes::record_defaults(&ctx.config["agents"], r),
        model: text("model"),
        effort: text("effort"),
        reads: reads.as_deref(),
    };
    let conversation = text("backgroundId").or(text("agentSessionId"));
    if let Some(conversation) = conversation.filter(|sid| {
        agent != "claude"
            || text("goal").is_some()
            || crate::usage::readers::transcript(agent, sid) != Some(None)
    }) {
        agents::resume_command(
            agent,
            &launch,
            &agents::Resume {
                id,
                logs: &ctx.logs,
                conversation,
                folder,
                mode,
                dirs,
                disallowed: deny,
            },
        )
    } else {
        agents::start_command(
            agent,
            &launch,
            &agents::Start {
                id,
                logs: &ctx.logs,
                agent_session_id: conversation,
                goal: None,
                mode,
                dirs,
                disallowed: deny,
            },
        )
    }
}
