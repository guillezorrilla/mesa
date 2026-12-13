//! `mesa doctor` (doctor/doctor.ts `runDoctor`, doctor/service.ts, the CLI's commands/doctor.ts): every
//! check in core's order, its text and JSON, exit 3 when Mesa cannot run, and the findings
//! recorded in the inbox (inbox_doctor.rs). `--fix`, a probe that times out, and every check this port
//! does not read as core would (hook_file.rs, codex_hooks.rs, antigravity.rs, records.rs) go to the
//! original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::hook_file::{self, HOOKS_UPDATE_HINT};

const OBSIDIAN_INSTALL: &str = "brew install --cask obsidian";
const REQUIREMENT: &str =
    "tmux and at least one agent (claude or codex or antigravity) are required";
const NOT_INSTALLED: &str = "not installed: run `mesa hooks install`";

/// BINARIES: tmux, the agents (each one's versionArgs and install), then the PR CLIs.
const BINARIES: [(&str, &str, &str, &str); 6] = [
    ("tmux", "-V", "required", "brew install tmux"),
    (
        "claude",
        "--version",
        "agent",
        "brew install --cask claude-code",
    ),
    ("codex", "--version", "agent", "brew install --cask codex"),
    (
        "agy",
        "--version",
        "agent",
        "https://antigravity.google/docs/cli/install/",
    ),
    ("gh", "--version", "optional", "brew install gh"),
    (
        "twg",
        "--version",
        "optional",
        "brew install atlassian/twg/twg",
    ),
];

/// `doctor install` (doctor/install.ts `installRequirement`): an installable requirement's
/// Homebrew command, run with 15 minutes for a cask download.
pub fn install(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let name = call.one("name")?;
    let installable: Vec<(&str, &str)> = BINARIES
        .iter()
        .filter(|b| b.3.starts_with("brew "))
        .map(|b| (b.0, b.3))
        .chain([("obsidian", OBSIDIAN_INSTALL)])
        .collect();
    let Some((_, command)) = installable.iter().find(|(n, _)| *n == name) else {
        let names: Vec<&str> = installable.iter().map(|(n, _)| *n).collect();
        let message = format!("cannot install {name}; one of: {}", names.join(", "));
        return Some(crate::output::usage_error(json, &message));
    };
    let args: Vec<&str> = command.split(' ').skip(1).collect();
    Some(match crate::process::exec("brew", &args, 15 * 60, None)? {
        Ok(_) => crate::output::say_data(
            json,
            &json!({"name": name, "installed": true}),
            &format!("installed {name}"),
        ),
        Err(detail) if detail == "spawn brew ENOENT" => crate::output::fail(
            json,
            "not_found",
            &format!("Homebrew is not installed; see https://brew.sh, then run `{command}`"),
        ),
        Err(detail) => {
            crate::output::fail(json, "internal", &format!("`{command}` failed: {detail}"))
        }
    })
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    if call.values.given("fix") {
        return None;
    }
    let report = report(call)?;
    let mark = |s: &str| match s {
        "ok" => "ok",
        "warn" => "warn",
        _ => "FAIL",
    };
    let cells: Vec<[String; 4]> = report["checks"]
        .as_array()?
        .iter()
        .map(|c| {
            let text = |k: &str| c[k].as_str().unwrap_or_default().to_string();
            let last: Vec<String> = [text("path"), text("hint")]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect();
            [
                mark(c["status"].as_str().unwrap_or_default()).into(),
                text("name"),
                text("version"),
                last.join("  "),
            ]
        })
        .collect();
    let rows: Vec<Vec<&str>> = cells
        .iter()
        .map(|c| c.iter().map(String::as_str).collect())
        .collect();
    let mut lines = crate::columns::columns(&rows);
    let healthy = report["healthy"] == true;
    if !healthy {
        lines.push(format!("doctor: {REQUIREMENT}"));
    }
    let _ = crate::output::say_data(call.json, &report, &lines.join("\n"));
    Some(if healthy {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    })
}

/// `doctorService().doctor`: the report, recorded in the inbox when the profile has a config.
pub(crate) fn report(call: &Call) -> Option<Value> {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let profile = crate::profile::name(call)?;
    let root = crate::profile::path(call, "root")?;
    let config_file = crate::profile::path(call, "config")?;
    // A Command server answers this call in the app, whose mesa (its hooks' command) is not this one.
    if Path::new(&crate::profile::path(call, "commandSocket")?).exists() {
        return None;
    }
    let config = crate::config::load(Path::new(&config_file))?;
    let socket = format!("mesa-{profile}");
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let codex_home = env("CODEX_HOME").unwrap_or_else(|| format!("{home}/.codex"));

    let me = crate::original::self_words();
    let me = me.as_deref();
    let (binaries, obsidian, tmux_hook, leftovers) = std::thread::scope(|s| {
        let probes: Vec<_> = BINARIES
            .iter()
            .map(|b| s.spawn(move || probe(b.0, b.1, b.3)))
            .collect();
        let obsidian = s.spawn(obsidian_check);
        let tmux_hook = s.spawn(|| tmux_hook(&socket, &profile, me));
        let leftovers = s.spawn(|| leftovers(&home));
        let binaries: Option<Vec<Map<String, Value>>> =
            probes.into_iter().map(|p| p.join().ok()?).collect();
        (
            binaries,
            obsidian.join().ok().flatten(),
            tmux_hook.join().ok().flatten(),
            leftovers.join().ok().flatten(),
        )
    });
    let (binaries, obsidian, tmux_hook, leftovers) = (binaries?, obsidian?, tmux_hook?, leftovers?);

    let agent_ok = BINARIES
        .iter()
        .zip(&binaries)
        .any(|(b, c)| b.2 == "agent" && c["ok"] == true);
    let healthy = agent_ok
        && BINARIES
            .iter()
            .zip(&binaries)
            .all(|(b, c)| b.2 != "required" || c["ok"] == true);
    let mut checks = Vec::new();
    for (b, mut check) in BINARIES.iter().zip(binaries) {
        let ok = check["ok"] == true;
        let blocking = b.2 == "required" || (b.2 == "agent" && !agent_ok);
        check.insert("status".into(), json!(status_of(ok, blocking)));
        if !ok && b.3.starts_with("brew ") {
            check.insert("install".into(), json!(b.3));
        }
        checks.push(Value::Object(check));
    }
    let mut rest = vec![obsidian, profile_dir(&root)?];
    if let Some(config) = &config {
        rest.push(json!({"name": "config keys", "ok": true, "path": config_file, "hint": ""}));
        rest.extend(decisions(config)?);
        rest.push(vault(config["vault"].as_str()?)?);
    }
    // sessionRecordsCheck: each record that does not read, named in core's words.
    let sessions = crate::profile::path(call, "sessions")?;
    let reasons = crate::records::reasons(Path::new(&sessions))?;
    rest.push(if reasons.is_empty() {
        json!({"name": "session records", "ok": true, "hint": ""})
    } else {
        let hint = format!(
            "Mesa cannot read {}, so they are left out of your sessions: {}",
            reasons.len(),
            reasons.join("; ")
        );
        json!({"name": "session records", "ok": false, "hint": hint})
    });
    // Mesa's entries are compared with this mesa's words: with none known, only a file that holds
    // none of them answers.
    let words = me.unwrap_or_default();
    let known =
        |status: &Value| me.is_some() || (status["installed"] == false && status["stale"] == false);
    let home_dir = Path::new(&home);
    let claude_hooks = crate::hooks::claude(home_dir);
    let claude = match hook_file::load(&claude_hooks.path)? {
        Ok(loaded) => hook_file::status_of(&claude_hooks, &loaded.settings, words),
        Err(_) => return None,
    };
    if !known(&claude) {
        return None;
    }
    rest.push(json!({
        "name": "claude hooks",
        "ok": claude["installed"],
        "path": claude["path"],
        "hint": hook_hint(claude["installed"] == true, claude["stale"] == true),
    }));
    rest.push(tmux_hook);
    // codexHooksChecks: each event installed and trusted (config.toml, codex_trust.rs).
    let codex = crate::codex_hooks::status(&crate::codex_hooks::home(home_dir), words)?.ok()?;
    if !known(&codex) {
        return None;
    }
    for (event, installed) in codex["events"].as_object()? {
        let (installed, trusted) = (*installed == true, codex["trusted"][event] == true);
        let hint = match (installed, trusted) {
            (false, _) => json!(hook_hint(false, codex["stale"] == true)),
            (true, true) => json!(""),
            (true, false) => codex["hint"].clone(),
        };
        rest.push(json!({
            "name": format!("codex hooks {event}"),
            "ok": installed && trusted,
            "path": codex["path"],
            "hint": hint,
        }));
    }
    let antigravity = crate::antigravity::status(home_dir, words)?.ok()?;
    if !known(&antigravity) {
        return None;
    }
    rest.push(json!({
        "name": "antigravity hooks",
        "ok": antigravity["installed"],
        "path": antigravity["path"],
        "hint": hook_hint(antigravity["installed"] == true, antigravity["stale"] == true),
    }));
    let mounts = crate::antigravity::mounts(home_dir)?;
    let left = mounts["left"] == true;
    let hint = match mounts.get("conflict") {
        Some(conflict) => conflict.clone(),
        None if left => json!(
            "Mesa's old mesa-vault and mesa-decisions entries are there: run `mesa hooks install` to remove them"
        ),
        None => json!(""),
    };
    rest.push(json!({
        "name": "antigravity mcp",
        "ok": !left && mounts.get("conflict").is_none(),
        "path": mounts["path"],
        "hint": hint,
    }));
    let daemon = format!("{codex_home}/app-server-control/app-server-control.sock");
    if Path::new(&daemon).exists() {
        rest.push(json!({
            "name": "codex daemon",
            "ok": false,
            "path": daemon,
            "hint": "a Codex app-server daemon runs: Mesa keeps its codex windows off it with a -c override, but a codex started without one attaches to it",
        }));
    }
    rest.push(leftovers);
    for mut check in rest {
        let ok = check["ok"] == true;
        check["status"] = json!(status_of(ok, false));
        checks.push(check);
    }
    let summary = if healthy { "ready" } else { REQUIREMENT };
    let report = json!({"healthy": healthy, "summary": summary, "checks": checks});
    // A profile that was never initialised has no inbox: doctor must not create its folder.
    if config.is_some() {
        let file = crate::profile::path(call, "notifications")?;
        crate::inbox_doctor::record(Path::new(&file), report["checks"].as_array()?)?;
    }
    Some(report)
}

fn status_of(ok: bool, blocking: bool) -> &'static str {
    match (ok, blocking) {
        (true, _) => "ok",
        (false, true) => "fail",
        (false, false) => "warn",
    }
}

fn hook_hint(installed: bool, stale: bool) -> &'static str {
    match (installed, stale) {
        (true, _) => "",
        (false, true) => HOOKS_UPDATE_HINT,
        (false, false) => NOT_INSTALLED,
    }
}

/// `firstVersion` in doctor/probe.ts: `/\d+\.\d+[\w.-]*/`'s first match.
pub fn first_version(text: &str) -> Option<&str> {
    let b = text.as_bytes();
    let digits = |from: usize| from + b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    (0..b.len()).find_map(|i| {
        let dot = digits(i);
        if dot == i || b.get(dot) != Some(&b'.') || !b.get(dot + 1)?.is_ascii_digit() {
            return None;
        }
        let word = |c: &&u8| c.is_ascii_alphanumeric() || **c == b'_' || **c == b'.' || **c == b'-';
        let end = dot + 1 + b[dot + 1..].iter().take_while(word).count();
        Some(&text[i..end])
    })
}

/// `probe`: the binary's version, or why it is missing and how to install it; a run that times out
/// or prints no reason goes to the original.
fn probe(name: &str, arg: &str, install: &str) -> Option<Map<String, Value>> {
    let why = if crate::which::on_path(name) {
        let ran = crate::process::run(name, &[arg], 2)?;
        if ran.ok {
            let mut check = Map::new();
            check.insert("name".into(), json!(name));
            check.insert("ok".into(), json!(true));
            if let Some(version) = first_version(&ran.stdout) {
                check.insert("version".into(), json!(version));
            }
            check.insert("hint".into(), json!(""));
            return Some(check);
        }
        format!("`{name} {arg}` failed: {}", ran.detail()?)
    } else {
        "not found on PATH".to_string()
    };
    let how = if install.starts_with("https://") {
        format!("see {install} to install")
    } else {
        format!("install with `{install}`")
    };
    let check = json!({"name": name, "ok": false, "hint": format!("{why}; {how}")});
    check.as_object().cloned()
}

/// `obsidianCheck` over macObsidianPaths: the CLI, registered or in the app, and the app's version.
fn obsidian_check() -> Option<Value> {
    let registered = "/usr/local/bin/obsidian";
    let bundle = "/Applications/Obsidian.app/Contents/MacOS/obsidian-cli";
    let Some(path) = [registered, bundle]
        .into_iter()
        .find(|p| Path::new(p).exists())
    else {
        return Some(json!({
            "name": "obsidian",
            "ok": false,
            "registered": false,
            "hint": format!("Obsidian 1.12.7+ not found at {bundle}; install with `{OBSIDIAN_INSTALL}`"),
            "install": OBSIDIAN_INSTALL,
        }));
    };
    let plist = "/Applications/Obsidian.app/Contents/Info.plist";
    let print = ["-c", "Print :CFBundleShortVersionString", plist];
    let ran = crate::process::run("/usr/libexec/PlistBuddy", &print, 2)?;
    let mut check = Map::new();
    check.insert("name".into(), json!("obsidian"));
    check.insert("ok".into(), json!(true));
    if let Some(version) = ran.ok.then(|| first_version(&ran.stdout)).flatten() {
        check.insert("version".into(), json!(version));
    }
    check.insert("path".into(), json!(path));
    check.insert("registered".into(), json!(path == registered));
    let hint = if path == registered {
        ""
    } else {
        "CLI not registered: Obsidian Settings, General, enable \"Command line interface\""
    };
    check.insert("hint".into(), json!(hint));
    Some(Value::Object(check))
}

fn profile_dir(root: &str) -> Option<Value> {
    let ok = Path::new(root).try_exists().ok()?;
    let hint = if ok { "" } else { "does not exist yet" };
    Some(json!({"name": "profile dir", "ok": ok, "path": root, "hint": hint}))
}

/// `decisionsCheck` of `faro.inUse()`: the model the config chose, and its threshold.
fn decisions(config: &Value) -> Option<Vec<Value>> {
    let model = config["decisions"]["model"].as_str()?;
    if model == "none" {
        return Some(vec![
            json!({"name": "decisions", "ok": true, "version": "rules", "hint": "rules only"}),
        ]);
    }
    let label = match model {
        "jev" => "jev-1.13.0",
        "clef" => "clef",
        _ => return None,
    };
    let threshold = js_number(config["decisions"]["threshold"].as_f64()?)?;
    let hint = format!("rules first; {label} below confidence {threshold}");
    Some(vec![
        json!({"name": "decisions", "ok": true, "version": model, "hint": hint}),
    ])
}

/// A number as JavaScript's `String(n)` writes it, for the plain range Rust writes the same.
fn js_number(n: f64) -> Option<String> {
    if n == 0.0 {
        return Some("0".into());
    }
    let plain = n.is_finite() && (1e-6..1e21).contains(&n.abs());
    plain.then(|| format!("{n}"))
}

/// `vaultCheck` of `vaultStatus`: the layout's files and folders, each missing one named.
fn vault(path: &str) -> Option<Value> {
    const LAYOUT: [(&str, bool); 8] = [
        ("log.md", false),
        ("AGENTS.md", false),
        ("index.md", false),
        ("raw", true),
        ("wiki", true),
        ("projects", true),
        ("receipts", true),
        ("daily", true),
    ];
    let mut missing = Vec::new();
    for (name, folder) in LAYOUT {
        let present = match std::fs::metadata(Path::new(path).join(name)) {
            Ok(meta) => meta.is_dir() == folder && (folder || meta.is_file()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            // statSync throws on anything but a missing entry, which core words as the hint.
            Err(_) => return None,
        };
        if !present {
            missing.push(name);
        }
    }
    let hint = if missing.is_empty() {
        String::new()
    } else {
        format!("missing {}: run `mesa vault init`", missing.join(", "))
    };
    Some(json!({"name": "vault", "ok": missing.is_empty(), "path": path, "hint": hint}))
}

/// `tmuxHookCheck` of `paneDiedHookState`: no server is fine; a running one's pane-died hook must be the
/// one this mesa (`me`) sets.
fn tmux_hook(socket: &str, profile: &str, me: Option<&[String]>) -> Option<Value> {
    let name = "tmux hooks";
    if crate::which::on_path("tmux") {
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
        if ran.ok {
            let set: Vec<&str> = ran
                .stdout
                .split('\n')
                .filter(|l| l.starts_with("pane-died["))
                .collect();
            let expected = format!("pane-died[0] {}", pane_died_hook(me?, profile));
            if set.len() == 1 && set[0] == expected {
                return Some(json!({"name": name, "ok": true, "hint": ""}));
            }
            let hint = format!(
                "not set on {socket}: `mesa sessions` sets it on its next look at your sessions, `mesa open` with the next session"
            );
            return Some(json!({"name": name, "ok": false, "hint": hint}));
        }
    }
    Some(json!({"name": name, "ok": true, "hint": format!("no server on {socket} yet")}))
}

/// `paneDiedHook` in sessions/tmux/mesa-command.ts: `run-shell -b` of this mesa's `hook tmux pane-died`.
fn pane_died_hook(me: &[String], profile: &str) -> String {
    let words: Vec<String> = me.iter().map(|w| crate::process::shell_word(w)).collect();
    let mesa = format!(
        "{} --profile {} hook tmux pane-died --",
        words.join(" "),
        crate::process::shell_word(profile)
    )
    .replace('#', "##");
    let command = format!("{mesa} #{{q:session_name}} #{{q:window_name}} >/dev/null 2>&1 || :");
    let escaped: String = command
        .chars()
        .flat_map(|c| {
            let slash = matches!(c, '\\' | '"' | '$').then_some('\\');
            slash.into_iter().chain([c])
        })
        .collect();
    format!("run-shell -b \"{escaped}\"")
}

/// `leftoverServersCheck` of `leftoverServers`: tmux sockets named for profiles whose folder is gone.
fn leftovers(home: &str) -> Option<Value> {
    use std::os::unix::fs::FileTypeExt;
    let uid = crate::process::run("id", &["-u"], 2)?;
    let tmpdir = std::env::var("TMUX_TMPDIR")
        .ok()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/tmp".into());
    let folder = Path::new(&tmpdir).join(format!("tmux-{}", uid.stdout.trim()));
    if uid.ok && folder.exists() {
        for entry in std::fs::read_dir(&folder).ok()? {
            let name = entry.ok()?.file_name().into_string().ok()?;
            let gone = name
                .strip_prefix("mesa-")
                .filter(|p| !p.is_empty())
                .is_some_and(|p| !Path::new(home).join(".mesa").join(p).exists());
            let socket = std::fs::symlink_metadata(folder.join(&name))
                .is_ok_and(|m| m.file_type().is_socket());
            // What each still runs, and since when, is the original's to read and say.
            if gone && socket {
                return None;
            }
        }
    }
    Some(json!({"name": "tmux servers", "ok": true, "hint": ""}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_read_as_core_reads_them() {
        assert_eq!(first_version("tmux 3.8"), Some("3.8"));
        assert_eq!(first_version("2.1.284 (Claude Code)"), Some("2.1.284"));
        assert_eq!(
            first_version("gh version 2.83.1 (2025-11-13)"),
            Some("2.83.1")
        );
        assert_eq!(first_version("tmux next-3.6a"), Some("3.6a"));
        assert_eq!(first_version("v12 and 1.x"), None);
        assert_eq!(js_number(0.7).as_deref(), Some("0.7"));
        assert_eq!(js_number(1.0).as_deref(), Some("1"));
    }
}
