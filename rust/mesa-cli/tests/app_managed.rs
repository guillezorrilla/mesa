//! The Managed config from the outside: what the company locks, and what a file Mesa cannot trust
//! stops (ADR-0043). Each case's Mac has its own managed file (tests/common).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::bots::{CLAUDE, refused, with_claude};
use serde_json::{Value, json};

const CONFIG: &str = ".mesa/default/config.yaml";
const LOCK: &str = "agents.claude.skipPermissions";

fn locked() -> Value {
    json!({"agents": {"claude": {"skipPermissions": false}}})
}

/// A home whose managed file is not one Mesa understands.
fn broken() -> Live {
    let live = Live::new();
    live.managed(json!({"instals": false}));
    live
}

/// Doctor's `managed` check.
fn check(live: &Live, args: &[&str]) -> Value {
    let said = live.said(&[args, &["doctor", "--json"]].concat(), "", &[]);
    let checks = said["data"]["checks"].as_array().unwrap();
    let row = checks.iter().find(|c| c["name"] == "managed");
    row.unwrap().clone()
}

#[test]
fn what_follows_from_a_managed_value_is_never_saved_as_the_persons_own() {
    let live = Live::new();
    let own = "{bypass: true, sandbox: danger-full-access}";
    live.json(&["config", "set", "agents.codex", own, "--json"], &[]);
    let set = |key: &str, value: Value| {
        let said = live.said(
            &["config", "set", key, &value.to_string(), "--json"],
            "",
            &[],
        );
        said["ok"] == true
    };
    // The bypass is off with a managed policy, and the app saves the section as it is shown.
    live.managed(json!({"agents": {"codex": {"approvalPolicy": "on-request"}}}));
    let shown = json!({"approvalPolicy": "on-request", "bypass": false, "sandbox": "read-only"});
    assert!(set("agents.codex", shown));
    let kept = live.read(CONFIG);
    assert!(
        kept.contains("bypass: true") && kept.contains("sandbox: read-only"),
        "{kept}"
    );
    assert!(!kept.contains("approvalPolicy"), "{kept}");
    assert!(!set("agents.codex.bypass", json!(true)));
    // No sandbox is the bypass by another name, so it is refused and not taken back in silence.
    live.managed(json!({"agents": {"codex": {"bypass": false}}}));
    assert!(!set("agents.codex.sandbox", json!("danger-full-access")));
    assert!(!set(
        "agents.codex",
        json!({"bypass": false, "sandbox": "danger-full-access"})
    ));
    assert!(set(
        "agents.codex",
        json!({"bypass": false, "sandbox": "workspace-write"})
    ));
    // What is typed below a managed key is no key of the audit log.
    assert!(!set("agents.codex.bypass.tide-secret", json!(1)));
    let dir = live.root.join("collected");
    std::fs::create_dir_all(&dir).unwrap();
    live.json(
        &["audit", "export", "--to", dir.to_str().unwrap(), "--json"],
        &[],
    );
    let sent = common::audit::text_in(&dir);
    assert!(
        sent.contains("action.refused") || sent.contains("agent.refused"),
        "{sent}"
    );
    assert!(!sent.contains("tide-secret"), "{sent}");
}

#[test]
fn a_locked_setting_shows_and_does_not_change() {
    let live = Live::new();
    live.managed(locked());
    let config = &live.json(&["config", "--json"], &[])["data"];
    assert_eq!(config["agents"]["claude"]["skipPermissions"], false);
    assert_eq!(config["managed"], json!([LOCK]));
    let before = live.read(CONFIG);
    for (key, value) in [
        (LOCK, "true"),
        ("agents.claude", "{skipPermissions: true}"),
        ("agents", "{}"),
    ] {
        let (status, out, err) = live.run(&["config", "set", key, value], "", &[]);
        assert_eq!(status, Some(2), "{out}{err}");
        let why = format!("{key} is managed by your company and cannot be changed here");
        assert!(err.contains(&why), "{err}");
    }
    assert_eq!(live.read(CONFIG), before);
    // Its section set as it is shown changes what is beside it, and keeps the person's own there.
    live.json(
        &[
            "config",
            "set",
            "agents.codex.sandbox",
            "read-only",
            "--json",
        ],
        &[],
    );
    let whole = json!({"claude": {"skipPermissions": false}, "codex": {"approvalPolicy": "never"}});
    live.json(
        &["config", "set", "agents", &whole.to_string(), "--json"],
        &[],
    );
    let own = live.read(CONFIG);
    assert!(
        own.contains("approvalPolicy: never") && !own.contains("read-only"),
        "{own}"
    );
    assert!(!own.contains("skipPermissions"), "{own}");
    // One beside it stays the person's, and their file gets no managed value.
    live.json(
        &["config", "set", "appearance.theme", "dark", "--json"],
        &[],
    );
    assert!(!live.read(CONFIG).contains("skipPermissions"));
}

#[test]
fn it_holds_in_every_profile_and_with_another_home() {
    let live = Live::new();
    live.managed(locked());
    let vault = live.home.join("vault").display().to_string();
    live.json(
        &["--profile", "work", "init", "--vault", &vault, "--json"],
        &[],
    );
    let work = live.json(&["--profile", "work", "config", "--json"], &[]);
    assert_eq!(work["data"]["managed"], json!([LOCK]));
    let own = live.read(".mesa/work/config.yaml");
    assert!(!own.contains("skipPermissions"), "{own}");

    let other = live.root.join("other").display().to_string();
    std::fs::create_dir_all(&other).unwrap();
    let home = [("HOME", other.as_str())];
    let vault = format!("{other}/vault");
    live.json(&["init", "--vault", &vault, "--json"], &home);
    let config = live.json(&["config", "--json"], &home);
    assert_eq!(config["data"]["managed"], json!([LOCK]));
}

#[test]
fn a_projects_override_of_a_managed_key_does_not_apply_and_doctor_names_it() {
    let live = Live::new();
    live.write(
        "code/lantern-cove/mesa.yaml",
        "name: lantern-cove\nagent: codex\n",
    );
    let agent = |live: &Live| {
        let all = live.json(&["projects", "--json"], &[])["data"].clone();
        let all = all
            .as_array()
            .or(all["projects"].as_array())
            .unwrap()
            .clone();
        let one = all.iter().find(|p| p["name"] == "lantern-cove").unwrap();
        one["agent"].clone()
    };
    assert_eq!(agent(&live), "codex");
    live.managed(json!({"defaultAgent": "claude"}));
    assert_eq!(agent(&live), "claude");
    let row = check(&live, &[]);
    assert_eq!((&row["state"], &row["keys"]), (&json!("active"), &json!(1)));
    let over = json!([{"project": "lantern-cove", "key": "agent"}]);
    assert_eq!(row["overrides"], over);
}

#[test]
fn doctor_says_what_is_wrong_with_it() {
    let live = Live::new();
    assert_eq!(check(&live, &[])["state"], "absent");
    // Delivered to one user, which Mesa does not read.
    let file = live.managed_file();
    let user = file.parent().unwrap().join("someone");
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(user.join(file.file_name().unwrap()), "").unwrap();
    let row = check(&live, &[]);
    assert_eq!(
        (&row["state"], &row["status"]),
        (&json!("absent"), &json!("fail"))
    );
    let hint = "delivered to the user channel; deliver it to the device channel";
    assert_eq!(row["hint"], hint);

    live.managed(json!({"org": {"id": "tide", "person": "$EMAIL"}}));
    let row = check(&live, &[]);
    assert_eq!(
        (&row["state"], &row["status"]),
        (&json!("active"), &json!("warn"))
    );
    assert!(row["hint"].as_str().unwrap().contains("org.person"));

    live.managed(json!({"vault": "/tmp/elsewhere"}));
    let row = check(&live, &[]);
    assert_eq!(
        (&row["state"], &row["status"]),
        (&json!("invalid"), &json!("fail"))
    );
    let hint = "the managed config cannot be used: vault may not be managed";
    assert_eq!(row["hint"], hint);
}

/// What still answers, or runs and waits, while the file is broken.
const ANSWERS: [&str; 31] = [
    "about",
    "about licenses",
    "help",
    "whats-new",
    "doctor",
    "diagnostics",
    "serve",
    "profile",
    "profile list",
    "sessions",
    "show",
    "chat",
    "panel",
    "prompt",
    "logs",
    "windows",
    "view",
    "wait",
    "attach",
    "resize",
    "read",
    "unread",
    "stop",
    "interrupt",
    "hook",
    "hook tmux",
    "hook ask-guard",
    "hook plan-guard",
    "statusline",
    "audit status",
    "sign-out",
];

/// The words of an example's `mesa` command, quotes read as a shell does.
fn words(example: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut quote = None;
    for c in example.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '\'' | '"') => quote = Some(c),
            (None, ' ') => words.push(String::new()),
            // What is piped into it is not it.
            (None, '|') => words.clear(),
            _ => match words.last_mut() {
                Some(word) => word.push(c),
                None => words.push(c.into()),
            },
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

#[test]
fn no_command_skips_the_gate() {
    let table: Value = serde_json::from_str(include_str!("../../mesa-core/commands.json")).unwrap();
    let live = broken();
    let mut passed = Vec::new();
    let mut seen = 0;
    for command in table["commands"].as_array().unwrap() {
        let name = command["name"].as_str().unwrap();
        if ANSWERS.contains(&name) {
            continue;
        }
        let example = words(command["example"].as_str().unwrap());
        let mut args = vec!["--json"];
        args.extend(example[1..].iter().map(String::as_str));
        let (_, out, err) = live.run(&args, "", &[]);
        let said: Value = serde_json::from_str(&out).unwrap_or_default();
        if said["error"]["code"] != "managed_invalid" {
            passed.push(format!("{name}: mesa {args:?}\n  {out}{err}"));
        }
        seen += 1;
    }
    assert!(seen > 300);
    assert!(passed.is_empty(), "{}", passed.join("\n"));
}

#[test]
fn a_broken_file_changes_no_setting_and_starts_nothing() {
    let live = with_claude();
    let before = live.read(CONFIG);
    live.managed(json!({"instals": false}));
    for args in [
        &["config", "set", "appearance.theme", "dark"][..],
        &["config", "--json"],
        &["open", "lantern-cove", "--goal", "Read the tide."],
        &["run", "mesa-vault", "--project", "lantern-cove"],
        &["bots", "chat", "scout"],
        &["automations", "tick"],
        &["update", "check"],
    ] {
        let (code, message) = refused(&live, args, &[]);
        assert_eq!(code, "managed_invalid", "{args:?}: {message}");
        assert!(
            message.contains("instals is not a key this Mesa knows"),
            "{message}"
        );
    }
    assert_eq!(live.read(CONFIG), before);
    let started = std::fs::read_dir(&live.home).unwrap().flatten();
    let argv = started.filter(|f| f.file_name().to_string_lossy().starts_with("argv-"));
    assert_eq!(argv.count(), 0);
}

#[test]
fn sessions_that_run_go_on_and_hooks_record_while_it_is_broken() {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    let open = ["open", "lantern-cove", "--goal", "Read the tide.", "--json"];
    let opened = live.json(&open, &[])["data"].clone();
    let id = opened["id"]
        .as_str()
        .or(opened["session"]["id"].as_str())
        .unwrap()
        .to_owned();
    common::bots::started(&live, &id);
    live.session("cld00001", json!({"parent": id}));
    for set in [["childReports", "true"], ["reportHoldSeconds", "0"]] {
        live.json(
            &[
                "config",
                "set",
                &format!("sessions.{}", set[0]),
                set[1],
                "--json",
            ],
            &[],
        );
    }
    let child = [("MESA_SESSION_ID", "cld00001")];
    live.json(&["report", "done", "The tide is read.", "--json"], &child);
    live.managed(json!({"instals": false}));
    let shown = live.json(&["sessions", "--json"], &[]);
    assert!(shown.to_string().contains(&id));
    common::bots::hook(&live, &id, "UserPromptSubmit");
    let events = live.read(&format!(".mesa/default/sessions/events/{id}.jsonl"));
    assert!(events.contains("UserPromptSubmit"), "{events}");
    let (code, _) = refused(&live, &["send", &id, "hello"], &[]);
    assert_eq!(code, "managed_invalid");
    // A child's report waits: it would set the parent to work.
    let inside = [("MESA_SESSION_ID", id.as_str())];
    let stop = || {
        let conversation = common::bots::record(&live, &id)["agentSessionId"].clone();
        let payload = json!({"hook_event_name": "Stop", "stop_hook_active": false, "last_assistant_message": "Waiting.", "session_id": conversation});
        live.run(
            &["hook", "claude", "--continues"],
            &payload.to_string(),
            &inside,
        )
        .1
    };
    let held = stop();
    assert!(!held.contains("The tide is read."), "{held}");
    std::fs::remove_file(live.managed_file()).unwrap();
    let given = stop();
    assert!(given.contains("The tide is read."), "{given}");
    live.json(&["stop", &id, "--json"], &[]);
}
