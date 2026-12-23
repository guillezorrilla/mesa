//! What runs with nobody at the terminal, on Linux (ADR-0049): units of the person's own systemd.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::slack::Slack;
use common::systemd::{FILES, linux, units};
use common::{Live, http, message};
use serde_json::{Value, json};

const OFF: &str = "sudo loginctl enable-linger ";

fn install(live: &Live) -> Value {
    live.said(&["automations", "install", "--json"], "", &[])
}

#[test]
fn the_scheduler_is_a_timer_and_goes_with_all_it_brought() {
    let live = linux();
    let said = install(&live);
    let data = &said["data"];
    assert_eq!(data["loaded"], true, "{said}");
    assert_eq!(data.get("warning"), None, "{said}");
    let file = format!("{FILES}/com.mesa.automations.default.service");
    assert_eq!(data["plist"], live.home.join(&file).display().to_string());
    assert_eq!(
        units(&live, FILES),
        [
            "com.mesa.automations.default.service",
            "com.mesa.automations.default.timer",
            "com.mesa.resume.default.service"
        ]
    );
    // What starts with the machine, and what was started now.
    let enabled = [
        "com.mesa.automations.default.timer",
        "com.mesa.resume.default.service",
    ];
    assert_eq!(units(&live, "enabled"), enabled);
    assert_eq!(units(&live, "units"), enabled[..1]);

    let unit = live.read(&file);
    let root = live.home.join(".mesa/default").display().to_string();
    for line in [
        "Type=oneshot".to_owned(),
        "KillMode=process".into(),
        format!("WorkingDirectory={root}"),
        format!("StandardError=append:{root}/automation-stderr.log"),
        format!("Environment=\"HOME={}\"", live.home.display()),
        "Environment=\"MESA_SESSION_ID=\"".into(),
    ] {
        assert!(unit.lines().any(|l| l == line), "{line}\n{unit}");
    }
    let runs = unit.lines().find(|l| l.starts_with("ExecStart=")).unwrap();
    assert!(runs.starts_with("ExecStart=\":/"), "{runs}");
    assert!(runs.ends_with("\"--profile\" \"default\" \"--json\" \"automations\" \"tick\""));
    let timer = live.read(&format!("{FILES}/com.mesa.automations.default.timer"));
    assert!(timer.contains("OnUnitActiveSec=30\n"), "{timer}");
    let resume = live.read(&format!("{FILES}/com.mesa.resume.default.service"));
    assert!(
        resume.contains("\"resume\" \"--all\" \"--interrupted\"\n"),
        "{resume}"
    );

    assert_eq!(live.check(&[], "restart").unwrap()["ok"], true);
    // Its profile stays while it is there.
    let deleted = live.said(
        &["profile", "delete", "default", "--yes", "--json"],
        "",
        &[],
    );
    assert_eq!(deleted["ok"], false, "{deleted}");

    let gone = live.json(&["automations", "uninstall", "--json"], &[]);
    assert_eq!(gone["data"]["loaded"], false, "{gone}");
    for dir in [FILES, "enabled", "units"] {
        assert_eq!(units(&live, dir), [""; 0], "{dir}");
    }
    assert!(!live.home.join("Library").exists());
}

#[test]
fn one_that_does_not_start_leaves_nothing() {
    let live = linux();
    live.write("no-systemd", "");
    let said = install(&live);
    let why = message(&said);
    assert!(
        why.contains("cannot install scheduler: Failed to connect to bus"),
        "{why}"
    );
    assert!(!why.contains("enable-linger"), "{why}");
    live.write("linger", "no\n");
    let said = install(&live);
    assert!(message(&said).contains(OFF), "{said}");
    live.write("linger", "yes\n");
    assert_eq!(units(&live, FILES), [""; 0]);
    std::fs::remove_file(live.home.join("no-systemd")).unwrap();
    assert_eq!(install(&live)["data"]["loaded"], true);

    // A line break would start a line of its own in the unit.
    let live = linux();
    let path = format!(
        "{}:/usr/bin:/bin:/x\nExecStartPre=/bin/false",
        live.bin.display()
    );
    let said = live.said(
        &["automations", "install", "--json"],
        "",
        &[("PATH", &path)],
    );
    assert!(message(&said).contains("line break"), "{said}");
    assert_eq!(units(&live, FILES), [""; 0]);
}

/// A broker that opens a pairing and holds the one that is kept.
fn broker(live: &Live) -> String {
    http::serve(live, |request| {
        let said = match request.line.split(' ').next()? {
            "POST" => json!({"pairingId": "P1", "macToken": "tide",
                "expiresAt": "2099-01-01T10:10:00.000Z"}),
            "GET" => json!({"pairingId": "P1"}),
            _ => json!({}),
        };
        Some((200, String::new(), said.to_string().into_bytes()))
    })
}

#[test]
fn the_phones_listener_is_a_unit_while_a_phone_is_paired() {
    let live = linux();
    live.write("linger", "no\n");
    let host = "tide-pool-".repeat(8);
    live.tool(
        "uname",
        &format!("[ \"$*\" = -n ] && echo {host} && exit 0\n"),
    );
    let base = broker(&live);
    let env = [("MESA_BROKER_URL", base.as_str())];
    let pair = live.json(&["phone", "pair", "--json"], &env);
    assert!(
        pair["data"]["warning"].as_str().unwrap().contains(OFF),
        "{pair}"
    );
    // A name for the phone to show: this machine's, cut to the 64 characters a pairing link holds.
    let link = pair["data"]["qr"].as_str().unwrap();
    assert!(link.ends_with(&format!("&n={}", &host[..64])), "{link}");

    // The phone joined.
    let item = ".mesa/secrets/mesa.default.phone@pairing";
    let mut kept: Value = serde_json::from_str(&live.read(item)).unwrap();
    kept["phoneKey"] = kept["publicKey"].clone();
    live.write(item, &kept.to_string());
    let status = live.json(&["phone", "status", "--json"], &env);
    assert_eq!(status["data"]["listening"], true, "{status}");
    let unit = live.read(&format!("{FILES}/com.mesa.phone.default.service"));
    assert!(unit.contains("Restart=on-failure\n") && unit.contains("StartLimitIntervalSec=0\n"));
    assert!(
        unit.contains(&format!("Environment=\"MESA_BROKER_URL={base}\"\n")),
        "{unit}"
    );
    assert_eq!(
        units(&live, "enabled"),
        [
            "com.mesa.phone.default.service",
            "com.mesa.resume.default.service"
        ]
    );

    live.json(&["phone", "unpair", "--json"], &env);
    assert_eq!(units(&live, FILES), [""; 0]);
    assert_eq!(units(&live, "units"), [""; 0]);
    assert!(!live.home.join(item).exists());
}

#[test]
fn slacks_listener_is_a_unit_while_slack_is_connected() {
    let live = linux();
    let slack = Slack::new(&live);
    live.write("linger", "no\n");
    install(&live);
    let row = slack.connect(&live);
    assert_eq!(row["installed"], true, "{row}");
    assert!(row["warning"].as_str().unwrap().contains(OFF), "{row}");
    assert!(units(&live, "units").contains(&"com.mesa.slack.default.service".to_owned()));
    let tokens = units(&live, ".mesa/secrets");
    assert!(!tokens.is_empty() && tokens.iter().all(|t| t.starts_with("mesa.default.slack@")));
    live.json(&["slack", "disconnect", "--json"], &slack.env());
    assert_eq!(units(&live, ".mesa/secrets"), [""; 0]);
    // The scheduler is still there, so what a restart ends is still opened again.
    assert_eq!(units(&live, "enabled").len(), 2);
}

/// Opens a session of an invented agent; how its tmux server was started.
fn opened(live: &Live) -> String {
    live.tool(
        "claude",
        "case \"$1\" in --version) echo '2.1.300 (Claude Code)'; exit 0 ;; agents) echo '[]'; exit 0 ;; esac\nsleep 30\n",
    );
    for _ in 0..2 {
        live.json(&["open", "lantern-cove", "--json"], &[]);
    }
    std::fs::read_to_string(live.home.join("systemd-run.log")).unwrap_or_default()
}

#[test]
fn the_tmux_server_starts_once_in_a_unit_of_its_own() {
    let log = opened(&linux());
    let first =
        "--user --scope --quiet --collect -- tmux -u -L mesa-default -f /dev/null start-server";
    assert!(log.starts_with(first), "{log}");
    assert_eq!(log.matches("start-server").count(), 1, "{log}");
}

#[test]
fn a_server_stays_out_of_the_persons_systemd_when_it_ends_at_sign_out() {
    let live = linux();
    live.write("linger", "no\n");
    assert_eq!(opened(&live), "");
    // The same where systemd-run does not work.
    let live = linux();
    live.tool("systemd-run", "exit 1\n");
    opened(&live);
}
