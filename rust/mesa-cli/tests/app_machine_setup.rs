//! The app cases of setting up a machine (ADR-0050): the list of steps, and an agent's sign-in with fake
//! agents.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Stdio};

use common::machines::{SETUP, Two, state};
use serde_json::{Value, json};

fn commands(said: &Value, id: &str) -> String {
    let steps = said["data"]["steps"].as_array().unwrap();
    let step = steps.iter().find(|s| s["id"] == id).unwrap();
    step["commands"].to_string()
}

/// A fake Claude Code on the machine: signed in once it was given `good#code`.
fn claude(two: &Two, address: &str) {
    two.there.tool(
        "claude",
        &format!(
            r#"case "$1 $2" in
  'auth status') test -f "$HOME/in" && echo '{{"loggedIn":true}}' || echo '{{"loggedIn":false}}' ;;
  'auth login')
    test -t 0 || exit 9
    printf 'If the browser did not open, visit:\n\033]8;;{address}\007\033[94m{address}\033[39m\033]8;;\007\n'
    while printf 'Paste code here if prompted > '; do
      read -r code || exit 1
      if [ "$code" = 'good#code' ]; then touch "$HOME/in"; echo "Signed in with $code"; exit 0; fi
      echo 'That does not look like the full code.'
    done ;;
esac
"#
        ),
    );
}

struct SignIn {
    child: Child,
    lines: std::io::Lines<BufReader<std::process::ChildStdout>>,
}

impl SignIn {
    fn start(two: &Two, agent: &str) -> SignIn {
        let mut child = two
            .mac
            .command(&["machines", "sign-in", "tide", agent, "--json"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        SignIn { child, lines }
    }

    fn next(&mut self) -> Value {
        serde_json::from_str(&self.lines.next().unwrap().unwrap()).unwrap()
    }

    fn code(&mut self, code: &str) {
        let mut stdin = self.child.stdin.as_ref().unwrap();
        writeln!(stdin, "{}", json!({"code": code})).unwrap();
    }
}

/// Every file of a home that holds `text`.
fn holding(home: &std::path::Path, text: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![home.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            match entry.file_type().unwrap() {
                kind if kind.is_dir() => folders.push(path),
                kind if kind.is_file() => {
                    let bytes = std::fs::read(&path).unwrap();
                    if String::from_utf8_lossy(&bytes).contains(text) {
                        found.push(path);
                    }
                }
                _ => {}
            }
        }
    }
    found
}

#[test]
fn each_step_is_read_off_the_machine() {
    let two = Two::bare(common::Live::new());
    let said = two.mac.json(&SETUP, &[]);
    assert_eq!(state(&said, "mesa"), "done");
    assert_eq!(state(&said, "vault"), "todo");
    assert_eq!(state(&said, "stay"), "todo");
    assert!(commands(&said, "stay").contains("sudo loginctl enable-linger"));
    for id in ["restart", "project", "copy", "phone"] {
        assert_eq!(state(&said, id), "waits", "{id}");
        assert_eq!(commands(&said, id), "[]");
    }
    assert_eq!(state(&said, "claude"), "todo");
    let wrote = common::files(&two.there.home.join(".mesa/default"));
    assert!(wrote.is_empty(), "asking wrote there: {wrote:?}");

    two.mac
        .json(&["machines", "vault", "new", "tide", "--json"], &[]);
    let config = two.there.read(".mesa/default/config.yaml");
    assert!(config.contains("status: complete"), "{config}");
    claude(&two, "https://claude.ai/oauth/authorize");
    two.there.write("in", "");
    let said = two.mac.json(&SETUP, &[]);
    for (id, now) in [
        ("vault", "done"),
        ("claude", "done"),
        ("phone", "todo"),
        ("project", "todo"),
    ] {
        assert_eq!(state(&said, id), now, "{id}");
    }
    // One signed-in agent is enough, and the phone is not waited for.
    let steps = said["data"]["steps"].as_array().unwrap();
    let needed: Vec<&Value> = steps
        .iter()
        .filter(|step| step["needed"] == true)
        .map(|step| &step["id"])
        .collect();
    for id in ["claude", "antigravity", "codex", "phone", "vault"] {
        assert!(!needed.contains(&&json!(id)), "{id}: {said}");
    }
    assert!(needed.contains(&&json!("project")), "{said}");
    assert_eq!(said["data"]["left"], needed.len(), "{said}");
    let again = ["machines", "vault", "new", "tide", "--json"];
    assert_eq!(two.mac.said(&again, "", &[])["error"]["code"], "usage");
}

#[test]
fn an_alias_is_tried_before_it_is_added() {
    let two = Two::new();
    let tried = |alias: &str| {
        two.mac
            .json(&["machines", "test", "--new", alias, "--json"], &[])
    };
    two.mode("no-mesa");
    assert_eq!(tried("tide-pool")["data"]["step"], "mesa");
    two.mode("refuse");
    let step = &tried("tide-pool")["data"]["step"];
    assert!(step == "ssh" || step == "host", "{step}");
    let bad = ["machines", "test", "--new", "-oProxyCommand=x", "--json"];
    assert_eq!(two.mac.said(&bad, "", &[])["error"]["code"], "usage");
}

#[test]
fn a_step_left_out_stays_so_until_it_is_taken_in() {
    let two = Two::new();
    let skip = [&SETUP[..], &["--skip", "codex"]].concat();
    assert_eq!(state(&two.mac.json(&skip, &[]), "codex"), "skipped");
    assert_eq!(state(&two.mac.json(&SETUP, &[]), "codex"), "skipped");
    let back = [&SETUP[..], &["--unskip", "codex"]].concat();
    assert_eq!(state(&two.mac.json(&back, &[]), "codex"), "todo");
    let needed = [&SETUP[..], &["--skip", "mesa"]].concat();
    assert_eq!(two.mac.said(&needed, "", &[])["error"]["code"], "usage");
}

#[test]
fn a_machine_without_mesa_or_with_another_says_what_to_run() {
    let two = Two::new();
    two.mode("no-mesa");
    let said = two.mac.json(&SETUP, &[]);
    assert!(
        commands(&said, "mesa").contains("/install.sh | sh"),
        "{said}"
    );
    assert_eq!(state(&said, "claude"), "waits");
    two.mode("old");
    let said = two.mac.json(&SETUP, &[]);
    assert!(
        commands(&said, "mesa").contains("mesa update install"),
        "{said}"
    );
    two.mode("refuse");
    assert_eq!(
        two.mac.said(&SETUP, "", &[])["error"]["code"],
        "machine_away"
    );
}

#[test]
fn a_sign_in_opens_the_agents_page_and_keeps_no_code() {
    let two = Two::new();
    claude(&two, "https://claude.ai/oauth/authorize?a=1");
    two.mac.tool("open", "echo \"$1\" >> \"$HOME/opened\"\n");
    // Plan limits asked for before it signed in wait for a refresh; the sign-in ends that.
    let held = json!({"claude": {"status": "not-signed-in", "held": true}});
    let polled = ".mesa/default/usage-polled.json";
    two.there.write(polled, &held.to_string());
    let mut sign_in = SignIn::start(&two, "claude");
    let page =
        json!({"type": "page", "url": "https://claude.ai/oauth/authorize?a=1", "code": null});
    assert_eq!(sign_in.next(), page);
    assert_eq!(
        two.mac.read("opened"),
        "https://claude.ai/oauth/authorize?a=1\n"
    );
    sign_in.code("half-a-code");
    assert_eq!(sign_in.next()["type"], "again");
    sign_in.code("good#code");
    assert_eq!(sign_in.next()["type"], "checking");
    assert_eq!(
        sign_in.next(),
        json!({"type": "end", "ok": true, "reason": null})
    );
    assert!(
        sign_in.lines.next().is_none(),
        "the agent's words were shown"
    );
    assert!(sign_in.child.wait().unwrap().success());
    for home in [&two.mac.home, &two.there.home] {
        assert_eq!(holding(home, "good#code"), Vec::<PathBuf>::new());
    }
    assert_eq!(state(&two.mac.json(&SETUP, &[]), "claude"), "done");
    assert!(!two.there.read(polled).contains("held"));
}

#[test]
fn no_other_page_is_opened() {
    let two = Two::new();
    claude(&two, "https://claude.ai.example.com/oauth/authorize");
    two.mac.tool("open", "echo \"$1\" >> \"$HOME/opened\"\n");
    // A machine that says one by itself is not believed either.
    let line = r#"{"type":"page","url":"https://example.com/","code":null}"#;
    let hello = json!({"id": 0, "code": 0, "stdout": r#"{"ok":true,"data":"1"}"#, "stderr": ""});
    two.there.write("hello", &format!("{hello}\n"));
    let says = r#"read -r l; cat "$HOME/hello"; read -r l; cat "$HOME/line"; cat >/dev/null"#;
    two.there.tool("mesa", &format!("{says}\n"));
    two.there
        .write("line", &format!("{}\n", json!({"id": 1, "line": line})));
    let mut sign_in = SignIn::start(&two, "claude");
    assert_eq!(
        sign_in.next(),
        json!({"type": "end", "ok": false, "reason": "no-page"})
    );
    assert!(!sign_in.child.wait().unwrap().success());
    assert!(!two.mac.home.join("opened").exists());
}

#[test]
fn the_sign_in_to_run_by_hand_finds_each_agent() {
    let two = Two::new();
    let said = two.mac.json(&SETUP, &[]);
    for (id, program) in [
        ("claude", "claude"),
        ("antigravity", "agy"),
        ("codex", "codex"),
    ] {
        let own = format!(".local/bin/{program}");
        two.there.write(&own, "#!/bin/sh\necho \"ran $0\"\n");
        common::chmod(&two.there.home.join(&own), 0o755);
        let steps = said["data"]["steps"].as_array().unwrap();
        let step = steps.iter().find(|step| step["id"] == id).unwrap();
        let command = step["commands"].as_array().unwrap().last().unwrap();
        // As SSH runs it: no login shell, so the agent's folder is not on PATH.
        let ran = std::process::Command::new("/bin/sh")
            .args(["-c", command.as_str().unwrap()])
            .env_clear()
            .env("HOME", &two.there.home)
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        let ran = String::from_utf8_lossy(&ran.stdout).into_owned();
        assert!(ran.contains(&own), "{id}: {command}: {ran}");
    }
}

#[test]
fn an_agent_that_is_not_there_is_installed_first() {
    let two = Two::new();
    two.mac.tool("open", "exit 0\n");
    // By hand it is installed as on Linux, though a Mac asks.
    let said = two.mac.json(&["machines", "setup", "tide", "--json"], &[]);
    assert!(commands(&said, "codex").contains("curl -fsSL https://chatgpt.com"));
    // The installer's download is the fake curl's, which leaves a Codex.
    let codex = two.there.bin.join("codex");
    let script = r#"case "$*" in
  'login status') test -f "$HOME/in" ;;
  'login --device-auth') printf 'Open https://auth.openai.com/codex/device\nEnter this one-time code\n  AB12-CD345\n'; sleep 1; touch "$HOME/in" ;;
esac"#;
    two.there
        .write("codex.sh", &format!("#!/bin/sh\n{script}\n"));
    two.there.tool(
        "curl",
        &format!(
            "echo 'cp \"$HOME/codex.sh\" {0}; chmod 755 {0}'\n",
            codex.display()
        ),
    );
    let mut sign_in = SignIn::start(&two, "codex");
    assert_eq!(sign_in.next()["type"], "installing");
    let page = sign_in.next();
    assert_eq!(
        (&page["type"], &page["code"]),
        (&json!("page"), &json!("AB12-CD345"))
    );
    assert_eq!(sign_in.next()["type"], "checking");
    assert_eq!(sign_in.next()["ok"], true);
}
