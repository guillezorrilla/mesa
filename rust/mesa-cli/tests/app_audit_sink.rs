//! The app cases of the company's sink (`audit.sink`): what the scheduler sends, from which profile,
//! and what it says when it cannot.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use common::audit::{actions, holds_nothing_private, lines, profile, receipt, records, text_in};
use common::{Live, http};
use serde_json::{Value, json};

const SENT: &str = ".mesa/work/audit/sink/state.json";
const TOKEN: &str = "tide-token-0123456789";

/// A Mac with the profiles work and default over one vault, each with the same project's records,
/// both schedulers on.
fn two_profiles() -> Live {
    let live = Live::new();
    live.local_network();
    profile(&live, "work");
    records(&live, "work", 'w');
    records(&live, "default", 'p');
    for profile in ["work", "default"] {
        let ledger = json!({"installed": true, "observations": {}, "runs": []});
        live.write(
            &format!(".mesa/{profile}/automation-state.yaml"),
            &ledger.to_string(),
        );
    }
    live
}

/// The managed config with `sink` for the profile work, and `more` beside it in `audit`.
fn collected(live: &Live, sink: Value, more: Value) {
    let mut audit = json!({"sink": sink, "profiles": ["work"], "mac": "LANTERN-07"});
    for (key, value) in more.as_object().unwrap() {
        audit[key] = value.clone();
    }
    let org = json!({"id": "larkfield", "name": "Larkfield", "person": "ada@larkfield.example"});
    live.managed(json!({"org": org, "audit": audit}));
}

fn folder(live: &Live) -> Value {
    let dir = live.root.join("collected");
    std::fs::create_dir_all(&dir).unwrap();
    json!({"dir": dir})
}

fn got(live: &Live) -> String {
    text_in(&live.root.join("collected"))
}

/// One look of every profile's scheduler, an hour after the last.
fn tick(live: &Live, env: &[(&str, &str)]) {
    if let Ok(text) = std::fs::read_to_string(live.home.join(SENT)) {
        let mut state: Value = serde_json::from_str(&text).unwrap();
        state["next"] = json!(0);
        live.write(SENT, &state.to_string());
    }
    for profile in ["work", "default"] {
        live.json(
            &["--profile", profile, "automations", "tick", "--json"],
            env,
        );
    }
}

fn status(live: &Live, profile: &str) -> Value {
    live.json(&["--profile", profile, "audit", "status", "--json"], &[])["data"].clone()
}

fn managed_check(live: &Live, profile: &str) -> Value {
    let said = live.said(&["--profile", profile, "doctor", "--json"], "", &[]);
    let checks = said["data"]["checks"]
        .as_array()
        .unwrap_or_else(|| panic!("{said}"))
        .clone();
    checks.into_iter().find(|c| c["name"] == "managed").unwrap()
}

/// None of the personal profile's records, nor a word that no line may hold.
fn only_work(text: &str) {
    holds_nothing_private(text);
    for line in lines(text) {
        assert_eq!(line["profile"], "work", "{line}");
    }
    for id in [
        "pb12cd34",
        "01KDXB000000000000000000P1",
        "01KDXB000000000000000000P2",
    ] {
        assert!(!text.contains(id), "{text}");
    }
}

#[test]
fn a_folder_gets_the_listed_profiles_records_and_never_a_personal_one() {
    let live = two_profiles();
    // The personal profile holds a project of the same name, which the company lists.
    collected(&live, folder(&live), json!({"projects": ["lantern-cove"]}));
    // Not of a listed project, and of none.
    receipt(
        &live,
        "01KDXB00000000000000000007",
        "work",
        "kind: share\nproject: gull-point\ncommand: mesa share\n",
    );
    receipt(
        &live,
        "01KDXB00000000000000000008",
        "work",
        "kind: share\ncommand: mesa share\n",
    );
    assert!(status(&live, "work")["pending"].as_u64().unwrap() > 0);
    tick(&live, &[]);
    let text = got(&live);
    only_work(&text);
    let all = lines(&text);
    assert_eq!(
        actions(&all),
        [
            "config.read",
            "log.started",
            "receipt.decision",
            "receipt.guardrail",
            "session.ended",
            "session.started",
            "usage.read"
        ]
    );
    assert!(all.iter().all(|l| l["org"] == "larkfield"
        && l["person"] == "ada@larkfield.example"
        && l["mac"] == "LANTERN-07"));
    let told = status(&live, "work");
    assert_eq!(told["sink"]["kind"], "folder");
    assert_eq!(
        (&told["managed"], &told["pending"], &told["lastError"]),
        (&json!(true), &json!(0), &Value::Null)
    );
    assert!(told["lastSent"].is_string());
    let personal = status(&live, "default");
    assert_eq!(
        (&personal["sends"], &personal["pending"]),
        (&json!(false), &json!(0))
    );
    // The next hour sends what is new, in the same log.
    receipt(
        &live,
        "01KDXB00000000000000000009",
        "work",
        "kind: share\nproject: lantern-cove\ncommand: mesa share\n",
    );
    tick(&live, &[]);
    assert_eq!(lines(&got(&live)).len(), all.len() + 1);
    // Within the hour nothing is looked at.
    receipt(
        &live,
        "01KDXB0000000000000000000A",
        "work",
        "kind: share\nproject: lantern-cove\ncommand: mesa share\n",
    );
    live.json(&["--profile", "work", "automations", "tick", "--json"], &[]);
    assert_eq!(lines(&got(&live)).len(), all.len() + 1);
}

#[test]
fn an_export_by_hand_makes_the_sink_skip_nothing() {
    let live = two_profiles();
    collected(&live, folder(&live), json!({}));
    let out = live.root.join("out");
    live.json(
        &[
            "--profile",
            "work",
            "audit",
            "export",
            "--to",
            out.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    let by_hand = lines(&text_in(&out)).len();
    tick(&live, &[]);
    only_work(&got(&live));
    // And that the rules came, which the scheduler saw first.
    let sent = lines(&got(&live)).len();
    assert_eq!(sent, by_hand + 1);
    // Nor does another place, which starts a log that names the one before; a new place gets no old line.
    let other = live.root.join("other");
    std::fs::create_dir_all(&other).unwrap();
    collected(&live, json!({"dir": other}), json!({}));
    tick(&live, &[]);
    let moved = lines(&text_in(&other));
    // It, and that the rules changed.
    assert_eq!(moved.len(), 2);
    assert_eq!(moved[0]["reason"], "place_changed");
    assert_eq!(moved[0]["data"]["before"]["seq"], sent);
}

/// A server that answers each request with the next of `answers`, then 200, and what it was sent.
type Heard = Arc<Mutex<Vec<(String, String, String)>>>;
fn server(live: &Live, answers: &[Option<u16>]) -> (String, Heard) {
    let heard = Heard::default();
    let log = heard.clone();
    let answers = Mutex::new(answers.iter().copied().rev().collect::<Vec<_>>());
    let base = http::serve(live, move |request| {
        let header = |name: &str| request.header(name).unwrap_or_default().to_owned();
        assert_eq!(header("content-encoding"), "gzip");
        let entry = (
            header("authorization"),
            header("idempotency-key"),
            unpacked(&request.body),
        );
        log.lock().unwrap().push(entry);
        let answer = answers.lock().unwrap().pop().unwrap_or(Some(200));
        answer.map(|status| (status, String::new(), Vec::new()))
    });
    (base, heard)
}

fn unpacked(body: &[u8]) -> String {
    let mut gunzip = Command::new("/usr/bin/gunzip")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    gunzip.stdin.take().unwrap().write_all(body).unwrap();
    String::from_utf8(gunzip.wait_with_output().unwrap().stdout).unwrap()
}

fn https() -> Value {
    json!({"url": "https://log.larkfield.example/mesa", "tokenKey": "larkfield-log"})
}

#[test]
fn a_server_gets_each_line_once_however_often_it_fails() {
    let live = two_profiles();
    let (base, heard) = server(&live, &[Some(500), None, Some(302), Some(401)]);
    let env = [("MESA_TEST_BASE_URL", &*base)];
    collected(&live, https(), json!({}));
    // Nobody gave the token yet.
    tick(&live, &env);
    assert!(
        status(&live, "work")["lastError"]
            .as_str()
            .unwrap()
            .contains("larkfield-log")
    );
    assert!(heard.lock().unwrap().is_empty());
    let kept = live.said(&["--profile", "work", "audit", "key", "--json"], TOKEN, &[]);
    assert_eq!(kept["data"], json!({"kept": "larkfield-log"}));
    assert_eq!(live.read("keychain/mesa.audit.larkfield-log"), TOKEN);
    for failure in ["500", "did not answer", "302", "401"] {
        tick(&live, &env);
        let told = status(&live, "work");
        assert!(
            told["lastError"].as_str().unwrap().contains(failure),
            "{told}"
        );
        assert!(
            told["pending"].as_u64().unwrap() > 0 && told["lastSent"].is_null(),
            "{told}"
        );
    }
    tick(&live, &env);
    assert_eq!(status(&live, "work")["lastError"], Value::Null);
    // That it failed and works again is in the log too.
    tick(&live, &env);
    let requests = heard.lock().unwrap().clone();
    assert!(
        requests
            .iter()
            .all(|(token, _, _)| *token == format!("Bearer {TOKEN}"))
    );
    // The same bytes under the same key each time, until they were taken.
    let (tried, taken) = requests.split_at(4);
    assert!(tried.iter().all(|r| *r == taken[0]), "{requests:?}");
    let text: String = taken.iter().map(|(_, _, text)| text.as_str()).collect();
    only_work(&text);
    assert!(!text.contains(TOKEN));
    let all = lines(&text);
    let mut ids: Vec<&str> = all.iter().map(|l| l["id"].as_str().unwrap()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), all.len());
    // It says it is new, though its first try found no token.
    assert_eq!(all[0]["action"], "log.started");
    let failing = all.iter().find(|l| l["action"] == "log.failing").unwrap();
    assert_eq!(failing["reason"], "no_token");
    assert!(actions(&all).contains(&"log.caught_up"));
    let backed_off: Value = serde_json::from_str(&live.read(SENT)).unwrap();
    assert_eq!(backed_off["failures"], 0);
}

#[test]
fn nothing_is_sent_while_the_file_is_broken_and_what_waits_goes_once_it_is_mended() {
    let live = two_profiles();
    let sink = folder(&live);
    for broken in [
        json!({"audit": {"sink": sink}}),
        json!({"audit": {"sink": {"url": "http://log.larkfield.example", "tokenKey": "k"}, "profiles": ["work"]}}),
    ] {
        live.managed(broken);
        let said = live.said(
            &["--profile", "work", "automations", "tick", "--json"],
            "",
            &[],
        );
        assert_eq!(said["error"]["code"], "managed_invalid", "{said}");
        assert_eq!(got(&live), "");
        let told = status(&live, "work");
        assert!(
            told["lastError"]
                .as_str()
                .unwrap()
                .contains("managed config"),
            "{told}"
        );
    }
    collected(&live, sink, json!({}));
    tick(&live, &[]);
    only_work(&got(&live));
    assert!(lines(&got(&live)).len() > 4);
}

#[test]
fn a_mac_without_a_listed_profile_sends_nothing_and_says_so() {
    let live = two_profiles();
    collected(&live, folder(&live), json!({"profiles": ["office"]}));
    tick(&live, &[]);
    assert_eq!(got(&live), "");
    assert_eq!(status(&live, "work")["profileHere"], false);
    let hint = managed_check(&live, "work")["hint"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        hint.contains("the audit sink is for the profile office, and this Mac has none"),
        "{hint}"
    );
}

#[test]
fn a_folder_that_is_not_there_is_not_made() {
    let live = two_profiles();
    let away = live.root.join("share");
    collected(&live, json!({"dir": away}), json!({}));
    tick(&live, &[]);
    assert!(!away.exists());
    let hint = managed_check(&live, "work")["hint"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        hint.contains("records have waited more than a day: the folder"),
        "{hint}"
    );
}

#[test]
fn the_scheduler_of_a_listed_profile_stays() {
    let live = two_profiles();
    collected(&live, folder(&live), json!({}));
    let said = live.said(
        &["--profile", "work", "automations", "uninstall", "--json"],
        "",
        &[],
    );
    assert_eq!(said["error"]["code"], "managed_blocked", "{said}");
    assert_eq!(said["error"]["details"]["key"], "audit.sink");
    let own = live.said(
        &["--profile", "default", "automations", "uninstall", "--json"],
        "",
        &[],
    );
    assert_ne!(own["error"]["code"], "managed_blocked", "{own}");
    // Without it the doctor says that nothing goes.
    live.write(
        ".mesa/work/automation-state.yaml",
        "{installed: false, observations: {}, runs: []}",
    );
    let hint = managed_check(&live, "work")["hint"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(hint.contains("mesa automations install"), "{hint}");
}

/// Of each request its line, who sent it and its body.
type Requests = Arc<Mutex<Vec<(String, String, Vec<u8>)>>>;

/// The lines of `body` as `kind` wraps them.
fn unwrapped(kind: &str, body: &str) -> String {
    let read = serde_json::Deserializer::from_str(body).into_iter::<Value>();
    let all: Vec<Value> = read.map(Result::unwrap).collect();
    let (each, key) = match kind {
        "splunk" => (all, "event"),
        _ => (all[0].as_array().unwrap().clone(), "message"),
    };
    let lines: Vec<&str> = each.iter().map(|e| e[key].as_str().unwrap()).collect();
    lines.join("\n") + "\n"
}

#[test]
fn splunk_and_datadog_get_whole_lines_in_their_own_form() {
    for (kind, host, path) in [
        (
            "splunk",
            "https://hec.larkfield.example:8088",
            "/services/collector/event",
        ),
        (
            "datadog",
            "https://http-intake.logs.datadoghq.eu",
            "/api/v2/logs",
        ),
    ] {
        let live = two_profiles();
        let heard = Requests::default();
        let log = heard.clone();
        let base = http::serve(&live, move |r| {
            let header = |name: &str| r.header(name).unwrap_or_default().to_owned();
            let who = format!(
                "{}|{}|{}",
                header("authorization"),
                header("dd-api-key"),
                header("content-encoding")
            );
            if kind == "splunk" {
                assert_eq!(header("x-splunk-request-channel").len(), 36);
            }
            log.lock()
                .unwrap()
                .push((r.line.clone(), who, r.body.clone()));
            Some((202, String::new(), Vec::new()))
        });
        collected(
            &live,
            json!({"kind": kind, "url": host, "tokenKey": "larkfield-log"}),
            json!({}),
        );
        live.said(&["--profile", "work", "audit", "key", "--json"], TOKEN, &[]);
        tick(&live, &[("MESA_TEST_BASE_URL", &base)]);
        let told = status(&live, "work");
        assert_eq!(
            (&told["sink"]["kind"], &told["pending"], &told["lastError"]),
            (&json!(kind), &json!(0), &Value::Null),
            "{told}"
        );
        let heard = heard.lock().unwrap().clone();
        assert_eq!(heard.len(), 1);
        let (line, who, body) = &heard[0];
        assert!(line.starts_with("POST ") && line.contains(path), "{line}");
        let text = match kind {
            "splunk" => {
                assert_eq!(*who, format!("Splunk {TOKEN}||"));
                String::from_utf8(body.clone()).unwrap()
            }
            _ => {
                assert_eq!(*who, format!("|{TOKEN}|gzip"));
                unpacked(body)
            }
        };
        only_work(&unwrapped(kind, &text));
        assert!(!text.contains(TOKEN));
    }
}

#[test]
fn a_bucket_gets_each_batch_as_a_file_of_the_log() {
    use common::bucket::{ACCESS, HOST, S3, SECRET};
    let live = two_profiles();
    let s3 = S3::new(&live);
    let bucket = json!({"kind": "s3", "endpoint": format!("https://{HOST}"), "bucket": "lantern", "region": "eu-west-1", "prefix": "mesa-log/"});
    collected(&live, bucket, json!({}));
    let env = s3.env();
    tick(&live, &env);
    assert!(
        status(&live, "work")["lastError"]
            .as_str()
            .unwrap()
            .contains("mesa audit key")
    );
    let kept = live.said(
        &["--profile", "work", "audit", "key", "--json"],
        &format!("{ACCESS}\n{SECRET}\n"),
        &[],
    );
    assert_eq!(kept["ok"], true, "{kept}");
    tick(&live, &env);
    receipt(
        &live,
        "01KDXB00000000000000000009",
        "work",
        "kind: share\ncommand: mesa share\n",
    );
    tick(&live, &env);
    assert_eq!(status(&live, "work")["lastError"], Value::Null);
    let objects = s3.state.lock().unwrap().objects.clone();
    assert!(objects.len() >= 2, "{:?}", objects.keys());
    assert!(
        objects
            .keys()
            .all(|k| k.starts_with("lantern/mesa-log/LANTERN-07-") && k.ends_with(".jsonl")),
        "{:?}",
        objects.keys()
    );
    let text: String = objects
        .values()
        .map(|b| String::from_utf8(b.clone()).unwrap())
        .collect();
    only_work(&text);
    // What is taken down from the bucket verifies as a folder does.
    for (name, bytes) in &objects {
        live.write(&format!("down/{name}"), std::str::from_utf8(bytes).unwrap());
    }
    let down = live.home.join("down");
    assert_eq!(
        live.json(&["audit", "verify", down.to_str().unwrap(), "--json"], &[])["data"]["intact"],
        true
    );
}
