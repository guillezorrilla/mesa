//! `mesa serve`, the Command server (ADR-0030, ADR-0032), driven as the app drives it: a call on
//! its stdin and a `mesa` start forwarded over the profile's Command socket.

// Only common::Live: the recorded cases' half of the harness goes unused here.
use crate::common;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};

use common::Live;
use serde_json::{Value, json};

const COMMANDS: &str = include_str!("../../mesa-core/commands.json");

#[test]
fn serve_refreshes_a_running_older_slack_listener_without_opening_connectors() {
    let live = Live::new();
    let slack = common::slack::Slack::new(&live);
    slack.connect(&live);
    let mark = ".mesa/default/slack-listener.json";
    live.write(mark, r#"{"pid":123,"version":"0.1.0"}"#);
    let version = serde_json::from_str::<Value>(COMMANDS).unwrap()["version"].clone();
    live.write("current", &json!({"pid":456,"version":version}).to_string());
    live.tool(
        "launchctl",
        r#"case "$*" in
  "print gui/501/com.mesa.slack.default")
    if [ -f "$HOME/current" ]; then echo 'pid = 123'; else echo 'pid = 456'; fi ;;
  "kickstart -k gui/501/com.mesa.slack.default")
    echo restart >> "$HOME/restarts"
    mv "$HOME/current" "$HOME/.mesa/default/slack-listener.json" ;;
  *) exit 1 ;;
esac"#,
    );
    let mut server = live
        .command(&["serve"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    common::until("the listener on this version", || {
        !live.home.join("current").exists()
    });
    drop(server.stdin.take());
    assert!(server.wait().unwrap().success());
    // Reading status on the current version must leave the same listener running.
    live.json(&["slack", "status", "--json"], &slack.env());
    assert_eq!(live.read("restarts"), "restart\n");
}

/// Started in a temp profile, it answers a call on stdin and one over its socket, in the
/// caller's folder, and on stdin's end it stops and takes its socket away.
#[test]
fn serve_answers_over_its_command_socket() {
    let live = Live::new();
    live.session("ab12cd34", json!({"goal": "tidy the docs"}));
    let mut serve = live
        .command(&["serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let socket = live.home.join(".mesa/default/run/serve.sock");
    let started = std::time::Instant::now();
    while !socket.exists() {
        assert!(started.elapsed().as_secs() < 20, "no Command socket");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    let mut stdin = serve.stdin.take().unwrap();
    let mut stdout = BufReader::new(serve.stdout.take().unwrap());
    writeln!(stdin, r#"{{"id":7,"args":["goal","ab12cd34","--json"]}}"#).unwrap();
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    let reply: Value = serde_json::from_str(&line).unwrap();
    let goal = "{\"ok\":true,\"data\":{\"id\":\"ab12cd34\",\"goal\":\"tidy the docs\"}}\n";
    assert_eq!(
        reply,
        json!({"id": 7, "code": 0, "stdout": goal, "stderr": ""})
    );

    let version = serde_json::from_str::<Value>(COMMANDS).unwrap()["version"].clone();
    let env: serde_json::Map<String, Value> = live
        .env()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), json!(v.to_string_lossy())))
        .collect();
    let header = json!({"version": version, "build": "", "argv": ["goal", "ab12cd34", "--json"],
        "cwd": live.cwd, "env": env, "startedAt": 1});
    let call = UnixStream::connect(&socket).unwrap();
    call.set_read_timeout(Some(std::time::Duration::from_secs(30)))
        .unwrap();
    let mut answers = BufReader::new(call.try_clone().unwrap());
    let mut next = || {
        let mut line = String::new();
        answers.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()
    };
    writeln!(&call, "{header}").unwrap();
    assert_eq!(next(), json!({"ready": true}));
    writeln!(&call, r#"{{"go":true}}"#).unwrap();
    assert_eq!(next(), json!({"code": 0, "stdout": goal, "stderr": ""}));

    // Another build's start is handed back, for its caller to run itself.
    let call = UnixStream::connect(&socket).unwrap();
    let mut other = header.clone();
    other["build"] = json!("elsewhere");
    writeln!(&call, "{other}").unwrap();
    let mut line = String::new();
    BufReader::new(&call).read_line(&mut line).unwrap();
    assert_eq!(line, "{\"here\":true}\n");

    drop(stdin);
    assert!(serve.wait().unwrap().success());
    assert!(!socket.exists());
}

/// How many files process `pid` has open.
fn open_files(pid: u32) -> usize {
    if let Ok(files) = std::fs::read_dir(format!("/proc/{pid}/fd")) {
        return files.count();
    }
    let listed = Command::new("/usr/sbin/lsof")
        .args(["-n", "-P", "-p", &pid.to_string(), "-F", "f"])
        .output()
        .unwrap();
    let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
    listed.lines().filter(|l| l.starts_with('f')).count()
}

/// The app's server runs for days and answers each hook.
#[test]
fn a_forwarded_call_leaves_no_file_open() {
    let live = Live::new();
    let mut serve = Command::new(env!("CARGO_BIN_EXE_mesa"))
        .arg("serve")
        .current_dir(&live.cwd)
        .env_clear()
        .envs(live.env())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let socket = live.home.join(".mesa/default/run/serve.sock");
    common::until("the Command socket", || socket.exists());
    let env: serde_json::Map<String, Value> = live
        .env()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), json!(v.to_string_lossy())))
        .collect();
    let version = serde_json::from_str::<Value>(COMMANDS).unwrap()["version"].clone();
    let header = json!({"version": version, "build": "", "argv": ["--version"],
        "cwd": live.cwd, "env": env, "startedAt": 1});
    let before = open_files(serve.id());
    assert!(before > 0);
    for _ in 0..40 {
        let call = UnixStream::connect(&socket).unwrap();
        let mut answers = BufReader::new(call.try_clone().unwrap()).lines();
        writeln!(&call, "{header}").unwrap();
        assert_eq!(answers.next().unwrap().unwrap(), r#"{"ready":true}"#);
        writeln!(&call, r#"{{"go":true}}"#).unwrap();
        assert!(answers.next().unwrap().unwrap().contains(r#""code":0"#));
    }
    common::until("the connections closed", || {
        open_files(serve.id()) <= before + 5
    });
    drop(serve.stdin.take());
    serve.wait().unwrap();
}

/// SSH can keep a dead connection open for hours. A caller that says how often it writes and then does not
/// is gone: the server ends though its stdin is open.
#[test]
fn a_caller_that_fell_silent_ends_the_server() {
    let live = Live::new();
    let mut serve = live
        .command(&["serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = serve.stdin.take().unwrap();
    writeln!(stdin, r#"{{"id":1,"events":true,"quiet":3}}"#).unwrap();
    // An empty line now and then keeps it.
    for _ in 0..5 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        writeln!(stdin).unwrap();
    }
    // So does a line that takes longer than that to arrive.
    write!(stdin, r#"{{"id":2,"args":["#).unwrap();
    for _ in 0..5 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        write!(stdin, " ").unwrap();
    }
    writeln!(stdin, r#""--version"]}}"#).unwrap();
    assert!(serve.try_wait().unwrap().is_none());
    let silent = std::time::Instant::now();
    while serve.try_wait().unwrap().is_none() {
        assert!(silent.elapsed().as_secs() < 30, "it still serves");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(!live.home.join(".mesa/default/run/serve.sock").exists());
}

/// The app gives a look up after a time and says so: its process does not run on.
#[test]
fn a_call_that_outlives_its_limit_is_stopped() {
    let live = Live::new();
    live.session("ab12cd34", json!({}));
    live.tool("tmux", "echo $$ >> \"$HOME/asked\"; exec /bin/sleep 60\n");
    let mut serve = Command::new(env!("CARGO_BIN_EXE_mesa"))
        .arg("serve")
        .current_dir(&live.cwd)
        .env_clear()
        .envs(live.env())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = serve.stdin.take().unwrap();
    let started = std::time::Instant::now();
    writeln!(
        stdin,
        r#"{{"id":1,"args":["--json","sessions"],"limitMs":1000}}"#
    )
    .unwrap();
    let mut line = String::new();
    let mut stdout = BufReader::new(serve.stdout.take().unwrap());
    stdout.read_line(&mut line).unwrap();
    let took = started.elapsed().as_millis();
    let reply: Value = serde_json::from_str(&line).unwrap();
    let said = reply["stdout"].as_str().unwrap();
    assert!(
        said.contains("did not answer in 1 s and was stopped"),
        "{reply}"
    );
    assert!((900..4000).contains(&took), "{took} ms");
    drop(stdin);
    serve.wait().unwrap();
}

/// The CLI's connection has no events: it says so with its first call.
#[test]
fn a_call_can_say_how_often_its_caller_writes() {
    let live = Live::new();
    let mut serve = live
        .command(&["serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = serve.stdin.take().unwrap();
    writeln!(
        stdin,
        r#"{{"id":1,"args":["--json","--version"],"quiet":2}}"#
    )
    .unwrap();
    let silent = std::time::Instant::now();
    while serve.try_wait().unwrap().is_none() {
        if silent.elapsed().as_secs() > 20 {
            serve.kill().unwrap();
            panic!("it still serves");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// A forwarded call runs under the app, so what started its caller says whether a person did.
#[test]
fn an_agents_forwarded_send_is_not_the_persons() {
    let live = Live::new();
    live.session("ab12cd34", json!({}));
    live.tool(
        "tmux",
        r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@ab12cd34\t123\tagent\t/\t1\t0\t\t\tlatest\n' ;;
esac"#,
    );
    let mut serve = live
        .command(&["serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let socket = live.home.join(".mesa/default/run/serve.sock");
    common::until("the Command socket", || socket.exists());
    let env: serde_json::Map<String, Value> = live
        .env()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), json!(v.to_string_lossy())))
        .collect();
    let version = serde_json::from_str::<Value>(COMMANDS).unwrap()["version"].clone();
    let header = json!({"version": version, "build": "", "cwd": live.cwd, "env": env, "startedAt": 1,
        "argv": ["send", "ab12cd34", "Go on", "--no-from", "--json"]});
    for (started_by, person) in [("-zsh", json!(true)), ("claude", Value::Null)] {
        live.tool(
            "ps",
            &format!(
                "echo \"$PPID 1 mesa serve\"; echo '{} 50 sh'; echo '50 1 {started_by}'",
                std::process::id()
            ),
        );
        let call = UnixStream::connect(&socket).unwrap();
        let mut answers = BufReader::new(call.try_clone().unwrap()).lines();
        writeln!(&call, "{header}").unwrap();
        assert_eq!(answers.next().unwrap().unwrap(), r#"{"ready":true}"#);
        writeln!(&call, r#"{{"go":true}}"#).unwrap();
        let answer = answers.next().unwrap().unwrap();
        assert!(answer.contains(r#""code":0"#), "{answer}");
        let held: Value =
            serde_json::from_str(&live.read(".mesa/default/session-queue.json")).unwrap();
        assert_eq!(held.as_array().unwrap().last().unwrap()["person"], person);
    }
    drop(serve.stdin.take());
    serve.wait().unwrap();
}

/// A machine sees only an ssh, so the Mac that reached it says whether a person ran the call.
#[test]
fn a_send_to_a_machine_is_the_persons_only_when_their_mac_says_so() {
    let live = Live::new();
    live.session("ab12cd34", json!({}));
    live.tool(
        "tmux",
        r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@ab12cd34\t123\tagent\t/\t1\t0\t\t\tlatest\n' ;;
esac"#,
    );
    live.tool(
        "ps",
        "echo \"$PPID 50 mesa serve\"; echo '50 1 sshd: ana@notty'",
    );
    let mut serve = live
        .command(&["serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut asks = serve.stdin.take().unwrap();
    let mut answers = BufReader::new(serve.stdout.take().unwrap()).lines();
    for (says, person) in [
        (json!(true), json!(true)),
        (json!(false), Value::Null),
        (Value::Null, Value::Null),
    ] {
        let call = json!({"id": 1, "ask": true, "person": says,
            "args": ["send", "ab12cd34", "Go on", "--no-from", "--json"]});
        writeln!(asks, "{call}").unwrap();
        let answer = answers.next().unwrap().unwrap();
        assert!(answer.contains(r#""code":0"#), "{answer}");
        let held: Value =
            serde_json::from_str(&live.read(".mesa/default/session-queue.json")).unwrap();
        assert_eq!(held.as_array().unwrap().last().unwrap()["person"], person);
    }
    drop(asks);
    serve.wait().unwrap();
}
