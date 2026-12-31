//! The secrets on Linux (ADR-0049): files only their owner can open, and what is refused.

use crate::common;

use std::os::unix::fs::{MetadataExt, symlink};
use std::path::PathBuf;

use common::{Live, chmod, http, message, moves};
use serde_json::{Value, json};

const KEY: &str = "ts-invented-key-1";
const ITEM: &str = "mesa-default-decisions@typesafe";

fn mode(path: PathBuf) -> u32 {
    std::fs::symlink_metadata(path).unwrap().mode() & 0o7777
}

fn secrets(live: &Live) -> PathBuf {
    live.home.join(".mesa/secrets")
}

/// A case whose Decision model answers, on Linux, with an osascript that would log a call.
fn linux() -> (Live, String) {
    let live = Live::linux();
    let base = http::serve(&live, |request| {
        let sent: Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(sent["model"], "jev-1.16.0");
        let answer = json!({"type": "choice", "choice": "idle",
            "probabilities": {"working": 0.1, "idle": 0.9}, "confidence": 0.9});
        let body = json!({"model": "jev-1.16.0", "answers": {"state": answer}});
        Some((200, String::new(), body.to_string().into_bytes()))
    });
    live.tool(
        "osascript",
        "echo asked >> \"$HOME/osascript.log\"; exit 1\n",
    );
    (live, base)
}

fn set(live: &Live, base: &str) -> Value {
    let args = ["decisions", "key", "set", "typesafe", "--json"];
    live.said(&args, KEY, &[("MESA_TEST_BASE_URL", base)])
}

fn list(live: &Live) -> Value {
    live.said(&["decisions", "key", "list", "--json"], "", &[])
}

#[test]
fn a_key_is_kept_in_a_file_of_its_owner_alone() {
    let (live, base) = linux();
    let said = set(&live, &base);
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(mode(secrets(&live)), 0o700);
    assert_eq!(mode(secrets(&live).join(ITEM)), 0o600);
    assert!(live.read(&format!(".mesa/secrets/{ITEM}")).contains(KEY));
    let listed = list(&live);
    assert!(
        listed["ok"] == true && !listed.to_string().contains(KEY),
        "{listed}"
    );
    assert!(!said.to_string().contains(KEY), "{said}");

    // Set again, it is replaced whole and no temporary file stays.
    assert_eq!(set(&live, &base)["ok"], true);
    assert_eq!(std::fs::read_dir(secrets(&live)).unwrap().count(), 1);

    let gone = ["decisions", "key", "remove", "typesafe", "--json"];
    live.json(&gone, &[]);
    assert_eq!(std::fs::read_dir(secrets(&live)).unwrap().count(), 0);
    assert!(!live.home.join("osascript.log").exists());
}

#[test]
fn what_others_could_open_is_refused_with_the_command_that_fixes_it() {
    let (live, base) = linux();
    set(&live, &base);
    let folder = secrets(&live);
    let item = folder.join(ITEM);
    let refused = |what: &PathBuf, fix: &str| {
        for said in [list(&live), set(&live, &base)] {
            let why = message(&said);
            assert!(why.contains(&what.display().to_string()), "{why}");
            assert!(why.contains(fix) && !why.contains(KEY), "{why}");
        }
    };
    for loose in [0o755, 0o710, 0o720] {
        chmod(&folder, loose);
        refused(&folder, "run: chmod 700 ");
    }
    chmod(&folder, 0o700);
    for loose in [0o640, 0o602, 0o644] {
        chmod(&item, loose);
        refused(&item, "run: chmod 600 ");
    }
    chmod(&item, 0o600);
    assert_eq!(list(&live)["ok"], true);
}

#[test]
fn a_link_is_never_followed() {
    let (live, base) = linux();
    set(&live, &base);
    let folder = secrets(&live);
    let item = folder.join(ITEM);

    // The item, to a file that would read as well.
    let other = live.home.join("other");
    std::fs::rename(&item, &other).unwrap();
    symlink(&other, &item).unwrap();
    let before = std::fs::read_to_string(&other).unwrap();
    for said in [list(&live), set(&live, &base)] {
        let why = message(&said);
        assert!(
            why.contains("is a symlink") && why.contains("run: rm "),
            "{why}"
        );
    }
    let gone = ["decisions", "key", "remove", "typesafe", "--json"];
    assert!(message(&live.said(&gone, "", &[])).contains("is a symlink"));
    assert_eq!(std::fs::read_to_string(&other).unwrap(), before);
    std::fs::remove_file(&item).unwrap();

    // The temporary file's place, before a write: replaced, not written through.
    symlink(&other, folder.join(format!(".{ITEM}.tmp"))).unwrap();
    assert_eq!(set(&live, &base)["ok"], true);
    assert_eq!(std::fs::read_to_string(&other).unwrap(), before);
    assert!(std::fs::symlink_metadata(&item).unwrap().is_file());

    // The folder.
    let real = live.home.join("real");
    std::fs::rename(&folder, &real).unwrap();
    symlink(&real, &folder).unwrap();
    for said in [list(&live), set(&live, &base)] {
        assert!(message(&said).contains("is a symlink"), "{said}");
    }
}

#[test]
fn a_connection_and_the_sign_in_go_from_their_files() {
    let (live, _) = linux();
    let connection = json!({"status": "connected", "accessToken": "invented", "sites": []});
    let person = json!({"iss": "https://id.example", "company": "larkfield.example", "id": "1", "nonce": "n"});
    let sign_in = json!({"person": person, "client": "c", "refresh": "r", "checked": 1, "up": 1,
        "boot": "b", "seen": 1, "tried": 1});
    for (name, value) in [
        ("mesa.default.sources@notion", connection),
        ("mesa.sign-in@company", sign_in),
    ] {
        live.write(&format!(".mesa/secrets/{name}"), &value.to_string());
        chmod(&secrets(&live).join(name), 0o600);
    }
    chmod(&secrets(&live), 0o700);
    let listed = live.json(&["sources", "list", "--json"], &[]).to_string();
    assert!(listed.contains("\"status\":\"connected\""), "{listed}");
    live.json(&["sources", "disconnect", "notion", "--json"], &[]);
    let (_, out, _) = live.run(&["sign-out"], "", &[]);
    assert!(out.contains("gone from ~/.mesa/secrets"), "{out}");
    assert_eq!(std::fs::read_dir(secrets(&live)).unwrap().count(), 0);
}

#[test]
fn a_renamed_profile_keeps_its_key() {
    let (live, base) = linux();
    let env = [("MESA_TEST_BASE_URL", base.as_str())];
    let vault = live.home.join("reef-vault").display().to_string();
    live.json(
        &["profile", "create", "reef", "--vault", &vault, "--json"],
        &[],
    );
    let set = [
        "--profile",
        "reef",
        "decisions",
        "key",
        "set",
        "typesafe",
        "--json",
    ];
    let said = live.said(&set, KEY, &env);
    assert_eq!(said["ok"], true, "{said}");
    let kept = || common::systemd::units(&live, ".mesa/secrets");
    assert_eq!(kept(), ["mesa-reef-decisions@typesafe"]);
    // The jar opens only with the key that sealed it.
    live.write("ca.pem", "invented");
    let ca = live.home.join("ca.pem").display().to_string();
    let origin = "https://harbor.example";
    let jar = |profile: &str, input: Value| {
        let args = ["--profile", profile, "api", "jar", "--json"];
        live.said(&args, &input.to_string(), &[])
    };
    let set = json!({"workspace":"w","action":"setCertificates","origin":origin,"privateCa":ca});
    assert_eq!(jar("reef", set)["ok"], true);
    live.json(&["profile", "rename", "reef", "cove", "--json"], &[]);
    assert_eq!(
        kept(),
        ["mesa-cove-decisions@typesafe", "mesa.cove.api@jar"]
    );
    let listed = jar("cove", json!({"workspace":"w","action":"list"}));
    assert_eq!(
        listed["data"]["certificates"][0]["origin"], origin,
        "{listed}"
    );
}

#[test]
fn projects_move_and_no_profile_takes_the_folders_name() {
    let mut live = moves::four_projects();
    live.system = "linux";
    let said = moves::moved(&live, &["--yes"]);
    assert_eq!(said["copied"], true, "{said}");
    assert!(!live.home.join("keychain").exists());

    let vault = live.home.join("secret-vault").display().to_string();
    let args = ["profile", "create", "secrets", "--vault", &vault, "--json"];
    let refused = live.said(&args, "", &[]);
    assert!(
        message(&refused).contains("cannot be named secrets"),
        "{refused}"
    );
    assert!(!secrets(&live).join("config.yaml").exists());
}
