//! The app cases of a machine's vault (ADR-0050): its copy on the Mac, by real git over the fake `ssh`, and
//! this Mac's vault sent to a machine that has none.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use common::machines::{SETUP, Two, state};
use common::until;
use serde_json::{Value, json};

const SYNC: [&str; 5] = ["machines", "vault", "sync", "tide", "--json"];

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
    common::chmod(&there.join("tides.md"), 0o755);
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
    let two = Two::bare(common::Live::new());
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
    let mut serve = two
        .mac
        .command(&["--machine", "tide", "serve"])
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
