//! The app cases of `mesa rename` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};

#[test]
fn rename_help() {
    case("rename-help", &["rename", "--help"], 0);
}

#[test]
fn rename_json() {
    case("rename-json", &["rename", "b2c3d4e5", "--json"], 2);
}

/// `rename <session> --auto`: one Haiku ask through `claude -p --model haiku` (a scripted
/// claude here; the CLI holds the API, not Mesa) over the session's goal, its reply kept as the
/// agentName with a receipt, and not asked again.
#[test]
fn rename_auto_asks_haiku_for_a_name() {
    let live = Live::new();
    live.tool(
        "claude",
        "printf '%s|' \"$@\" \"[$MESA_SESSION_ID]\" >> \"$HOME/asked-args\"\ncat > \"$HOME/asked\"\necho 'Fix Login Redirect'\n",
    );
    let id = "ab12cd34";
    live.session(
        id,
        serde_json::json!({"goal": "the login page sends people back to /home"}),
    );
    let named = live.json(
        &["rename", id, "--auto", "--json"],
        &[("MESA_SESSION_ID", id)],
    );
    assert_eq!(named["data"]["agentName"], "fix-login-redirect", "{named}");
    let receipt = named["data"]["receipt"]["path"].as_str().unwrap();
    assert!(
        live.read(&format!("vault/{receipt}"))
            .contains("Named session ab12cd34 fix-login-redirect")
    );
    assert_eq!(
        live.read("asked-args"),
        "-p|--model|haiku|--no-session-persistence|--setting-sources||--strict-mcp-config|--tools||[]|"
    );
    let asked = live.read("asked");
    assert!(asked.starts_with("Name a coding session"), "{asked}");
    assert!(
        asked.ends_with("<message>\nthe login page sends people back to /home\n</message>"),
        "{asked}"
    );
    // Named once: a second call asks nothing.
    let again = live.json(&["rename", id, "--auto", "--json"], &[]);
    assert_eq!(again["data"]["receipt"], serde_json::Value::Null);
    assert_eq!(live.read("asked-args").matches("haiku").count(), 1);
}

/// `sessions.autoName` off, by the person or the company: nothing is asked, and no message leaves.
#[test]
fn rename_auto_asks_nothing_when_naming_is_off() {
    let live = Live::new();
    live.tool(
        "claude",
        "touch \"$HOME/asked\"\necho 'Fix Login Redirect'\n",
    );
    let id = "ab12cd34";
    live.session(id, serde_json::json!({"goal": "the login page"}));
    let auto = ["rename", id, "--auto", "--json"];
    let set = ["config", "set", "sessions.autoName", "false", "--json"];
    assert_eq!(live.json(&set, &[])["data"]["value"], false);
    let said = live.said(&auto, "", &[]);
    assert_eq!(said["error"]["code"], "usage", "{said}");
    let set = ["config", "set", "sessions.autoName", "true", "--json"];
    live.json(&set, &[]);
    live.managed(serde_json::json!({"sessions": {"autoName": false}}));
    let said = live.said(&auto, "", &[]);
    assert_eq!(said["error"]["code"], "managed_blocked", "{said}");
    assert!(!live.home.join("asked").exists());
    // Given back, it names again.
    live.managed(serde_json::json!({"sessions": {"autoName": true}}));
    let said = live.json(&auto, &[]);
    assert_eq!(said["data"]["agentName"], "fix-login-redirect", "{said}");
}
