//! What the company turns off of what Mesa sends (ADR-0043), from the CLI, a hook, the scheduler and
//! the processes that live long.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use common::bots::{self, CLAUDE};
use common::slack::Slack;
use common::{Live, http, until};
use serde_json::{Value, json};

const PHONE: &str = "keychain/mesa.default.phone.pairing";
const RELEASE: (&str, &str) = ("MESA_TEST_RELEASE", "1");

/// `args` refused by the company: the key that does it.
fn blocked(live: &Live, args: &[&str], stdin: &str, env: &[(&str, &str)]) -> String {
    let said = live.said(&[args, &["--json"]].concat(), stdin, env);
    assert_eq!(said["error"]["code"], "managed_blocked", "{args:?}: {said}");
    said["error"]["details"]["key"].as_str().unwrap().to_owned()
}

/// Every tool that reaches the network, noting each call that is more than its version.
fn watched(live: &Live) {
    live.local_network();
    for tool in ["curl", "gh", "twg", "gcloud", "brew"] {
        let note = format!(
            "[ \"$1\" = --version ] && {{ echo '1.0.0'; exit 0; }}\necho \"{tool} $*\" >> \"$HOME/net.log\"\nexit 97\n"
        );
        live.tool(tool, &note);
    }
}

fn sent(live: &Live) -> String {
    std::fs::read_to_string(live.home.join("net.log")).unwrap_or_default()
}

/// A server that answers nothing useful, and the line of each request it heard.
fn listening(live: &Live) -> (String, Arc<Mutex<Vec<String>>>) {
    let heard: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = heard.clone();
    let base = http::serve(live, move |request| {
        log.lock().unwrap().push(request.line);
        Some((404, String::new(), Vec::new()))
    });
    (base, heard)
}

/// Everything a company can turn off.
fn all_off() -> Value {
    json!({
        "update": {"check": false}, "installs": false, "feedback": false,
        "decisions": {"models": false}, "phone": {"pairing": false},
        "sharing": {"enabled": false}, "slack": {"enabled": false}, "bots": {"enabled": false},
        "usage": {"polling": {"claude": "off", "codex": "off"}, "limits": {"antigravity": "off"}},
        "logs": {"cloud": false}, "sources": {"allowed": []}, "forges": {"enabled": false},
        "tools": {"install": false}, "headless": {"enabled": false},
        "library": {"enabled": false},
    })
}

#[test]
fn a_command_that_a_switch_turns_off_says_so() {
    let live = Live::new();
    watched(&live);
    live.managed(all_off());
    for (args, key) in [
        (&["update", "check"][..], "update.check"),
        (&["update", "install"], "update.check"),
        (&["update", "revoked"], "update.check"),
        (&["installs", "on"], "installs"),
        (&["feedback", "The lantern is out"], "feedback"),
        (&["phone", "pair"], "phone.pairing"),
        (&["slack", "connect", "--me", "U0OWNER"], "slack.enabled"),
        (&["bots", "create", "scout"], "bots.enabled"),
        (&["logs", "gcp"], "logs.cloud"),
        (&["logs", "login"], "logs.cloud"),
        (&["sources", "connect", "notion"], "sources.allowed"),
        (&["prs"], "forges.enabled"),
        (&["prs", "start", "lantern-cove", "7"], "forges.enabled"),
        (&["doctor", "install", "tmux"], "tools.install"),
        (&["library", "history"], "library.enabled"),
    ] {
        assert_eq!(blocked(&live, args, "", &[]), key, "{args:?}");
    }
    assert_eq!(sent(&live), "");
}

#[test]
fn a_bot_is_refused_before_anything_of_it_is_made() {
    let live = Live::new();
    live.managed(json!({"bots": {"enabled": false}}));
    let before = live.said(&["bots", "list", "--json"], "", &[]);
    for args in [
        &["bots", "create", "scout", "--template", "ci-failures"][..],
        &["bots", "create", "scout", "--goal", "Main stays green"],
    ] {
        assert_eq!(blocked(&live, args, "", &[]), "bots.enabled", "{args:?}");
    }
    assert_eq!(
        live.said(&["bots", "list", "--json"], "", &[])["data"],
        before["data"]
    );
    assert!(!live.home.join("Library/LaunchAgents").exists());
}

#[test]
fn the_install_count_is_off_and_the_updates_go_on() {
    let live = Live::new();
    let (base, heard) = listening(&live);
    let env = [("MESA_TEST_BASE_URL", &*base), RELEASE];
    live.managed(json!({"installs": false}));
    live.json(&["update", "check", "--json"], &env);
    let lines = heard.lock().unwrap().clone();
    assert!(
        !lines.is_empty() && !lines.iter().any(|l| l.contains("/installs")),
        "{lines:?}"
    );
    let status = live.json(&["installs", "--json"], &env);
    assert_eq!(status["data"]["enabled"], false);
    let off = live.json(&["installs", "off", "--json"], &env);
    assert_eq!(off["data"]["enabled"], false);
}

#[test]
fn the_companys_broker_is_the_one_asked_and_the_environments_is_not() {
    let live = Live::new();
    let (base, heard) = listening(&live);
    let env = [
        ("MESA_TEST_BASE_URL", &*base),
        ("MESA_BROKER_URL", "https://broker.gull.example"),
        RELEASE,
    ];
    let asked = |live: &Live| {
        heard.lock().unwrap().clear();
        let _ = std::fs::remove_file(live.home.join(".mesa/install.json"));
        live.json(&["update", "check", "--json"], &env);
        let lines = heard.lock().unwrap().clone();
        lines.into_iter().find(|l| l.contains("/installs")).unwrap()
    };
    assert!(asked(&live).contains("broker.gull.example"));
    live.managed(json!({"broker": {"url": "https://broker.tide.example"}}));
    assert!(asked(&live).contains("broker.tide.example"));
    // Any managed config is enough for the environment not to count.
    live.managed(json!({"org": {"id": "tide"}}));
    assert!(!asked(&live).contains("gull"));

    live.tool("id", "echo 501\n");
    live.json(&["automations", "install", "--json"], &env);
    let plist = live.read("Library/LaunchAgents/com.mesa.automations.default.plist");
    assert!(!plist.contains("MESA_BROKER_URL"), "{plist}");
}

#[test]
fn only_an_allowed_source_is_asked() {
    let live = Live::new();
    watched(&live);
    let connection = json!({"accessToken": "tide-token", "status": "connected",
        "sites": [{"id": "w1", "name": "Tides", "url": "https://www.notion.so"}]});
    let file = "keychain/mesa.default.sources.notion";
    live.write(file, &connection.to_string());
    live.managed(json!({"sources": {"allowed": ["linear"]}}));
    assert_eq!(
        blocked(
            &live,
            &["sources", "browse", "notion", "workspace:w1"],
            "",
            &[]
        ),
        "sources.allowed"
    );
    assert_eq!(
        blocked(&live, &["sources", "connect", "github"], "", &[]),
        "sources.allowed"
    );
    assert_eq!(sent(&live), "");
    let page = [
        "import",
        "https://tides.example/table",
        "--project",
        "lantern-cove",
        "--json",
    ];
    let said = live.said(&page, "", &[]);
    assert!(
        said.to_string().contains("not allowed by your company"),
        "{said}"
    );
    assert_eq!(sent(&live), "");
    live.managed(json!({"sources": {"allowed": ["notion"]}}));
    let browse = ["sources", "browse", "notion", "workspace:w1", "--json"];
    live.said(&browse, "", &[]);
    assert!(sent(&live).starts_with("curl"));
}

/// A phone paired at `broker`: its own key stands for the phone's.
fn paired(live: &Live, broker: &str) {
    let key = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
    let pairing = json!({"broker": broker, "pairingId": "P1", "macToken": "tide", "privateKey": key,
        "publicKey": key, "phoneKey": key, "createdAt": "2026-01-01T10:00:00.000Z",
        "expiresAt": "2026-01-01T10:10:00.000Z", "pairedAt": "2026-01-01T10:01:00.000Z",
        "sentSeq": 0, "takenSeq": 0});
    live.write(PHONE, &pairing.to_string());
}

/// `mesa phone serve`, killed when the case ends.
struct Serves(Child);

impl Drop for Serves {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn the_phones_listener_ends_and_is_not_started_again() {
    let live = Live::new();
    let (base, heard) = listening(&live);
    // A pairing the broker still holds, by an answer that is no refusal.
    paired(&live, &base);
    let child = Command::new(env!("CARGO_BIN_EXE_mesa"))
        .args(["phone", "serve"])
        .current_dir(&live.cwd)
        .env_clear()
        .envs(live.env())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut serves = Serves(child);
    until("the listener", || {
        live.home.join(".mesa/default/phone-listener.json").exists()
    });
    live.managed(json!({"phone": {"pairing": false}}));
    until("the listener's end", || {
        serves.0.try_wait().unwrap().is_some()
    });
    // launchd starts one that failed again.
    assert_eq!(serves.0.wait().unwrap().code(), Some(0));
    paired(&live, &base);
    heard.lock().unwrap().clear();
    let again = live.json(&["phone", "serve", "--json"], &[]);
    assert_eq!(again["data"]["ended"], "managed", "{again}");
    let status = live.json(&["phone", "status", "--json"], &[]);
    assert_eq!(status["data"]["paired"], true);
    assert_eq!(
        status["data"]["refused"],
        "The phone is turned off by your company"
    );
    assert_eq!(
        live.json(&["phone", "push", "--json"], &[])["data"]["status"],
        "off"
    );
    assert!(heard.lock().unwrap().is_empty());

    // One paired at another broker than the company's is not served either.
    live.managed(json!({"broker": {"url": "https://broker.tide.example"}}));
    let other = live.json(&["phone", "serve", "--json"], &[]);
    assert_eq!(other["data"]["ended"], "managed", "{other}");
    let status = live.json(&["phone", "status", "--json"], &[]);
    let refused = status["data"]["refused"].as_str().unwrap();
    assert!(refused.contains("pair your phone again"), "{refused}");
    assert!(heard.lock().unwrap().is_empty());
    live.json(&["phone", "unpair", "--json"], &[]);
    assert!(!live.home.join(PHONE).exists());
}

#[test]
fn slacks_listener_ends_and_its_own_settings_stay_the_persons() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let mut listener = slack.listen(&live);
    live.managed(json!({"slack": {"enabled": false}}));
    assert_eq!(listener.ended(), Some(0), "{}", listener.printed());
    let calls = slack.called("auth.test").len();
    let config = live.json(&["config", "--json"], &[])["data"].clone();
    assert_eq!(config["slack"]["me"], "U0OWNER", "{config}");
    assert!(config["slack"].get("enabled").is_none());
    live.json(&["slack", "status", "--json"], &slack.env());
    let again = live.json(&["slack", "serve", "--json"], &slack.env());
    assert_eq!(again["data"]["ended"], "stopped", "{again}");
    assert_eq!(
        blocked(&live, &["slack", "people"], "", &slack.env()),
        "slack.enabled"
    );
    assert_eq!(slack.called("auth.test").len(), calls);
    live.json(&["slack", "disconnect", "--json"], &slack.env());
}

#[test]
fn a_forced_refresh_reads_no_limits_that_are_off() {
    let live = Live::new();
    watched(&live);
    live.tool("claude", "echo '2.1.400 (Claude Code)'\n");
    for agent in ["codex", "agy"] {
        let body = "[ \"$1\" = --version ] || [ \"$1\" = login ] || echo asked >> \"$HOME/net.log\"\necho '1.2.0'\n";
        live.tool(agent, body);
    }
    let login = json!({"claudeAiOauth": {"accessToken": "tide-token"}});
    live.write(".claude/.credentials.json", &login.to_string());
    live.managed(all_off());
    live.said(&["usage", "limits", "--refresh", "--json"], "", &[]);
    assert_eq!(sent(&live), "");
}

#[test]
fn no_text_goes_to_a_decision_model() {
    let live = Live::new();
    watched(&live);
    let key = json!({"key": "tide-key", "addedAt": "2026-01-01T10:00:00.000Z"});
    live.write("keychain/mesa-default-decisions.typesafe", &key.to_string());
    live.json(&["decisions", "use", "jev", "--json"], &[]);
    let question = json!({"site": "evidence", "claim": "the tide is out", "evidence": "0.4 m"});
    live.session("tidesess", json!({}));
    let evaluate = ["decisions", "evaluate", "--session", "tidesess", "--json"];
    let said = live.said(&evaluate, &question.to_string(), &[]);
    assert!(
        sent(&live).contains("curl"),
        "the case asks no model: {said}"
    );
    std::fs::remove_file(live.home.join("net.log")).unwrap();
    live.managed(json!({"decisions": {"models": false}}));
    let said = live.said(&evaluate, &question.to_string(), &[]);
    assert!(
        said.to_string().contains("turned off by your company"),
        "{said}"
    );
    assert_eq!(sent(&live), "");
}

#[test]
fn bots_and_agents_nobody_asked_for_do_not_run() {
    let live = bots::with_claude();
    bots::scheduled(&live);
    bots::goal(&live);
    bots::done(&live, &["checkins", "scout", "--daily", "on"]);
    live.managed(json!({"bots": {"enabled": false}, "headless": {"enabled": false}}));
    assert_eq!(bots::tick(&live), json!([]));
    assert_eq!(
        blocked(&live, &["bots", "ask", "scout", "hello"], "", &[]),
        "bots.enabled"
    );
    live.session("lanternx", json!({"goal": "Light the lantern"}));
    let named = blocked(&live, &["rename", "lanternx", "--auto"], "", &[]);
    assert_eq!(named, "headless.enabled");
    let started = std::fs::read_dir(&live.home).unwrap().flatten();
    let mut argv = started.filter(|f| f.file_name().to_string_lossy().starts_with("argv-"));
    assert!(argv.next().is_none());
}

#[test]
fn doctor_names_where_everything_goes_and_who_decides() {
    let live = Live::new();
    let rows = |live: &Live| {
        let said = live.said(&["doctor", "--json"], "", &[]);
        said["data"]["egress"].as_array().unwrap().clone()
    };
    let one = |rows: &[Value], what: &str| {
        let found = rows.iter().find(|r| r["what"] == what);
        found
            .unwrap_or_else(|| panic!("no {what} in {rows:?}"))
            .clone()
    };
    let before = rows(&live);
    assert!(before.iter().all(|r| r["managed"] == false), "{before:?}");
    assert_eq!(one(&before, "Slack")["to"], "off");
    assert_ne!(one(&before, "Feedback")["to"], "off");

    live.managed(json!({"broker": {"url": "https://broker.tide.example"}}));
    let feedback = one(&rows(&live), "Feedback");
    assert_eq!(
        feedback,
        json!({"what": "Feedback", "to": "https://broker.tide.example", "managed": true})
    );

    assert_eq!(one(&before, "Your company's audit log")["to"], "off");
    let sink = json!({"url": "https://log.larkfield.example/mesa", "tokenKey": "larkfield-log"});
    live.managed(json!({"audit": {"sink": sink, "profiles": ["default"]}}));
    let log = one(&rows(&live), "Your company's audit log");
    assert_eq!(log["to"], "https://log.larkfield.example/mesa");
    assert_eq!(log["managed"], true);

    let persons = [
        "Git fetch, pull, push and clone",
        "The app's browser",
        "A machine Mesa makes at a cloud",
    ];
    for managed in [all_off(), json!({"instals": false})] {
        live.managed(managed);
        // None of them names a place for the log.
        let all = rows(&live).into_iter();
        for row in all.filter(|r| r["what"] != "Your company's audit log") {
            let theirs = persons.iter().any(|what| row["what"] == *what);
            assert_eq!(
                (row["to"] == "off", row["managed"] == true),
                (!theirs, !theirs),
                "{row}"
            );
        }
    }
}

#[test]
fn with_everything_off_a_full_run_sends_nothing() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    paired(&live, "https://broker.gull.example");
    bots::scout(&live);
    bots::scheduled(&live);
    bots::goal(&live);
    bots::done(&live, &["checkins", "scout", "--daily", "on"]);
    watched(&live);
    live.tool("claude", CLAUDE);
    live.managed(all_off());
    let env = [RELEASE];
    let open = ["open", "lantern-cove", "--goal", "Read the tide.", "--json"];
    let id = bots::opened(&live.json(&open, &env)["data"]);
    bots::started(&live, &id);
    bots::hook(&live, &id, "UserPromptSubmit");
    bots::hook(&live, &id, "Stop");
    for args in [
        &["update", "check"][..],
        &["installs"],
        &["automations", "tick"],
        &["notifications", "deliver"],
        &["pr-events"],
        &["phone", "serve"],
        &["phone", "push"],
        &["slack", "serve"],
        &["sources", "list"],
        &["usage", "limits", "--refresh"],
        &["sessions"],
        &["doctor"],
    ] {
        live.said(&[args, &["--json"]].concat(), "", &env);
    }
    assert_eq!(sent(&live), "");
    // The same tools hear the same commands once nothing is off.
    live.managed(json!({"org": {"id": "tide"}}));
    live.said(&["update", "check", "--json"], "", &env);
    live.said(&["pr-events", "--json"], "", &env);
    assert!(sent(&live).contains("curl "), "{}", sent(&live));
    live.json(&["stop", &id, "--json"], &env);
}

#[test]
fn the_managed_channel_holds_beside_a_profile_that_does_not_read() {
    let live = Live::new();
    let channel = |live: &Live| live.json(&["update", "channel", "--json"], &[])["data"].clone();
    live.write(".mesa/default/config.yaml", "vault: [\n");
    let own = channel(&live)["channel"].clone();
    let theirs = if own == "beta" { "stable" } else { "beta" };
    live.managed(json!({"update": {"channel": theirs}}));
    assert_eq!(channel(&live)["channel"], theirs);
}

#[test]
fn who_someone_is_goes_to_no_service_of_mesas() {
    let live = Live::new();
    let heard: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = heard.clone();
    let base = http::serve(&live, move |request| {
        let body = String::from_utf8_lossy(&request.body).into_owned();
        let whole = format!("{}\n{:?}\n{body}", request.line, request.headers);
        log.lock().unwrap().push(whole);
        Some((204, String::new(), Vec::new()))
    });
    let env = [("MESA_TEST_BASE_URL", &*base), RELEASE];
    let org = json!({"id": "larkfield", "name": "Larkfield", "person": "ada@larkfield.example"});
    let audit = json!({"sink": {"dir": live.root}, "profiles": ["default"], "mac": "LANTERN-07"});
    live.managed(json!({"org": org, "audit": audit}));
    // Records that name them are there.
    live.json(
        &[
            "vault", "save", "note", "--title", "Tides", "--text", "High", "--json",
        ],
        &[],
    );
    live.said(&["update", "check", "--json"], "", &env);
    live.json(&["feedback", "The lantern is out", "--json"], &env);
    live.said(&["phone", "pair", "--json"], "", &env);
    live.said(&["sources", "connect", "notion", "--json"], "", &env);
    let heard = heard.lock().unwrap().clone();
    for place in ["/installs", "/feedback", "releases"] {
        assert!(
            heard.iter().any(|r| r.contains(place)),
            "{place}: {heard:?}"
        );
    }
    for request in &heard {
        for word in ["arkfield", "ada@", "LANTERN-07", "mac-"] {
            assert!(!request.contains(word), "{word}: {request}");
        }
    }
}
