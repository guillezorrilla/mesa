//! The app cases of setting up a machine (ADR-0050): the list of steps, an agent's sign-in with fake
//! agents, and the vault with its copy on the Mac, by real git over the fake `ssh`.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use common::machines::Two;
use common::until;
use serde_json::{Value, json};

const SETUP: [&str; 4] = ["machines", "setup", "tide", "--json"];
const SYNC: [&str; 5] = ["machines", "vault", "sync", "tide", "--json"];

/// The state of each step, by its id.
fn state(said: &Value, id: &str) -> String {
    let steps = said["data"]["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("{said}"));
    let step = steps.iter().find(|s| s["id"] == id).unwrap();
    step["state"].as_str().unwrap().to_owned()
}

fn commands(said: &Value, id: &str) -> String {
    let steps = said["data"]["steps"].as_array().unwrap();
    let step = steps.iter().find(|s| s["id"] == id).unwrap();
    step["commands"].to_string()
}

/// A machine that has Mesa and nothing of a profile yet.
fn bare() -> Two {
    Two::bare(common::Live::new())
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
        let mut child = Command::new(env!("CARGO_BIN_EXE_mesa"))
            .args(["machines", "sign-in", "tide", agent, "--json"])
            .current_dir(&two.mac.cwd)
            .env_clear()
            .envs(two.mac.env())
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
    let two = bare();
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

/// The Mac's copy of the vault of `tide`.
fn copy(two: &Two) -> PathBuf {
    two.mac.home.join("Mesa vaults/tide (copy for reading)")
}

fn vault(two: &Two) -> PathBuf {
    let said = two.there.json(&["vault", "history", "--json"], &[]);
    said["data"]["vault"].as_str().unwrap().into()
}

#[test]
fn a_note_saved_there_is_read_here_and_an_edit_here_is_never_lost() {
    let two = Two::new();
    let there = vault(&two);
    std::fs::create_dir_all(there.join(".obsidian/plugins")).unwrap();
    std::fs::write(there.join(".obsidian/plugins/main.js"), "x").unwrap();
    std::fs::write(there.join("tides.md"), "low at six\n").unwrap();
    let said = two.mac.json(&SYNC, &[]);
    assert_eq!(said["data"]["files"], json!([]), "{said}");
    let here = copy(&two);
    assert_eq!(
        std::fs::read_to_string(here.join("tides.md")).unwrap(),
        "low at six\n"
    );
    assert!(!here.join(".git").exists() && !here.join(".obsidian").exists());
    assert!(!there.join(".git").exists());

    // Obsidian opening the copy is no edit, nor is a note taken out of it: that one comes back.
    std::fs::create_dir_all(here.join(".obsidian")).unwrap();
    std::fs::write(here.join(".obsidian/app.json"), "{}").unwrap();
    std::fs::remove_file(here.join("tides.md")).unwrap();
    std::fs::write(there.join("reef.md"), "new\n").unwrap();
    assert_eq!(two.mac.json(&SYNC, &[])["data"]["files"], json!([]));
    assert!(here.join("tides.md").exists() && here.join("reef.md").exists());

    // Both sides change one note, and one is made here under a name the vault leaves to git's ignore.
    std::fs::write(there.join("tides.md"), "low at seven\n").unwrap();
    std::fs::write(there.join(".gitignore"), "mine.md\n").unwrap();
    std::fs::write(here.join("tides.md"), "my edit\n").unwrap();
    std::fs::write(here.join("mine.md"), "mine\n").unwrap();
    let stopped = two.mac.json(&SYNC, &[]);
    let files = stopped["data"]["files"].as_array().unwrap();
    assert!(
        files.contains(&json!("tides.md")) && files.contains(&json!("mine.md")),
        "{stopped}"
    );
    let read = |path: PathBuf| std::fs::read_to_string(path).unwrap();
    assert_eq!(read(here.join("tides.md")), "my edit\n");
    assert_eq!(read(there.join("tides.md")), "low at seven\n");
    let row = two.mac.json(&["machines", "--json"], &[])["data"]["machines"][0].clone();
    assert_eq!(row["copy"]["files"], stopped["data"]["files"]);

    // Taken away, the machine's come back.
    std::fs::remove_file(here.join("tides.md")).unwrap();
    std::fs::remove_file(here.join("mine.md")).unwrap();
    let said = two.mac.json(&SYNC, &[])["data"].clone();
    assert_eq!((&said["files"], &said["why"]), (&json!([]), &Value::Null));
    assert_eq!(read(here.join("tides.md")), "low at seven\n");
}

/// Obsidian opens the copy: the vault itself is on the machine.
#[test]
fn a_note_of_a_machine_opens_in_obsidian_from_its_copy() {
    let two = Two::new();
    std::fs::write(vault(&two).join("tides.md"), "low at six\n").unwrap();
    two.mac
        .tool("open", r#"printf '%s\n' "$1" >> "$HOME/opened""#);
    let args = ["machines", "vault", "open", "tide", "tides", "--json"];
    let none = two.mac.said(&args, "", &[]);
    assert_eq!(none["error"]["code"], "not_found", "{none}");
    assert!(none.to_string().contains("no copy"), "{none}");

    two.mac.json(&SYNC, &[]);
    let here = copy(&two);
    let unknown = two.mac.said(&args, "", &[]);
    assert_eq!(
        unknown["error"]["details"]["unknownVault"], true,
        "{unknown}"
    );
    assert_eq!(unknown["error"]["details"]["vault"], json!(here));

    two.mac.write(
        "Library/Application Support/obsidian/obsidian.json",
        &json!({"vaults": {"a": {"path": here, "ts": 1}}}).to_string(),
    );
    let opened = two.mac.json(&args, &[]);
    let uri = "obsidian://open?vault=tide%20(copy%20for%20reading)&file=tides.md";
    assert_eq!(opened["data"]["target"], uri, "{opened}");
    assert_eq!(two.mac.read("opened"), format!("{uri}\n"));
}

/// What a machine that was broken into could send.
#[test]
fn nothing_that_runs_comes_with_the_notes() {
    let two = Two::new();
    let there = vault(&two);
    let odd = [
        ".ob\u{17f}idian/plugins/x/main.js",
        "box/HEAD",
        "box/config",
        "open-me.command",
        ".envrc",
    ];
    for file in odd {
        let path = there.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }
    std::fs::write(there.join("tides.md"), "low\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    let run = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(there.join("tides.md"), run).unwrap();
    // One that git cannot keep does not hold up the others.
    let empty = Command::new("/usr/bin/git")
        .args(["init", "-q"])
        .arg(there.join("kit"))
        .env("HOME", &two.there.home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status();
    assert!(empty.unwrap().success());
    two.mac.json(&SYNC, &[]);
    let here = copy(&two);
    let mode = std::fs::metadata(here.join("tides.md"))
        .unwrap()
        .permissions();
    assert_eq!(mode.mode() & 0o111, 0);
    for file in odd {
        assert!(!here.join(file).exists(), "{file}");
    }
}

/// What the disk, git or the person's own git settings read in another way than the machine.
#[test]
fn an_odd_name_or_setting_does_not_stop_the_copy() {
    let read = |path: &std::path::Path| std::fs::read_to_string(path).unwrap();
    let two = Two::new();
    let there = vault(&two);
    std::fs::create_dir_all(two.mac.home.join(".config/git")).unwrap();
    std::fs::write(
        two.mac.home.join(".config/git/attributes"),
        "*.md ident text\n",
    )
    .unwrap();
    std::fs::write(there.join("e\u{301}bb.md"), "$Id$\r\n").unwrap();
    std::fs::write(there.join("\"Tides\" at six.md"), "low\n").unwrap();
    two.mac.json(&SYNC, &[]);
    let here = copy(&two);
    assert_eq!(read(&here.join("e\u{301}bb.md")), "$Id$\r\n");
    // The same name, in the other of its two spellings.
    let names = [there.join("e\u{301}bb.md"), there.join("\u{e9}bb.md")];
    let text = std::fs::read(&names[0]).unwrap();
    std::fs::remove_file(&names[0]).unwrap();
    // Kept between the two, as this Mac's own disk stands in for the machine's.
    two.there.json(&["vault", "history", "--json"], &[]);
    std::fs::write(&names[1], text).unwrap();
    let quoted = here.join("\"Tides\" at six.md");
    std::fs::write(&quoted, "mine\n").unwrap();
    let said = two.mac.json(&SYNC, &[])["data"].clone();
    assert_eq!(said["files"], json!(["\"Tides\" at six.md"]), "{said}");
    std::fs::remove_file(&quoted).unwrap();
    let said = two.mac.json(&SYNC, &[])["data"].clone();
    assert_eq!((&said["files"], &said["why"]), (&json!([]), &Value::Null));
    assert_eq!(read(&here.join("\u{e9}bb.md")), "$Id$\r\n");
    assert_eq!(read(&quoted), "low\n");
    // An ignore file would let git write over what it names.
    std::fs::write(here.join(".gitignore"), "new.md\n").unwrap();
    let said = two.mac.json(&SYNC, &[])["data"].clone();
    assert_eq!(said["files"], json!([".gitignore"]));
}

/// A run that was killed is gone on with, and its files are not taken for the person's.
#[test]
fn a_copy_that_was_cut_off_is_finished() {
    let two = Two::new();
    let there = vault(&two);
    std::fs::write(there.join("tides.md"), "low\n").unwrap();
    two.mac.json(&SYNC, &[]);
    let state = two.mac.home.join(".mesa/.machine-vaults/tide.vault");
    std::fs::remove_file(state.join("copy.git/index")).unwrap();
    std::fs::write(state.join("copy.git/index.lock"), "").unwrap();
    std::fs::remove_file(copy(&two).join("index.md")).unwrap();
    let said = two.mac.json(&SYNC, &[]);
    assert_eq!(said["data"]["files"], json!([]), "{said}");
    assert_eq!(said["data"]["why"], Value::Null);
    assert!(copy(&two).join("index.md").exists());
    // A folder that became a file, with the Finder's own in it, is said and not lost.
    std::fs::create_dir_all(there.join("d.md")).unwrap();
    std::fs::write(there.join("d.md/a.md"), "a\n").unwrap();
    two.mac.json(&SYNC, &[]);
    std::fs::write(copy(&two).join("d.md/.DS_Store"), "x").unwrap();
    std::fs::remove_dir_all(there.join("d.md")).unwrap();
    std::fs::write(there.join("d.md"), "file\n").unwrap();
    let said = two.mac.json(&SYNC, &[]);
    assert!(said["data"]["why"].is_string(), "{said}");
    assert!(copy(&two).join("d.md/.DS_Store").exists());
    assert_eq!(self::state(&two.mac.json(&SETUP, &[]), "copy"), "todo");
}

#[test]
fn a_lost_connection_leaves_the_copy_and_when_it_was_in_step() {
    let two = Two::new();
    let before = two.mac.json(&SYNC, &[])["data"].clone();
    two.mode("refuse");
    assert_eq!(
        two.mac.said(&SYNC, "", &[])["error"]["code"],
        "machine_away"
    );
    let row = two.mac.json(&["machines", "--json"], &[])["data"]["machines"][0].clone();
    assert_eq!(row["copy"], before);
}

#[test]
fn this_macs_vault_goes_to_a_machine_that_has_none_and_stays_as_it_was() {
    let two = bare();
    let mine = two.mac.json(&["config", "--json"], &[])["data"]["vault"].clone();
    let mine = PathBuf::from(mine.as_str().unwrap());
    std::fs::write(mine.join("harbour.md"), "mine\n").unwrap();
    std::fs::create_dir_all(mine.join(".obsidian")).unwrap();
    std::fs::write(mine.join(".obsidian/key.json"), "secret").unwrap();
    let before = common::files(&mine);
    let send = ["machines", "vault", "send", "tide", "--json"];
    assert_eq!(two.mac.said(&send, "", &[])["error"]["code"], "usage");
    let yes = [&send[..], &["--yes"]].concat();
    two.there.write("vault/other.txt", "of another program");
    assert_eq!(two.mac.said(&yes, "", &[])["error"]["code"], "usage");
    std::fs::remove_dir_all(two.there.home.join("vault")).unwrap();
    let session = [("MESA_SESSION_ID", "ab12cd34")];
    assert_eq!(two.mac.said(&yes, "", &session)["ok"], false);
    two.mac.json(&yes, &[]);
    let there = vault(&two);
    assert_eq!(
        std::fs::read_to_string(there.join("harbour.md")).unwrap(),
        "mine\n"
    );
    assert!(!there.join(".obsidian/key.json").exists());
    assert_eq!(common::files(&mine), before);
    assert_eq!(
        two.mac.said(&yes, "", &[])["error"]["code"],
        "usage",
        "one is there now"
    );
    two.mac.json(&SYNC, &[]);
    assert!(copy(&two).join("harbour.md").exists());
}

/// What the app listens to.
#[test]
fn a_note_saved_there_is_said_on_the_stream() {
    let two = Two::new();
    let there = vault(&two);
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
    let lines = BufReader::new(serve.stdout.take().unwrap()).lines();
    let mut news = lines
        .map_while(Result::ok)
        .filter(|l| l.contains(r#""vault""#));
    writeln!(stdin, r#"{{"id":1,"events":true}}"#).unwrap();
    news.next().unwrap();
    std::fs::write(there.join("tides.md"), "low\n").unwrap();
    news.next().unwrap();
    two.mac.json(&SYNC, &[]);
    assert!(copy(&two).join("tides.md").exists());
    drop(stdin);
    until("end of serve", || serve.try_wait().unwrap().is_some());
}
