//! What Mesa says and does on a Linux machine that it does otherwise on a Mac (ADR-0048, ADR-0049).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::systemd::linux;
use common::{Live, http, message};
use serde_json::{Value, json};

const NO_RULES: &str = "no company rules are read on a Linux machine";

fn check(live: &Live, name: &str) -> Value {
    live.check(&[], name)
        .unwrap_or_else(|| panic!("no check {name}"))
}

#[test]
fn doctor_names_what_linux_needs_in_its_own_commands() {
    let live = linux();
    live.write("linger", "no\n");
    std::fs::remove_file(live.bin.join("tmux")).unwrap();
    // Only the case's own programs, so that the machine's tmux is not found.
    std::fs::remove_file(live.bin.join("git")).unwrap();
    let path = live.bin.display().to_string();
    let (code, out, _) = live.run(&["doctor", "--json"], "", &[("PATH", &path)]);
    assert_eq!(code, Some(3), "{out}");
    for mac in ["brew", "/Applications", "bsidian", "launchd", "Keychain"] {
        assert!(!out.contains(mac), "{mac}: {out}");
    }
    let said: Value = serde_json::from_str(&out).unwrap();
    assert!(
        said["data"]["summary"]
            .as_str()
            .unwrap()
            .contains("tmux, git and"),
        "{said}"
    );
    let checks = said["data"]["checks"].as_array().unwrap();
    let hint = |name: &str| {
        let check = checks.iter().find(|c| c["name"] == name);
        let check = check.unwrap_or_else(|| panic!("no {name}: {said}"));
        check["hint"].as_str().unwrap().to_owned()
    };
    assert!(hint("tmux").contains("`sudo apt-get install -y tmux`"));
    assert!(hint("git").contains("`sudo apt-get install -y git`"));
    assert!(hint("claude").contains("https://claude.ai/install.sh"));
    assert!(hint("lingering").contains("sudo loginctl enable-linger "));
    assert!(hint("restart").contains("`mesa automations install`"));
    assert_eq!(hint("secrets"), "");
    assert!(hint("managed").contains(NO_RULES));

    live.write("linger", "yes\n");
    live.write(".mesa/secrets/mesa.default.phone@pairing", "{}");
    assert_eq!(check(&live, "lingering")["ok"], true);
    let secrets = check(&live, "secrets");
    assert!(
        secrets["hint"].as_str().unwrap().contains("run: chmod "),
        "{secrets}"
    );
}

#[test]
fn a_managed_config_is_no_rule_on_linux_and_it_says_so() {
    let live = linux();
    live.managed(json!({"guardrail": "strict", "phone": {"pairing": false}}));
    let config = live.json(&["config", "--json"], &[])["data"].clone();
    assert!(
        config["companyRules"]
            .as_str()
            .unwrap()
            .starts_with(NO_RULES),
        "{config}"
    );
    assert_eq!(config.get("managed"), None, "{config}");
    let mac = Live::new();
    assert_eq!(
        mac.json(&["config", "--json"], &[])["data"].get("companyRules"),
        None
    );
}

#[test]
fn what_needs_the_mac_says_so() {
    let live = linux();
    for args in [
        &["vault", "open"][..],
        &["obsidian", "manager"],
        &["browser", "external", "https://tide.example"],
        &["library", "key", "--new"],
        &["profile", "open", "default"],
        &["doctor", "install", "tmux"],
    ] {
        let said = live.said(&[args, &["--json"]].concat(), "", &[]);
        assert_eq!(said["error"]["code"], "needs_mac", "{args:?} {said}");
        let why = message(&said);
        assert!(
            why.contains("needs the Mac: this is a Linux machine"),
            "{why}"
        );
    }
}

#[test]
fn agents_in_the_persons_own_folder_are_found() {
    let live = linux();
    let own = live.home.join(".local/bin");
    std::fs::create_dir_all(&own).unwrap();
    live.tool("claude", "echo '2.1.300 (Claude Code)'\n");
    std::fs::rename(live.bin.join("claude"), own.join("claude")).unwrap();
    // A command SSH runs has no login shell to add the folder.
    assert_eq!(check(&live, "claude")["ok"], true);
    let mut mac = live;
    mac.system = "macos";
    assert_eq!(check(&mac, "claude")["ok"], false);
}

#[test]
fn the_phone_hears_as_nobody_sits_at_the_machine() {
    let mut live = linux();
    let base = http::serve(&live, |_| Some((200, String::new(), b"{}".to_vec())));
    let now = std::process::Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%S.000Z"])
        .output();
    let now = String::from_utf8(now.unwrap().stdout).unwrap();
    live.session("a1b2c3d4", json!({}));
    let item = json!({"session": "a1b2c3d4", "at": now.trim(), "kind": "input-required",
        "title": "Which tide?", "fingerprint": "f1", "target": {"kind": "session", "id": "a1b2c3d4"}});
    let inbox = json!({"read": [], "cleared": [], "items": [item]});
    let key = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
    let pairing = json!({"broker": base, "pairingId": "P1", "macToken": "tide", "privateKey": key,
        "publicKey": key, "phoneKey": key, "createdAt": "2026-01-01T10:00:00.000Z",
        "expiresAt": "2026-01-01T10:10:00.000Z", "pairedAt": "2026-01-01T10:01:00.000Z",
        "sentSeq": 0, "takenSeq": 0})
    .to_string();
    live.write(".mesa/default/notifications.json", &inbox.to_string());
    live.write("keychain/mesa.default.phone.pairing", &pairing);
    let secret = ".mesa/secrets/mesa.default.phone@pairing";
    live.write(secret, &pairing);
    for (path, mode) in [(".mesa/secrets", 0o700), (secret, 0o600)] {
        let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
        std::fs::set_permissions(live.home.join(path), mode).unwrap();
    }
    // At a Mac that was used just now, the notice stays there.
    live.tool("ioreg", "echo '\"HIDIdleTime\" = 1000'\n");
    live.system = "macos";
    let push = |live: &Live| live.json(&["phone", "push", "--json"], &[])["data"].clone();
    assert_eq!(push(&live)["status"], "at-desk");
    live.system = "linux";
    let sent = push(&live);
    assert_eq!(sent["pushed"].as_array().map(Vec::len), Some(1), "{sent}");
}
