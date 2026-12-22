//! The app cases of `mesa installs` (tests/cases), each run by tests/common, and what the install
//! count (ADR-0026) sends to a broker on this Mac, as a release would.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::sync::{Arc, Mutex};

use common::{Live, case, http};
use serde_json::{Value, json};

const ID: &str = "3f0c5a52-7d1e-4b8a-9c55-0a1b2c3d4e5f";
const RECORD: &str = ".mesa/install.json";

/// A broker that answers its install routes `status`, and has no release to update to.
struct Broker {
    live: Live,
    base: String,
    heard: Arc<Mutex<Vec<(String, String)>>>,
}

impl Broker {
    fn new(status: u16) -> Broker {
        Broker::with(status, |_| {})
    }

    /// `on_ping` runs with the record's path before a ping is answered.
    fn with(status: u16, on_ping: impl Fn(&std::path::Path) + Send + 'static) -> Broker {
        let live = Live::new();
        let heard: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let (log, record) = (heard.clone(), live.home.join(RECORD));
        let base = http::serve(&live, move |request| {
            let line = request.line.trim_end_matches(" HTTP/1.1").to_owned();
            if !line.contains(" /installs") {
                return Some((404, String::new(), Vec::new()));
            }
            if line.starts_with("POST") {
                assert_eq!(request.header("content-type"), Some("application/json"));
                on_ping(&record);
            }
            let body = String::from_utf8(request.body).unwrap();
            log.lock().unwrap().push((line, body));
            Some((status, String::new(), Vec::new()))
        });
        Broker { live, base, heard }
    }

    fn run(&self, args: &[&str], extra: &[(&str, &str)]) -> Value {
        let base = self.base.as_str();
        let env = [("MESA_BROKER_URL", base), ("MESA_TEST_BASE_URL", base)];
        self.live.json(args, &[&env, extra].concat())["data"].clone()
    }

    fn check(&self) {
        self.run(&["update", "check", "--json"], &RELEASE);
    }

    fn turn(&self, state: &str) -> Value {
        self.run(&["installs", state, "--json"], &RELEASE)
    }

    fn heard(&self) -> Vec<(String, String)> {
        self.heard.lock().unwrap().clone()
    }

    fn record(&self) -> Value {
        serde_json::from_str(&self.live.read(RECORD)).unwrap()
    }

    fn keep(&self, record: Value) {
        self.live.write(RECORD, &record.to_string());
    }
}

const RELEASE: [(&str, &str); 1] = [("MESA_TEST_RELEASE", "1")];

fn version() -> String {
    let table = include_str!("../../mesa-core/commands.json");
    let table: Value = serde_json::from_str(table).unwrap();
    table["version"].as_str().unwrap().to_owned()
}

/// The ping of install `id`: its line and its whole body.
fn ping(id: &str) -> (String, String) {
    let version = version();
    let channel = if version.contains('-') {
        "beta"
    } else {
        "stable"
    };
    let body = format!(r#"{{"id":"{id}","version":"{version}","channel":"{channel}"}}"#);
    ("POST /installs".to_owned(), body)
}

fn erase() -> (String, String) {
    (format!("DELETE /installs/{ID}"), String::new())
}

#[test]
fn the_first_check_makes_the_id_and_the_count_goes_once_a_day() {
    let broker = Broker::new(204);
    broker.check();
    let mut record = broker.record();
    let id = record["id"].as_str().unwrap().to_owned();
    assert_eq!(broker.heard(), [ping(&id)]);
    assert_eq!(record["sent"]["version"], version());
    broker.check();
    assert_eq!(broker.heard().len(), 1);
    record["sent"]["at"] = json!("2026-01-01T10:00:00.000Z");
    broker.keep(record);
    broker.check();
    assert_eq!(broker.heard(), [ping(&id), ping(&id)]);
}

#[test]
fn a_refused_count_never_fails_the_check_and_goes_again_at_the_next() {
    let broker = Broker::new(500);
    broker.check();
    broker.check();
    assert_eq!(broker.heard().len(), 2);
    assert_eq!(broker.record().get("sent"), None);
}

#[test]
fn off_erases_the_install_and_sends_no_more() {
    let broker = Broker::new(204);
    let sent = json!({"at": "2026-01-01T10:00:00.000Z", "version": "0.8.1"});
    broker.keep(json!({"id": ID, "enabled": true, "sent": sent}));
    let off = json!({"id": ID, "enabled": false, "lastSentAt": null, "erased": true});
    assert_eq!(broker.turn("off"), off);
    broker.check();
    assert_eq!(broker.heard(), [erase()]);
    assert_eq!(broker.record(), json!({"id": ID, "enabled": false}));
    broker.turn("on");
    broker.check();
    assert_eq!(broker.heard(), [erase(), ping(ID)]);
}

#[test]
fn an_erase_that_does_not_reach_the_broker_is_said_and_can_be_asked_again() {
    let broker = Broker::new(503);
    broker.keep(json!({"id": ID, "enabled": true}));
    assert_eq!(broker.turn("off")["erased"], false);
    let base = broker.base.as_str();
    let env = [("MESA_BROKER_URL", base), RELEASE[0]];
    let (code, out, _) = broker.live.run(&["installs", "off"], "", &env);
    assert_eq!(code, Some(0));
    assert!(out.contains("The erase didn't reach the broker"), "{out}");
    assert_eq!(broker.heard(), [erase(), erase()]);
    assert_eq!(broker.record()["enabled"], false);
}

#[test]
fn a_record_that_is_off_sends_nothing() {
    let broker = Broker::new(204);
    broker.keep(json!({"id": ID, "enabled": false}));
    broker.check();
    assert_eq!(broker.heard(), []);
    assert_eq!(broker.record(), json!({"id": ID, "enabled": false}));
}

#[test]
fn off_before_any_count_erases_nothing() {
    let broker = Broker::new(204);
    assert_eq!(broker.turn("off").get("erased"), None);
    broker.check();
    assert_eq!(broker.heard(), []);
}

#[test]
fn the_environment_variable_and_a_development_build_send_nothing_and_make_no_id() {
    let broker = Broker::new(204);
    let check = ["update", "check", "--json"];
    broker.run(&check, &[RELEASE[0], ("MESA_NO_INSTALL_PING", "1")]);
    broker.run(&check, &[]);
    assert!(!broker.live.home.join(RECORD).exists());
    broker.keep(json!({"id": ID, "enabled": true}));
    let off = broker.run(&["installs", "off", "--json"], &[]);
    assert_eq!(off.get("erased"), None);
    assert_eq!(broker.heard(), []);
}

#[test]
fn a_count_that_lands_after_off_is_erased_and_stays_off() {
    // 500: the broker may have kept a count whose answer Mesa did not get.
    for status in [204, 500] {
        let off = json!({"id": ID, "enabled": false});
        let text = off.to_string();
        let broker = Broker::with(status, move |record| std::fs::write(record, &text).unwrap());
        broker.keep(json!({"id": ID, "enabled": true}));
        broker.check();
        assert_eq!(broker.heard(), [ping(ID), erase()]);
        assert_eq!(broker.record(), off);
    }
}

#[test]
fn a_damaged_record_sends_nothing_and_off_never_says_it_was_erased() {
    let broker = Broker::new(204);
    broker.keep(json!({"id": "damaged", "enabled": false}));
    broker.check();
    assert_eq!(broker.turn("off").get("erased"), None);
    assert_eq!(broker.heard(), []);
    assert_eq!(broker.record()["enabled"], false);
}

#[test]
fn installs_help() {
    case("installs-help", &["installs", "--help"], 0);
}

#[test]
fn installs_json() {
    case("installs-json", &["installs", "--json"], 0);
}

#[test]
fn installs_off_json() {
    case("installs-off-json", &["installs", "off", "--json"], 0);
}

#[test]
fn installs_on_json() {
    case("installs-on-json", &["installs", "on", "--json"], 0);
}

#[test]
fn installs_text() {
    case("installs-text", &["installs"], 0);
}
