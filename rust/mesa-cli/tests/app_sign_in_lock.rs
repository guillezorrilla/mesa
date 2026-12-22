//! What a required company sign-in stops while there is none, for how long one holds without a check, and
//! what ends it (ADR-0046).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::bots::{self, CLAUDE};
use common::identity::{Identity, KEPT, Plan, aged, kept, required};
use serde_json::{Value, json};

/// Nobody answers there.
const OFFLINE: &[(&str, &str)] = &[("MESA_TEST_BASE_URL", "http://127.0.0.1:1")];
const OPEN: &[&str] = &["open", "lantern-cove", "--goal", "Read the tide."];

fn home() -> (Live, Identity) {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    let identity = Identity::google(&live);
    (live, identity)
}

fn offline(live: &Live, args: &[&str]) -> Value {
    live.said(&[args, &["--json"]].concat(), "", OFFLINE)
}

fn id(opened: &Value) -> String {
    let data = &opened["data"];
    let id = data["id"].as_str().or(data["session"]["id"].as_str());
    id.unwrap_or_else(|| panic!("{opened}")).to_owned()
}

/// Why nothing starts, by the code in the refusal; none when it started.
fn why(said: &Value) -> Option<String> {
    if said["ok"] == true {
        return None;
    }
    assert_eq!(said["error"]["code"], "sign_in_required", "{said}");
    let reason = said["error"]["details"]["reason"].as_str().unwrap();
    Some(reason.to_owned())
}

fn events(live: &Live, action: &str) -> Vec<Value> {
    let file = live.home.join(".mesa/default/audit/events.jsonl");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let all = text.lines().map(|line| serde_json::from_str(line).unwrap());
    all.filter(|event: &Value| event["action"] == action)
        .collect()
}

#[test]
fn nothing_starts_or_is_sent_until_somebody_signs_in() {
    let (live, identity) = home();
    let running = id(&identity.mesa(&live, OPEN));
    bots::started(&live, &running);
    let next = id(&identity.mesa(&live, &[OPEN, &["--after", &running]].concat()));
    let rule = "{name: tide, project: lantern-cove, when: cron, cron: '* * * * *', run: open, goal: Read the tide., guardrail: allow}";
    identity.mesa(&live, &["automations", "add", rule]);
    live.session("cld00001", json!({"endedAt": "2026-01-01T11:00:00.000Z", "agentSessionId": "36c173f2-803e-4845-bd97-a032b37c6d6d",
        "lastState": {"state": "done", "confidence": 1, "at": "2026-01-01T11:00:00.000Z", "source": "hook"}}));
    live.managed(required());
    for args in [
        OPEN,
        &["open", "lantern-cove", "--agent", "terminal"],
        &["worker", "lantern-cove", "Read the tide."],
        &[OPEN, &["--after", &running]].concat(),
        &["resume", "cld00001"],
        &["fork", &running],
        &["send", &running, "Go on."],
        &["answer", &running, "1"],
        &["type", &running, "Go on."],
        &["keys", &running, "Enter"],
        &["sessions", "model", &running, "opus"],
        &["sessions", "mode", &running, "bypassPermissions"],
        &["force-start", &next],
        &["handoff", &running, "--note", "The tables are right."],
        &["run", "mesa-vault", "--project", "lantern-cove"],
        &["reports", "--deliver"],
        &["pr-events", "--deliver"],
        &["tasks", "create", "Read the tide."],
    ] {
        let said = identity.mesa(&live, args);
        assert_eq!(why(&said).as_deref(), Some("nobody"), "{args:?}");
    }
    let message = identity.mesa(&live, OPEN)["error"]["message"].clone();
    assert_eq!(
        message,
        "Larkfield asks you to sign in first: run mesa sign-in"
    );

    // What reads goes on, and what runs keeps running.
    for args in [
        &["sessions"][..],
        &["show", &running],
        &["config"],
        &["receipts"],
        &["sign-in", "status"],
        &["audit", "status"],
    ] {
        assert_eq!(identity.mesa(&live, args)["ok"], true, "{args:?}");
    }
    for args in [&["--help"][..], &["--version"], &["open", "--help"]] {
        assert_eq!(live.run(args, "", &[]).0, Some(0), "{args:?}");
    }
    let doctor = identity.mesa(&live, &["doctor"]).to_string();
    assert!(
        doctor.contains("Larkfield asks you to sign in first"),
        "{doctor}"
    );
    assert!(!doctor.contains("goes on:"), "{doctor}");
    assert!(doctor.contains("\"Company sign-in\""), "{doctor}");

    bots::scheduled(&live);
    let ticked = identity.mesa(&live, &["automations", "tick"]);
    assert_eq!(ticked["data"]["inert"], true, "{ticked}");
    // A queued one waits on, whatever it waited for.
    identity.mesa(&live, &["stop", &running]);
    identity.mesa(&live, &["sessions"]);
    let state = bots::record(&live, &next)["lastState"]["state"].clone();
    assert_eq!(state, "queued");
    let locked = events(&live, "signin.locked");
    assert!(!locked.is_empty());
    assert_eq!(locked[0]["reason"], "nobody", "{locked:?}");

    let signed = identity.mesa(&live, &["sign-in"]);
    assert_eq!(signed["ok"], true, "{signed}");
    identity.mesa(&live, &["sessions"]);
    bots::started(&live, &next);
    let ran = identity.mesa(&live, &["automations", "tick"]);
    assert_eq!(ran["data"]["runs"][0]["status"], "done", "{ran}");
}

#[test]
fn the_person_who_signed_in_is_on_what_is_recorded() {
    let (live, identity) = home();
    let mut managed = required();
    managed["org"]["person"] = json!("someone-else");
    live.managed(managed);
    identity.mesa(&live, &["sign-in"]);
    let opened = id(&identity.mesa(&live, OPEN));
    let person = "https://accounts.google.com#person-1";
    let record = bots::record(&live, &opened);
    assert_eq!(
        (&record["org"], &record["person"]),
        (&json!("larkfield"), &json!(person))
    );
    let status = identity.mesa(&live, &["audit", "status"]);
    assert_eq!(status["data"]["person"], person);
    let signed = events(&live, "signin.in");
    assert_eq!(signed.len(), 1);
    assert_eq!(signed[0]["data"]["email"], "ines@larkfield.example");
    identity.mesa(&live, &["sign-out"]);
    assert_eq!(events(&live, "signin.out")[0]["reason"], "asked");
    let status = identity.mesa(&live, &["audit", "status"]);
    assert_eq!(status["data"]["person"], "someone-else");
}

#[test]
fn a_sign_in_holds_offline_for_the_grace_time_and_no_longer() {
    let (live, identity) = home();
    live.managed(required());
    identity.mesa(&live, &["sign-in"]);
    aged(&live, 71);
    assert_eq!(why(&offline(&live, OPEN)), None);
    let status = offline(&live, &["sign-in", "status"])["data"].clone();
    assert_eq!(
        (&status["lastError"], &status["locked"]),
        (&json!("offline"), &Value::Null)
    );

    // The clock that was moved back gives none of it again, also when this Mac restarted.
    let good = live.read(KEPT);
    kept(&live, |kept| {
        kept["seen"] = json!(kept["seen"].as_i64().unwrap() + 40 * 3_600_000);
        kept["boot"] = json!("another");
    });
    assert_eq!(
        why(&offline(&live, OPEN)).as_deref(),
        Some("clock_moved_back")
    );
    live.write(KEPT, &good);

    aged(&live, 2);
    assert_eq!(why(&offline(&live, OPEN)).as_deref(), Some("grace_over"));
    let mut longer = required();
    longer["signIn"]["offlineGraceHours"] = json!(100);
    live.managed(longer);
    assert_eq!(why(&offline(&live, OPEN)), None);
    live.managed(required());
    assert_eq!(why(&offline(&live, OPEN)).as_deref(), Some("grace_over"));

    // Online again, the work itself has it checked.
    kept(&live, |kept| kept["tried"] = json!(0));
    assert_eq!(why(&identity.mesa(&live, OPEN)), None);
    let status = identity.mesa(&live, &["sign-in", "status"])["data"].clone();
    assert_eq!(status["lastError"], Value::Null, "{status}");
}

#[test]
fn a_check_each_hour_keeps_or_ends_the_sign_in() {
    let (live, identity) = home();
    live.managed(required());
    identity.mesa(&live, &["sign-in"]);
    let asked = identity.bodies().len();
    identity.mesa(&live, &["sign-in", "status"]);
    assert_eq!(identity.bodies().len(), asked, "not due yet");
    let due = |plan: Plan| {
        identity.plan(plan);
        aged(&live, 2);
        identity.mesa(&live, &["sign-in", "status"])["data"].clone()
    };
    let claims = |claims: Value| Plan {
        claims,
        ..Plan::default()
    };
    let fails = |status: u16, error: &'static str| Plan {
        fails: Some((status, error)),
        ..Plan::default()
    };

    let renewed = due(Plan {
        tokens: json!({"refresh_token": "the-second-token"}),
        ..Plan::default()
    });
    assert_eq!(renewed["lastError"], Value::Null, "{renewed}");
    let first = field_of(&live, "refresh");
    assert_eq!(first, "the-second-token");
    due(Plan {
        tokens: json!({"refresh_token": null}),
        ..Plan::default()
    });
    assert_eq!(field_of(&live, "refresh"), "the-second-token");
    let last = identity.bodies().pop().unwrap();
    assert!(last.contains("refresh_token=the-second-token"), "{last}");

    // These say nothing sure of the person, so the grace time runs.
    let expired = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() - 600;
    let unsigned = Plan {
        unsigned: true,
        ..Plan::default()
    };
    for (code, plan) in [
        ("status_503", fails(503, "down")),
        ("status_429", fails(429, "slow_down")),
        ("invalid_client", fails(401, "invalid_client")),
        ("signature", unsigned),
        ("expired", claims(json!({"exp": expired}))),
        ("nonce", claims(json!({"nonce": "another"}))),
    ] {
        let status = due(plan);
        assert_eq!(
            (&status["lastError"], &status["locked"]),
            (&json!(code), &Value::Null)
        );
    }

    for (code, plan) in [
        ("invalid_grant", fails(400, "invalid_grant")),
        ("admin_policy_enforced", fails(400, "admin_policy_enforced")),
        ("no_company", claims(json!({"hd": null}))),
        ("company", claims(json!({"hd": "other.example"}))),
        ("another_person", claims(json!({"sub": "person-2"}))),
    ] {
        identity.plan(Plan::default());
        identity.mesa(&live, &["sign-in"]);
        let status = due(plan);
        assert_eq!(status["locked"]["reason"], "nobody", "{code}: {status}");
        assert!(!live.home.join(KEPT).exists(), "{code}");
        assert_eq!(why(&identity.mesa(&live, OPEN)).as_deref(), Some("nobody"));
        let ended = events(&live, "signin.out").pop().unwrap();
        assert_eq!(ended["reason"], code);
    }
}

fn field_of(live: &Live, name: &str) -> String {
    let kept: Value = serde_json::from_str(live.read(KEPT).trim()).unwrap();
    kept[name].as_str().unwrap().to_owned()
}

#[test]
fn the_managed_config_is_read_again_each_time() {
    let (live, identity) = home();
    live.managed(required());
    identity.mesa(&live, &["sign-in"]);
    assert_eq!(why(&identity.mesa(&live, OPEN)), None);
    let mut other = required();
    other["signIn"]["companies"] = json!(["other.example"]);
    live.managed(other);
    assert_eq!(why(&offline(&live, OPEN)).as_deref(), Some("company"));
    let mut client = required();
    client["signIn"]["clientId"] = json!("another-client");
    live.managed(client);
    assert_eq!(
        why(&offline(&live, OPEN)).as_deref(),
        Some("provider_changed")
    );
    // A file that cannot be used starts nothing either.
    live.managed(json!({"signIn": {"required": true}}));
    let said = offline(&live, OPEN);
    assert_eq!(said["error"]["code"], "managed_invalid", "{said}");
    live.managed(required());
    assert_eq!(why(&offline(&live, OPEN)), None);
}

#[test]
fn a_keychain_that_does_not_answer_is_no_sign_in() {
    let (live, identity) = home();
    live.managed(required());
    identity.mesa(&live, &["sign-in"]);
    live.tool("osascript", "echo 'the Keychain is locked' >&2; exit 1\n");
    assert_eq!(
        why(&identity.mesa(&live, OPEN)).as_deref(),
        Some("keychain")
    );
}

#[test]
fn a_person_can_sign_out_while_the_managed_config_does_not_read() {
    let (live, identity) = home();
    live.managed(required());
    identity.mesa(&live, &["sign-in"]);
    live.managed(json!({"signIn": {"provider": "nobody"}}));
    assert_eq!(
        identity.mesa(&live, OPEN)["error"]["code"],
        "managed_invalid"
    );
    let out = identity.mesa(&live, &["sign-out"]);
    assert_eq!(out["data"]["signedOut"], true, "{out}");
}

#[test]
fn what_is_kept_and_does_not_read_is_no_sign_in() {
    let (live, identity) = home();
    live.managed(required());
    identity.mesa(&live, &["sign-in"]);
    let good = live.read(KEPT);
    for wrong in ["", "{}", "null", "true"] {
        live.write(KEPT, wrong);
        assert_eq!(
            why(&offline(&live, OPEN)).as_deref(),
            Some("nobody"),
            "{wrong}"
        );
    }
    live.write(KEPT, &good);
    assert_eq!(why(&offline(&live, OPEN)), None);
}

#[test]
fn a_mac_without_a_company_is_asked_nothing() {
    let (live, identity) = home();
    // Whoever asks for the sign-in fails.
    live.tool("osascript", "exit 1\n");
    assert_eq!(why(&identity.mesa(&live, OPEN)), None);
    live.managed(json!({"org": {"name": "Larkfield"}}));
    assert_eq!(why(&identity.mesa(&live, OPEN)), None);
    let said = identity.mesa(&live, &["sign-in"]);
    assert_eq!(said["error"]["code"], "usage");
    let status = identity.mesa(&live, &["sign-in", "status"])["data"].clone();
    assert_eq!(
        (&status["provider"], &status["locked"]),
        (&Value::Null, &Value::Null)
    );
    // A provider that is not required is offered, and asked of nobody.
    let mut offered = required();
    offered["signIn"]["required"] = json!(false);
    live.managed(offered);
    assert_eq!(why(&identity.mesa(&live, OPEN)), None);
}

#[test]
fn the_command_server_starts_nothing_either() {
    let (live, _identity) = home();
    live.managed(required());
    let serve = std::process::Command::new(env!("CARGO_BIN_EXE_mesa"))
        .arg("serve")
        .current_dir(&live.cwd)
        .env_clear()
        .envs(live.env())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn();
    let mut serve = serve.unwrap();
    let args = [OPEN, &["--json"]].concat();
    let call = json!({"id": 1, "args": args});
    let mut stdin = serve.stdin.take().unwrap();
    std::io::Write::write_all(&mut stdin, format!("{call}\n").as_bytes()).unwrap();
    let mut line = String::new();
    let mut stdout = std::io::BufReader::new(serve.stdout.take().unwrap());
    std::io::BufRead::read_line(&mut stdout, &mut line).unwrap();
    let reply: Value = serde_json::from_str(&line).unwrap();
    let said: Value = serde_json::from_str(reply["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(why(&said).as_deref(), Some("nobody"));
    drop(stdin);
    assert!(serve.wait().unwrap().success());
}

#[test]
fn only_a_person_signs_in_or_out() {
    let (live, identity) = home();
    live.managed(required());
    identity.mesa(&live, &["sign-in"]);
    let opened = id(&identity.mesa(&live, OPEN));
    for command in ["sign-in", "sign-out"] {
        let (code, message) = bots::refused(&live, &[command], &bots::inside(&opened));
        assert_eq!(code, "usage", "{message}");
    }
    assert!(live.home.join(KEPT).exists());
}
