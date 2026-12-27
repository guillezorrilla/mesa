//! `mesa doctor` (doctor/doctor.ts `runDoctor`, doctor/service.ts, the CLI's commands/doctor.ts): every
//! check in core's order, its text and JSON, exit 3 when Mesa cannot run, and the findings
//! recorded in the inbox (notifications/doctor.rs), `--fix` first stopping leftover servers (sessions/window/leftovers.rs). A program
//! that does not answer in time, and a check that cannot be read, is a line of its own: the rest still answers.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::hooks::file::{self as hook_file, HOOKS_UPDATE_HINT};
use crate::shared::programs::install::how;
use crate::shared::system::{self, System};

const REQUIREMENT: &str =
    "tmux and at least one agent (claude or codex or antigravity) are required";
const REQUIREMENT_LINUX: &str =
    "tmux, git and at least one agent (claude or codex or antigravity) are required";
const NOT_INSTALLED: &str = "not installed: run `mesa hooks install`";

/// What doctor looks for: tmux, the agents (each one's versionArgs), then the PR CLIs. Linux has git to install too.
fn binaries() -> Vec<(&'static str, &'static str, &'static str)> {
    let mut all = vec![
        ("tmux", "-V", "required"),
        ("claude", "--version", "agent"),
        ("codex", "--version", "agent"),
        ("agy", "--version", "agent"),
        ("gh", "--version", "optional"),
        ("twg", "--version", "optional"),
    ];
    if system::linux() {
        all.insert(1, ("git", "--version", "required"));
    }
    all
}

/// `doctor install` (doctor/install.ts `installRequirement`): an installable requirement's
/// Homebrew command, run with 15 minutes for a cask download.
pub fn install(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let name = call.arg("name");
    if let Err(refused) = system::needs_mac("doctor install, which uses Homebrew,") {
        let hint = "; mesa doctor says how to install each program here";
        let message = refused.message + hint;
        return Some(crate::cli::output::fail(json, refused.code, &message));
    }
    let installable: Vec<(&str, &str)> = binaries()
        .iter()
        .map(|b| b.0)
        .chain(["obsidian"])
        .map(|name| (name, how(name)))
        .filter(|(_, how)| how.starts_with("brew "))
        .collect();
    let Some((_, command)) = installable.iter().find(|(n, _)| *n == name) else {
        let names: Vec<&str> = installable.iter().map(|(n, _)| *n).collect();
        let message = format!("cannot install {name}; one of: {}", names.join(", "));
        return Some(crate::cli::output::usage_error(json, &message));
    };
    let args: Vec<&str> = command.split(' ').skip(1).collect();
    let Some(ran) = crate::shared::process::exec("brew", &args, 15 * 60, None) else {
        return Some(crate::cli::output::fail(
            json,
            "internal",
            &format!("`{command}` failed"),
        ));
    };
    Some(match ran {
        Ok(_) => crate::cli::output::say_data(
            json,
            &json!({"name": name, "installed": true}),
            &format!("installed {name}"),
        ),
        Err(detail) if detail == "spawn brew ENOENT" => crate::cli::output::fail(
            json,
            "not_found",
            &format!("Homebrew is not installed; see https://brew.sh, then run `{command}`"),
        ),
        Err(detail) => {
            crate::cli::output::fail(json, "internal", &format!("`{command}` failed: {detail}"))
        }
    })
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let fixed = call
        .values
        .given("fix")
        .then(|| crate::sessions::window::leftovers::stop(&crate::profile::context::home()));
    if fixed.as_ref().is_some_and(Option::is_none) {
        let message = "the tmux servers of deleted profiles could not be listed";
        return Some(crate::cli::output::fail(json, "internal", message));
    }
    let stopped = fixed.flatten();
    let Some(mut report) = report(call) else {
        let message = "a doctor check could not be read";
        return Some(crate::cli::output::fail(json, "internal", message));
    };
    let mark = |s: &str| match s {
        "ok" => "ok",
        "warn" => "warn",
        _ => "FAIL",
    };
    let cells: Vec<[String; 4]> = report["checks"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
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
    let mut lines = crate::cli::columns::columns(&rows);
    let healthy = report["healthy"] == true;
    if !healthy {
        let why = report["summary"].as_str().unwrap_or_default();
        lines.push(format!("doctor: {why}"));
    }
    if let Some(stopped) = stopped {
        let line = format!(
            "stopped {} tmux server(s) of deleted profiles",
            stopped.len()
        );
        lines.insert(0, line);
        report["stopped"] = json!(stopped);
    }
    let _ = crate::cli::output::say_data(call.json, &report, &lines.join("\n"));
    Some(if healthy {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    })
}

/// `doctorService().doctor`: the report, recorded in the inbox when the profile has a config.
pub(crate) fn report(call: &Call) -> Option<Value> {
    let home = crate::profile::context::home();
    let profile = crate::profile::context::current(call);
    let root = crate::profile::context::path_of(call, "root");
    let config_file = crate::profile::context::path_of(call, "config");
    let config = crate::profile::config::load(Path::new(&config_file))?;
    let socket = format!("mesa-{profile}");
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let codex_home = env("CODEX_HOME").unwrap_or_else(|| format!("{home}/.codex"));

    let me = crate::shared::self_path::me();
    let me = me.as_deref();
    let needed = binaries();
    let (binaries, obsidian, tmux_hook, leftovers) = std::thread::scope(|s| {
        let probes: Vec<_> = needed
            .iter()
            .map(|b| s.spawn(move || probe(b.0, b.1, how(b.0))))
            .collect();
        let obsidian = s.spawn(obsidian_check);
        let tmux_hook = s.spawn(|| tmux_hook(&socket, &profile, me));
        let leftovers = s.spawn(|| {
            crate::sessions::window::leftovers::check(&crate::sessions::window::leftovers::servers(
                &home,
            )?)
        });
        let binaries: Option<Vec<Map<String, Value>>> =
            probes.into_iter().map(|p| p.join().ok()).collect();
        (
            binaries,
            obsidian.join().ok().flatten(),
            tmux_hook.join().ok().flatten(),
            leftovers.join().ok().flatten(),
        )
    });
    let binaries = binaries?;

    let agent_ok = needed
        .iter()
        .zip(&binaries)
        .any(|(b, c)| b.2 == "agent" && c["ok"] == true);
    let healthy = agent_ok
        && needed
            .iter()
            .zip(&binaries)
            .all(|(b, c)| b.2 != "required" || c["ok"] == true);
    let mut checks = Vec::new();
    for (b, mut check) in needed.iter().zip(binaries) {
        let ok = check["ok"] == true;
        let blocking = b.2 == "required" || (b.2 == "agent" && !agent_ok);
        check.insert("status".into(), json!(status_of(ok, blocking)));
        // One that is there and slow is not installed again.
        let absent = check["hint"]
            .as_str()
            .is_some_and(|hint| hint.contains(how(b.0)));
        if !ok && absent && how(b.0).starts_with("brew ") {
            check.insert("install".into(), json!(how(b.0)));
        }
        checks.push(Value::Object(check));
    }
    let mut rest = match system::here() {
        System::Mac => vec![obsidian.unwrap_or_else(|| unread("obsidian"))],
        System::Linux => super::linux::checks(&crate::profile::context::current(call)),
    };
    rest.push(profile_dir(&root).unwrap_or_else(|| unread("profile dir")));
    if let Some(config) = &config {
        rest.push(json!({"name": "config keys", "ok": true, "path": config_file, "hint": ""}));
        rest.extend(decisions(config).unwrap_or_else(|| vec![unread("decisions")]));
        let vault = config["vault"].as_str().and_then(vault);
        rest.push(vault.unwrap_or_else(|| unread("vault")));
    }
    // sessionRecordsCheck: each record that does not read, named in core's words.
    let sessions = crate::profile::context::path_of(call, "sessions");
    let reasons = crate::sessions::record::store::reasons(Path::new(&sessions));
    rest.push(match reasons {
        None => unread("session records"),
        Some(reasons) if reasons.is_empty() => {
            json!({"name": "session records", "ok": true, "hint": ""})
        }
        Some(reasons) => {
            let hint = format!(
                "Mesa cannot read {}, so they are left out of your sessions: {}",
                reasons.len(),
                reasons.join("; ")
            );
            json!({"name": "session records", "ok": false, "hint": hint})
        }
    });
    let home_dir = Path::new(&home);
    rest.extend(crate::library::versions::take::doctor(&root));
    // An agent that is not on this computer needs no hooks.
    let there = crate::shared::programs::which::on_path;
    let (claude, codex, antigravity) = (there("claude"), there("codex"), there("agy"));
    let hooks_of = |agent: &str, there: bool, mut rows: Vec<Value>| {
        for row in rows.iter_mut().filter(|_| !there) {
            row["ok"] = json!(true);
            row["hint"] = json!(format!("{agent} is not installed"));
        }
        rows
    };
    let rows = claude_hooks(home_dir, me).unwrap_or_else(|| unread("claude hooks"));
    rest.extend(hooks_of("claude", claude, vec![rows]));
    rest.push(tmux_hook.unwrap_or_else(|| unread("tmux hooks")));
    let rows = codex_hooks(home_dir, me).unwrap_or_else(|| vec![unread("codex hooks")]);
    rest.extend(hooks_of("codex", codex, rows));
    let rows = antigravity_hooks(home_dir, me).unwrap_or_else(|| unread("antigravity hooks"));
    rest.extend(hooks_of("antigravity", antigravity, vec![rows]));
    rest.push(antigravity_mcp(home_dir).unwrap_or_else(|| unread("antigravity mcp")));
    let daemon = format!("{codex_home}/app-server-control/app-server-control.sock");
    if Path::new(&daemon).exists() {
        rest.push(json!({
            "name": "codex daemon",
            "ok": false,
            "path": daemon,
            "hint": "a Codex app-server daemon runs: Mesa keeps its codex windows off it with a -c override, but a codex started without one attaches to it",
        }));
    }
    rest.push(leftovers.unwrap_or_else(|| unread("tmux servers")));
    for mut check in rest {
        let ok = check["ok"] == true;
        check["status"] = json!(status_of(ok, false));
        checks.push(check);
    }
    let (mut managed, broken) = super::managed::check(call);
    managed["status"] = json!(status_of(managed["ok"] == true, broken));
    let summary = match (healthy, broken) {
        (false, _) if system::linux() => REQUIREMENT_LINUX.to_owned(),
        (false, _) => REQUIREMENT.to_owned(),
        (true, true) => managed["hint"].as_str().unwrap_or_default().to_owned(),
        (true, false) => "ready".to_owned(),
    };
    let healthy = healthy && !broken;
    checks.push(managed);
    let egress = super::egress::rows(config.as_ref().unwrap_or(&Value::Null));
    let report =
        json!({"healthy": healthy, "summary": summary, "checks": checks, "egress": egress});
    // A profile that was never initialised has no inbox: doctor must not create its folder.
    if config.is_some() {
        let file = crate::profile::context::path_of(call, "notifications");
        // An inbox that does not take them keeps its old findings; the checks still answer.
        let _ =
            crate::notifications::doctor::record(Path::new(&file), report["checks"].as_array()?);
    }
    Some(report)
}

/// The check `name` when Mesa cannot read what it looks at: said on its own line, so the rest
/// still answers.
fn unread(name: &str) -> Value {
    json!({"name": name, "ok": false, "hint": "Mesa could not read this check"})
}

/// Whether `status` says what is there: Mesa's entries are compared with this mesa's words, so
/// with none known, only a file that holds none of them answers.
fn known(me: Option<&[String]>, status: &Value) -> bool {
    me.is_some() || (status["installed"] == false && status["stale"] == false)
}

fn claude_hooks(home: &Path, me: Option<&[String]>) -> Option<Value> {
    let hooks = crate::hooks::install::claude(home);
    let loaded = hook_file::load(&hooks.path)?.ok()?;
    let status = hook_file::status_of(&hooks, &loaded.settings, me.unwrap_or_default());
    known(me, &status).then(|| hooks_row("claude hooks", &status))
}

fn antigravity_hooks(home: &Path, me: Option<&[String]>) -> Option<Value> {
    let status = crate::agents::antigravity::hooks::status(home, me.unwrap_or_default())?.ok()?;
    known(me, &status).then(|| hooks_row("antigravity hooks", &status))
}

fn hooks_row(name: &str, status: &Value) -> Value {
    json!({
        "name": name,
        "ok": status["installed"],
        "path": status["path"],
        "hint": hook_hint(status["installed"] == true, status["stale"] == true),
    })
}

/// codexHooksChecks: each event installed and trusted (config.toml, hooks/codex_trust.rs).
fn codex_hooks(home: &Path, me: Option<&[String]>) -> Option<Vec<Value>> {
    let codex = crate::hooks::codex::home(home);
    let codex = crate::hooks::codex::status(&codex, me.unwrap_or_default())?.ok()?;
    if !known(me, &codex) {
        return None;
    }
    let events = codex["events"].as_object()?.iter();
    let row = |(event, installed): (&String, &Value)| {
        let (installed, trusted) = (*installed == true, codex["trusted"][event] == true);
        let hint = match (installed, trusted) {
            (false, _) => json!(hook_hint(false, codex["stale"] == true)),
            (true, true) => json!(""),
            (true, false) => codex["hint"].clone(),
        };
        json!({
            "name": format!("codex hooks {event}"),
            "ok": installed && trusted,
            "path": codex["path"],
            "hint": hint,
        })
    };
    Some(events.map(row).collect())
}

fn antigravity_mcp(home: &Path) -> Option<Value> {
    let mounts = crate::agents::antigravity::mounts::mounts(home)?;
    let left = mounts["left"] == true;
    let hint = match mounts.get("conflict") {
        Some(conflict) => conflict.clone(),
        None if left => json!(
            "Mesa's old mesa-vault and mesa-decisions entries are there: run `mesa hooks install` to remove them"
        ),
        None => json!(""),
    };
    Some(json!({
        "name": "antigravity mcp",
        "ok": !left && mounts.get("conflict").is_none(),
        "path": mounts["path"],
        "hint": hint,
    }))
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

/// How long a program has to say its version: a small machine takes seconds to start one.
pub(crate) const ANSWERS_IN: u64 = 10;

/// `probe`: the binary's version, or why there is none and, unless it is only slow, how to install it.
fn probe(name: &str, arg: &str, install: &str) -> Map<String, Value> {
    let row = |hint: String| {
        let mut check = Map::new();
        check.insert("name".into(), json!(name));
        check.insert("ok".into(), json!(false));
        check.insert("hint".into(), json!(hint));
        check
    };
    let why = if crate::shared::programs::which::on_path(name) {
        let Some(ran) = crate::shared::process::run(name, &[arg], ANSWERS_IN) else {
            return row(format!(
                "`{name} {arg}` did not answer within {ANSWERS_IN} s"
            ));
        };
        if ran.ok {
            let mut check = Map::new();
            check.insert("name".into(), json!(name));
            check.insert("ok".into(), json!(true));
            if let Some(version) = first_version(&ran.stdout) {
                check.insert("version".into(), json!(version));
            }
            check.insert("hint".into(), json!(""));
            return check;
        }
        format!(
            "`{name} {arg}` failed: {}",
            ran.detail().unwrap_or_default()
        )
    } else {
        "not found on PATH".to_string()
    };
    let how = if install.starts_with("https://") {
        format!("see {install} to install")
    } else {
        format!("install with `{install}`")
    };
    row(format!("{why}; {how}"))
}

/// `obsidianCheck` over macObsidianPaths: the CLI, registered or in the app, and the app's version.
fn obsidian_check() -> Option<Value> {
    let registered = "/usr/local/bin/obsidian";
    let bundle = "/Applications/Obsidian.app/Contents/MacOS/obsidian-cli";
    let Some(path) = [registered, bundle]
        .into_iter()
        .find(|p| Path::new(&crate::shared::process::program(p)).exists())
    else {
        return Some(json!({
            "name": "obsidian",
            "ok": false,
            "registered": false,
            "hint": format!("Obsidian 1.12.7+ not found at {bundle}; install with `{}`", how("obsidian")),
            "install": how("obsidian"),
        }));
    };
    let plist = "/Applications/Obsidian.app/Contents/Info.plist";
    let print = ["-c", "Print :CFBundleShortVersionString", plist];
    let ran = crate::shared::process::run("/usr/libexec/PlistBuddy", &print, 2)?;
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
        "jev" | "clef" => crate::decisions::systemone::model_id(model),
        _ => return None,
    };
    let threshold =
        crate::shared::formats::js_json::number_text(config["decisions"]["threshold"].as_f64()?);
    let hint = format!("rules first; {label} below confidence {threshold}");
    Some(vec![
        json!({"name": "decisions", "ok": true, "version": model, "hint": hint}),
    ])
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
    if crate::shared::programs::which::on_path("tmux") {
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
        let ran = crate::shared::process::run("tmux", &args, 5)?;
        if ran.ok {
            let set: Vec<&str> = ran
                .stdout
                .split('\n')
                .filter(|l| l.starts_with("pane-died["))
                .collect();
            let expected = format!(
                "pane-died[0] {}",
                crate::sessions::window::tmux::pane_died_hook(me?, profile)
            );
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
        assert_eq!(crate::shared::formats::js_json::number_text(0.7), "0.7");
        assert_eq!(crate::shared::formats::js_json::number_text(1e21), "1e+21");
    }
}
