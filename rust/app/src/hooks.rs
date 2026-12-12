//! `mesa hooks status|install|uninstall` as core's agents/hooks-service.ts runs them: Claude
//! Code's and Codex's hook files, Antigravity's, the old MCP entries install removes, and the
//! pane-died hook on the profile's tmux server. Every file is read and checked before any is
//! written; install needs this mesa's command words (original.rs), the others only where an entry
//! or a running server is compared with them.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::hook_file::{self, Event, HookFile, Judged};
use crate::output::{fail, say_data};
use crate::{antigravity, codex_hooks};

/// claude/hooks.ts `HOOK_EVENTS`.
const CLAUDE_EVENTS: &[Event] = &[
    ("SessionStart", None, false),
    ("UserPromptSubmit", None, false),
    ("PermissionRequest", None, false),
    ("PreToolUse", Some("AskUserQuestion|Agent"), false),
    ("PostToolUse", None, true),
    ("Notification", None, true),
    ("SubagentStart", None, true),
    ("SubagentStop", None, true),
    ("Stop", None, false),
    ("SessionEnd", None, false),
];

/// `HOOKS_UPDATE_HINT`.
const UPDATE_HINT: &str = "needs an update: run `mesa hooks install`";

/// `claudeSettings`: under CLAUDE_CONFIG_DIR when set, else `~/.claude`.
fn claude(home: &Path) -> HookFile {
    let dir = match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => home.join(".claude"),
    };
    HookFile {
        path: dir.join("settings.json"),
        agent: "claude",
        events: CLAUDE_EVENTS,
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let home = PathBuf::from(std::env::var("HOME").ok().filter(|h| !h.is_empty())?);
    let found = crate::original::self_words();
    let known = found.is_some();
    let me = found.unwrap_or_default();
    let json = call.json;
    let checked = match statuses(&home, &me)? {
        Ok(checked) => checked,
        Err(message) => return Some(fail(json, "invalid_config", &message)),
    };
    match call.name.as_str() {
        "hooks status" => status(call, &home, &me, known, checked),
        "hooks install" if known => change(json, &home, &me, true),
        // Uninstalling compares no entry with this mesa: whatever it is, none is left.
        "hooks uninstall" => change(json, &home, &me, false),
        _ => None,
    }
}

/// Every agent's status, the first refusal as core meets it (claude, codex, antigravity).
fn statuses(home: &Path, me: &[String]) -> Judged<[Value; 3]> {
    let claude = hook_file::load(&claude(home).path)?
        .map(|loaded| hook_file::status_of(&claude(home), &loaded.settings, me));
    let codex = || codex_hooks::status(&codex_hooks::home(home), me);
    let agy = || antigravity::status(home, me);
    Some(match (claude, codex()?, agy()?) {
        (Ok(c), Ok(x), Ok(a)) => Ok([c, x, a]),
        (Err(m), _, _) | (_, Err(m), _) | (_, _, Err(m)) => Err(m),
    })
}

/// `needsUpdate`: installed once and out of date now.
fn needs_update(agents: &[Value; 3], mounts: &Value) -> bool {
    let codex = &agents[1];
    let once = agents
        .iter()
        .any(|a| a["installed"] == true || a["stale"] == true);
    agents.iter().any(|a| a["stale"] == true)
        || (codex["installed"] == true && codex["rules"] == false)
        || (once && mounts["left"] == true)
}

fn mark(on: bool) -> &'static str {
    if on { "ok  " } else { "MISS" }
}

fn status(
    call: &Call,
    home: &Path,
    me: &[String],
    known: bool,
    agents: [Value; 3],
) -> Option<ExitCode> {
    let mounts = antigravity::mounts(home)?;
    let profile = crate::profile::name(call)?;
    let socket = format!("mesa-{profile}");
    let (server, pane_died) = pane_died(&socket, me, &profile)?;
    let compared = server
        || agents
            .iter()
            .any(|a| a["installed"] == true || a["stale"] == true);
    if compared && !known {
        return None;
    }
    let [claude, codex, agy] = agents.clone();
    let update = needs_update(&agents, &mounts);
    let mut data = claude;
    data["codex"] = codex;
    data["antigravity"] = agy;
    data["antigravityMounts"] = mounts;
    data["tmux"] = json!({"socket": socket, "server": server, "paneDied": pane_died});
    data["needsUpdate"] = json!(update);
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let listed = |v: &Value| -> Vec<String> {
        v.as_object()
            .map(|m| {
                m.iter()
                    .map(|(e, on)| format!("{} {e}", mark(*on == true)))
                    .collect()
            })
            .unwrap_or_default()
    };
    let codex = &data["codex"];
    let codex_lines: Vec<String> = codex["events"]
        .as_object()?
        .iter()
        .map(|(event, on)| {
            let word = if *on != true {
                "MISS"
            } else if codex["trusted"][event] == true {
                "TRUSTED"
            } else {
                "UNTRUSTED"
            };
            format!("{word} {event}")
        })
        .collect();
    let m = &data["antigravityMounts"];
    let mounts_text = if let Some(conflict) = m["conflict"].as_str() {
        format!("{}\nCONFLICT {conflict}", s(&m["path"]))
    } else if m["left"] == true {
        format!(
            "{}\nOLD  mesa-vault and mesa-decisions entries: mesa hooks install removes them",
            s(&m["path"])
        )
    } else {
        "--   no mesa-vault or mesa-decisions entries (sessions use the mesa CLI)".to_owned()
    };
    let tmux = if server {
        format!("{} tmux pane-died on {socket}", mark(pane_died))
    } else {
        format!("--   tmux pane-died: no server on {socket} yet")
    };
    let mut text = if update {
        format!("{UPDATE_HINT}\n")
    } else {
        String::new()
    };
    let agy = &data["antigravity"];
    let lines = [
        s(&data["path"]),
        listed(&data["events"]).join("\n"),
        s(&codex["path"]),
        codex_lines.join("\n"),
        format!(
            "{} Mesa's command rules in {}",
            mark(codex["rules"] == true),
            s(&codex["rulesPath"])
        ),
        s(&codex["hint"]),
        s(&agy["path"]),
        format!("{} PreInvocation", mark(agy["installed"] == true)),
        mounts_text,
        tmux,
    ];
    text.push_str(&lines.join("\n"));
    Some(say_data(call.json, &data, &text))
}

/// `paneDiedHookState`: whether a server runs on `socket` with exactly this mesa's hook. No tmux
/// reads as no server; a timeout is the original's.
fn pane_died(socket: &str, me: &[String], profile: &str) -> Option<(bool, bool)> {
    if !crate::which::on_path("tmux") {
        return Some((false, false));
    }
    let args = [
        "-u",
        "-L",
        socket,
        "-f",
        "/dev/null",
        "show-hooks",
        "-g",
        "pane-died",
    ];
    let ran = crate::process::run("tmux", &args, 5)?;
    if !ran.ok {
        return Some((false, false));
    }
    let expected = format!("pane-died[0] {}", pane_died_hook(me, profile));
    let set: Vec<&str> = ran
        .stdout
        .split('\n')
        .filter(|l| l.starts_with("pane-died["))
        .collect();
    Some((true, set.len() == 1 && set[0] == expected))
}

/// mesa-command.ts `paneDiedHook`.
fn pane_died_hook(me: &[String], profile: &str) -> String {
    use crate::process::shell_word;
    let mut words: Vec<String> = me.iter().map(|w| shell_word(w)).collect();
    words.extend(["--profile".into(), shell_word(profile)]);
    words.extend(["hook", "tmux", "pane-died", "--"].map(String::from));
    let mesa = words.join(" ").replace('#', "##");
    let command = format!("{mesa} #{{q:session_name}} #{{q:window_name}} >/dev/null 2>&1 || :");
    let mut escaped = String::new();
    for c in command.chars() {
        if matches!(c, '\\' | '"' | '$') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    format!("run-shell -b \"{escaped}\"")
}

/// `change` and the CLI's output of it: every agent's entries added or removed, then the old
/// mounts removed; nothing is recorded (no receipt kind).
fn change(json: bool, home: &Path, me: &[String], install: bool) -> Option<ExitCode> {
    // Mounts in a shape only the original reads stop it before any write.
    antigravity::mounts(home)?;
    let codex = codex_hooks::home(home);
    let claude = &claude(home);
    let judged = |r: Judged<Value>| r?.ok();
    let (c, x, a) = if install {
        (
            judged(hook_file::install(claude, me))?,
            judged(codex_hooks::install(&codex, me))?,
            judged(antigravity::install(home, me))?,
        )
    } else {
        (
            judged(hook_file::uninstall(claude, me))?,
            judged(codex_hooks::uninstall(&codex, me))?,
            judged(antigravity::uninstall(home, me))?,
        )
    };
    let mounts = antigravity::remove_mounts(home)?;
    let changed = [&c, &x, &a, &mounts].iter().any(|r| r["changed"] == true);
    let warning = mounts["conflict"].as_str().map(str::to_owned);
    let mut data = c;
    data.as_object_mut()?.shift_remove("changed");
    let paths = (data["path"].clone(), x["path"].clone(), a["path"].clone());
    let hint = x["hint"].as_str().unwrap_or_default().to_owned();
    data["codex"] = x;
    data["antigravity"] = a;
    data["antigravityMounts"] = mounts;
    data["changed"] = json!(changed);
    data["receipt"] = Value::Null;
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut text = match (install, changed) {
        (true, true) => format!(
            "installed Mesa's hooks in {}, {}, and {}\n{hint}",
            s(&paths.0),
            s(&paths.1),
            s(&paths.2)
        ),
        (true, false) => format!("hooks already installed\n{hint}"),
        (false, true) => format!(
            "removed Mesa's hooks from {}, {}, and {}",
            s(&paths.0),
            s(&paths.1),
            s(&paths.2)
        ),
        (false, false) => "no Mesa hooks to remove".to_owned(),
    };
    if let Some(warning) = warning {
        text.push_str(&format!("\nwarning: {warning}"));
        data["warning"] = json!(warning);
    }
    Some(say_data(json, &data, &text))
}
