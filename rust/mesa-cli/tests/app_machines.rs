//! The app cases of a machine (ADR-0048): `mesa machines` and `mesa --machine <name>`, over a fake
//! `ssh` that runs this same binary in another invented home through a shell, as sshd would, or
//! refuses, drops or hands back.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use common::audit::{export, lines, text_in};
use common::bots::{argv, opened, with_claude};
use common::{Live, until};
use serde_json::{Value, json};

/// This Mac and the machine `tide`, which the Mac knows.
struct Two {
    mac: Live,
    there: Live,
}

impl Two {
    fn new() -> Two {
        Two::with(Live::new())
    }

    fn with(mut there: Live) -> Two {
        there.system = "linux";
        let two = Two {
            mac: Live::new(),
            there,
        };
        let mesa = env!("CARGO_BIN_EXE_mesa");
        two.there.tool("mesa", &format!("exec {mesa} \"$@\"\n"));
        let env: String = two
            .there
            .env()
            .iter()
            .map(|(key, value)| format!(" {key}='{}'", value.to_string_lossy()))
            .collect();
        two.mac.tool(
            "ssh",
            &format!(
                r#"printf '%s\n' "$*" >> "$HOME/ssh.log"
mode=$(cat "$HOME/ssh.mode" 2>/dev/null)
hello='{{"id":0,"code":0,"stdout":"{{\\"ok\\":true,\\"data\\":\\"0.0.1\\"}}","stderr":""}}'
for last; do :; done
case "$mode" in
  refuse) echo 'ssh: connect to host tide-pool port 22: Connection refused' >&2; exit 255 ;;
  host) echo 'Host key verification failed.' >&2; exit 255 ;;
  no-mesa) echo 'bash: line 1: mesa: command not found' >&2; exit 127 ;;
  old) read -r l; echo "$hello"; cat >/dev/null; exit 0 ;;
  drop) read -r l; echo "$hello"; read -r l; echo "$l" >> "$HOME/sent.log"; exit 255 ;;
  back) rm "$HOME/ssh.mode"; read -r l; echo "$hello"; read -r l; echo '{{"id":1,"here":true,"code":0,"stdout":"","stderr":""}}'; cat >/dev/null; exit 0 ;;
esac
cd "{}" && exec /usr/bin/env -i{env} /bin/sh -c "$last"
"#,
                two.there.cwd.display()
            ),
        );
        two.mac.json(
            &["machines", "add", "tide-pool", "--name", "tide", "--json"],
            &[],
        );
        two
    }

    fn mode(&self, mode: &str) {
        self.mac.write("ssh.mode", mode);
    }
}

#[test]
fn a_machine_is_a_name_an_alias_and_a_profile() {
    let live = Live::new();
    live.write(
        ".ssh/config",
        "Host tide-pool\n  HostName tide.example\nHost *\n",
    );
    let before = live.read(".ssh/config");
    let hosts = live.json(&["machines", "hosts", "--json"], &[]);
    assert_eq!(hosts["data"], json!(["tide-pool"]));
    let add = [
        "machines",
        "add",
        "tide-pool",
        "--machine-profile",
        "shore",
        "--json",
    ];
    let tide = json!({"name": "tide-pool", "alias": "tide-pool", "profile": "shore"});
    assert_eq!(live.json(&add, &[])["data"], tide);
    assert_eq!(live.said(&add, "", &[])["error"]["code"], "usage");
    let list = live.json(&["machines", "--json"], &[]);
    assert_eq!(list["data"]["machines"], json!([tide]));
    assert!(list["data"].get("companyRules").is_none(), "{list}");
    let kept = live.read(".mesa/.machines.json");
    assert!(!kept.contains("tide.example"), "{kept}");
    let remove = ["machines", "remove", "tide-pool", "--json"];
    assert_eq!(live.json(&remove, &[])["data"], tide);
    assert_eq!(live.said(&remove, "", &[])["error"]["code"], "not_found");
    assert_eq!(live.read(".ssh/config"), before);
    export(&live, "default");
    let events = lines(&text_in(&live.root.join("out")));
    let told: Vec<(&str, &str)> = events
        .iter()
        .filter_map(|e| Some((e["action"].as_str()?, e["target"].as_str()?)))
        .filter(|(action, _)| action.starts_with("machine."))
        .collect();
    let both = [
        ("machine.added", "tide-pool"),
        ("machine.removed", "tide-pool"),
    ];
    assert_eq!(told, both);
}

#[test]
fn an_alias_ssh_or_a_shell_would_read_is_refused_also_from_the_file() {
    let two = Two::new();
    for alias in [
        "-oProxyCommand=touch x",
        "-p",
        "a b",
        "a;id",
        "$(id)",
        "me@host",
        "",
    ] {
        let said = two
            .mac
            .said(&["machines", "add", "--json", "--", alias], "", &[]);
        assert_eq!(said["error"]["code"], "usage", "{alias}: {said}");
    }
    let _ = std::fs::remove_file(two.mac.home.join("ssh.log"));
    two.mac.write(
        ".mesa/.machines.json",
        r#"[{"name":"tide","alias":"-oProxyCommand=touch x","profile":"default"}]"#,
    );
    let said = two
        .mac
        .said(&["--machine", "tide", "sessions", "--json"], "", &[]);
    assert_eq!(said["error"]["code"], "invalid_config");
    assert!(!two.mac.home.join("ssh.log").exists(), "ssh was started");
}

#[test]
fn a_command_runs_there_and_no_text_of_it_is_on_an_ssh_command_line() {
    let two = Two::with(with_claude());
    let mark = two.mac.root.join("touched");
    let goal = format!("two words; touch {}", mark.display());
    let open = ["open", "lantern-cove", "--goal", goal.as_str(), "--json"];
    let there = [&["--machine", "tide"][..], &open].concat();
    let id = opened(&two.mac.json(&there, &[])["data"]);
    let given = argv(&two.there, &id);
    assert!(format!("{given:?}").contains(&goal), "{given:?}");
    let read = ["--machine", "tide", "goal", &id, "--json"];
    assert!(two.mac.json(&read, &[]).to_string().contains(&goal));
    assert!(!mark.exists(), "the goal ran");
    let here = two.mac.said(&["goal", &id, "--json"], "", &[]);
    assert_eq!(here["error"]["code"], "not_found");
    let log = two.mac.read("ssh.log");
    for line in log.lines() {
        assert!(
            line.starts_with("-T ") && line.ends_with(" -- tide-pool mesa --profile default serve"),
            "{line}"
        );
    }
    // A goal that only looks like the flag is this Mac's.
    two.mac.session("ef56ab78", json!({}));
    let local = ["rename", "--json", "ef56ab78", "--", "--machine tide"];
    two.mac.json(&local, &[]);
    let kept = two.mac.read(".mesa/default/sessions/ef56ab78.json");
    assert!(kept.contains("--machine tide"), "{kept}");
}

#[test]
fn what_is_piped_in_reaches_the_command_there() {
    let two = Two::new();
    let context = r#"{"question":"?"}"#;
    let args = ["decisions", "evaluate", "--json"];
    let there = two.there.said(&args, context, &[]);
    let from_here = [&["--machine", "tide"][..], &args].concat();
    assert_eq!(two.mac.said(&from_here, context, &[]), there);
}

#[test]
fn a_call_for_a_machine_never_runs_on_the_mac() {
    let two = Two::new();
    two.mac.session("ab12cd34", json!({}));
    let record = ".mesa/default/sessions/ab12cd34.json";
    let before = two.mac.read(record);
    let set = [
        "--machine",
        "tide",
        "rename",
        "ab12cd34",
        "of the machine",
        "--json",
    ];
    for (mode, code) in [
        ("refuse", "machine_away"),
        ("host", "machine_away"),
        ("no-mesa", "machine_no_mesa"),
        ("drop", "machine_lost"),
    ] {
        two.mode(mode);
        let (status, out, _) = two.mac.run(&set, "", &[]);
        let said: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            (status, &said["error"]["code"]),
            (Some(1), &json!(code)),
            "{mode}"
        );
    }
    // One that may have run is sent once.
    assert_eq!(two.mac.read("sent.log").lines().count(), 1);
    let unknown = ["--machine", "gull", "rename", "ab12cd34", "x", "--json"];
    assert_eq!(
        two.mac.said(&unknown, "", &[])["error"]["code"],
        "not_found"
    );
    let last = ["rename", "ab12cd34", "x", "--json", "--machine"];
    assert_eq!(two.mac.said(&last, "", &[])["error"]["code"], "usage");
    assert_eq!(two.mac.read(record), before);
}

#[test]
fn a_call_handed_back_unrun_is_sent_again() {
    let two = Two::new();
    two.there.session("ab12cd34", json!({}));
    two.mode("back");
    let name = [
        "--machine",
        "tide",
        "rename",
        "ab12cd34",
        "reef chart",
        "--json",
    ];
    two.mac.json(&name, &[]);
    let kept = two.there.read(".mesa/default/sessions/ab12cd34.json");
    assert!(kept.contains("reef chart"), "{kept}");
}

#[test]
fn a_test_says_which_step_failed() {
    let two = Two::new();
    let test = || two.mac.json(&["machines", "test", "tide", "--json"], &[])["data"].clone();
    let good = test();
    assert_eq!(
        (&good["ok"], &good["step"]),
        (&json!(true), &Value::Null),
        "{good}"
    );
    for (mode, step, words) in [
        ("refuse", "ssh", "SSH does not answer"),
        ("host", "host", "run ssh tide-pool once"),
        ("no-mesa", "mesa", "/usr/local/bin/mesa"),
        ("old", "version", "Versions differ"),
    ] {
        two.mode(mode);
        let said = test();
        assert_eq!(
            (&said["ok"], &said["step"]),
            (&json!(false), &json!(step)),
            "{said}"
        );
        assert!(said["message"].as_str().unwrap().contains(words), "{said}");
    }
}

#[test]
fn a_terminal_there_is_an_ssh_with_each_word_quoted() {
    let two = Two::new();
    let window = two.there.window("cat");
    let tmux = json!({"socket": "mesa-default", "session": "mesa", "window": window});
    two.there.session("ab12cd34", json!({"tmux": tmux}));
    let args = [
        "--machine",
        "tide",
        "attach",
        "ab12cd34",
        "--print",
        "--json",
    ];
    let said = two.mac.json(&args, &[]);
    let argv: Vec<&str> = said["data"]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect();
    assert!(argv[0].ends_with("/ssh"), "{argv:?}");
    assert_eq!((argv[1], argv[argv.len() - 2]), ("-tt", "tide-pool"));
    let line = argv.last().unwrap();
    assert!(
        line.starts_with("exec 'tmux' '-u' '-L' 'mesa-default'"),
        "{line}"
    );
    assert!(line.contains(" ';' 'select-window' "), "{line}");
}

#[test]
fn a_company_mac_says_its_rules_stop_here() {
    let two = Two::new();
    two.mac
        .managed(json!({"org": {"name": "Lantern Cove"}, "agents": {"allowed": ["codex"]}}));
    let (_, text, _) = two.mac.run(&["machines", "add", "north-pier"], "", &[]);
    assert!(
        text.contains(
            "Lantern Cove's rules do not apply on this machine. They hold on your Mac only."
        ),
        "{text}"
    );
    let list = two.mac.json(&["machines", "--json"], &[])["data"].clone();
    assert_eq!(list["company"], "Lantern Cove");
    for machine in list["machines"].as_array().unwrap() {
        assert_eq!(machine["companyRules"], "not_applied");
    }
    let test = two.mac.json(&["machines", "test", "tide", "--json"], &[]);
    assert_eq!(test["data"]["companyRules"], "not_applied");
    let doctor = two.mac.check(&[], "managed").unwrap();
    let hint = doctor["hint"].as_str().unwrap();
    assert!(
        hint.contains("company rules: not applied on tide"),
        "{doctor}"
    );
    // While the file is broken none is added, and one added before still opens.
    two.mac.managed(json!({"nothing": true}));
    let refused = two
        .mac
        .said(&["machines", "add", "gull", "--json"], "", &[]);
    assert_eq!(refused["error"]["code"], "managed_invalid");
    let list = two.mac.json(&["machines", "--json"], &[]);
    assert_eq!(list["data"]["companyRules"], "not_applied");
    two.mac
        .json(&["--machine", "tide", "sessions", "--json"], &[]);
    let terminal = ["machines", "terminal", "tide", "--", "echo", "two  words"];
    assert_eq!(two.mac.run(&terminal, "", &[]).1, "two  words\n");
}

/// The stream the app keeps: events, a chat followed and a call at once.
#[test]
fn one_stream_carries_events_and_a_followed_chat() {
    let two = Two::new();
    two.there.session("ab12cd34", json!({}));
    let mut serve = Command::new(env!("CARGO_BIN_EXE_mesa"))
        .args(["--machine", "tide", "serve"])
        .current_dir(&two.mac.cwd)
        .env_clear()
        .envs(two.mac.env())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = serve.stdin.take().unwrap();
    let mut lines = BufReader::new(serve.stdout.take().unwrap()).lines();
    let mut next =
        move || -> Value { serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap() };
    writeln!(stdin, r#"{{"id":1,"events":true}}"#).unwrap();
    assert_eq!(next()["id"], 1);
    two.there
        .write(".mesa/default/sessions/events/ab12cd34.jsonl", "{}\n");
    assert_eq!(next(), json!({"event": "sessions"}));
    writeln!(
        stdin,
        r#"{{"id":2,"args":["stop","ab12cd34"],"follow":true}}"#
    )
    .unwrap();
    let refused = next();
    assert_eq!((&refused["id"], &refused["code"]), (&json!(2), &json!(2)));
    writeln!(
        stdin,
        r#"{{"id":3,"args":["chat","--follow","--","zzzz9999"],"follow":true}}"#
    )
    .unwrap();
    let mut said = next();
    while said["id"] != 3 || said.get("line").is_some() {
        said = next();
    }
    assert_ne!(said["code"], 0, "{said}");
    drop(stdin);
    until("end of serve", || serve.try_wait().unwrap().is_some());
}
