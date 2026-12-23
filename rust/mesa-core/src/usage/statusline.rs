//! `mesa statusline` (usage/statusline.ts `statusLineService`, agents/claude/statusline.ts
//! `userStatusLineCommand`): the user's own statusLine command run with the same stdin, then the
//! calling session's estimated cost (usage/session_cost.rs). What fails is left out, so the user's line
//! still shows; under the user's command (`MESA_STATUS_LINE`) it prints nothing.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

/// `NESTED_STATUS_LINE_VAR`.
const NESTED: &str = "MESA_STATUS_LINE";
/// How long the user's own status line may run before Mesa shows its cost alone.
const USER_LINE_TIMEOUT_S: u64 = 5;

/// Whether this runs under the user's own status line command.
pub fn nested() -> bool {
    std::env::var_os(NESTED).is_some_and(|v| !v.is_empty())
}

pub fn answer(call: &Call, payload: &str) -> ExitCode {
    if nested() {
        let data = json!({"line": "", "user": null, "session": null, "estimatedCostUsd": null});
        return say_data(call.json, &data, "");
    }
    let user = user_line(payload);
    let (session, cost) = caller_cost(call);
    let shown = cost.map(|c| format!("{} est.", crate::shared::formats::js_json::usd(c, Some(2))));
    let line = [user.as_deref(), shown.as_deref()]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ");
    let data = json!({"line": line, "user": user, "session": session,
        "estimatedCostUsd": cost.map(crate::shared::formats::js_json::number)});
    say_data(call.json, &data, &line)
}

/// `userLine`: what the user's own command printed, its trailing newlines cut; `None` with none,
/// or when it failed or ran past its time.
fn user_line(payload: &str) -> Option<String> {
    let cwd = std::env::current_dir().ok()?;
    let input = crate::shared::formats::js_json::parse(payload).flatten();
    let dir = input.as_ref().filter(|i| !i.is_null()).and_then(|i| {
        let named = &i["workspace"]["project_dir"];
        let dir = if named.is_null() { &i["cwd"] } else { named };
        dir.as_str().filter(|d| !d.is_empty())
    });
    let project = dir.map_or(cwd, PathBuf::from);
    let command = user_command(&project)?;
    let ran = crate::shared::process::shell(
        &command,
        USER_LINE_TIMEOUT_S,
        &[(NESTED, "1")],
        payload.as_bytes(),
    )?;
    ran.ok.then(|| ran.stdout.trim_end_matches('\n').to_owned())
}

/// `userStatusLineCommand`: in Claude's precedence, the project's local settings, its shared
/// settings, then the user's; this mesa's own is never the user's.
fn user_command(project: &Path) -> Option<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let claude = std::env::var("CLAUDE_CONFIG_DIR")
        .ok()
        .filter(|d| !d.is_empty())
        .map_or_else(|| Path::new(&home).join(".claude"), PathBuf::from);
    let files = [
        project.join(".claude/settings.local.json"),
        project.join(".claude/settings.json"),
        claude.join("settings.json"),
    ];
    for file in files {
        // hooks.ts `read`: a file that is not a JSON object throws, and is passed over.
        let Some(Value::Object(settings)) = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            continue;
        };
        let line = &settings.get("statusLine").cloned().unwrap_or(Value::Null);
        let Some(command) = line["command"].as_str() else {
            continue;
        };
        if line["type"] != "command" || crate::shared::formats::schema::js_trim(command).is_empty()
        {
            continue;
        }
        let mine = crate::shared::self_path::me().map(|words| {
            let mut words: Vec<String> = words
                .iter()
                .map(|w| crate::shared::process::shell_word(w))
                .collect();
            words.push("statusline".into());
            words.join(" ")
        });
        return (mine.as_deref() != Some(command)).then(|| command.to_owned());
    }
    None
}

/// `callerCost`: the calling Mesa session and its estimated cost, each null when unknown.
fn caller_cost(call: &Call) -> (Option<String>, Option<f64>) {
    let found = (|| {
        let profile = crate::profile::context::current(call);
        let sessions = PathBuf::from(crate::profile::context::path_of(call, "sessions"));
        let record = Value::Object(crate::sessions::record::store::caller(&profile, &sessions)?.0?);
        Some((record, sessions))
    })();
    let Some((record, sessions)) = found else {
        return (None, None);
    };
    let id = record["id"].as_str().map(str::to_owned);
    let costs = crate::profile::context::path_of(call, "costs");
    let config = crate::profile::context::path_of(call, "config");
    let cost =
        crate::usage::session_cost::cost(&sessions, Path::new(&costs), Path::new(&config), &record);
    (id, cost)
}
