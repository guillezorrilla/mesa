//! The app cases of `mesa machines move` (ADR-0051): two invented homes over the fake `ssh`, what is on
//! each before and after a copy, one that is cut off, a clash and an undo.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use common::machine_moves::{
    AGY, AGY_ODD, CLAUDE, CODEX, KELP, ODD, PASSWORD, chats, go, key, mac, odd, sqlite, two, why,
    worktree,
};
use common::machines::Two;
use common::moves::{keys, tree};
use common::{Live, message};
use serde_json::{Value, json};

const DRY: [&str; 5] = ["machines", "move", "tide", "--dry-run", "--json"];
const UNDO: [&str; 6] = ["machines", "moves", "undo", "tide", "--yes", "--json"];

/// All there is under the home, but what a run of Mesa makes for itself.
fn all(live: &Live) -> Vec<(String, String)> {
    let mut all = tree(live, "");
    all.retain(|path, _| {
        let own = [
            ".mesa/.skills",
            ".mesa/default/moves",
            ".mesa/default/audit",
            ".mesa/default/run",
            "ssh.",
            ".mesa/.machine",
        ];
        !own.iter().any(|start| path.starts_with(start)) && !path.ends_with("/.git/index")
    });
    all.into_iter().collect()
}

/// Neither has a file the other lacks or has otherwise.
fn same(one: &[(String, String)], other: &[(String, String)]) {
    let differ = |a: &[(String, String)], b: &[(String, String)]| -> Vec<String> {
        let only = a.iter().filter(|file| !b.contains(file));
        only.map(|(path, _)| path.clone()).collect()
    };
    assert_eq!((differ(one, other), differ(other, one)), (vec![], vec![]));
}

fn git(dir: &Path, args: &[&str]) -> String {
    let mut git = std::process::Command::new("/usr/bin/git");
    let ran = git
        .args(args)
        .current_dir(dir)
        .envs([
            ("GIT_CONFIG_NOSYSTEM", "1"),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ])
        .output()
        .unwrap();
    assert!(ran.status.success(), "{ran:?}");
    String::from_utf8(ran.stdout).unwrap()
}

#[test]
fn the_check_says_what_goes_what_is_asked_and_what_stays_and_copies_nothing() {
    let two = two();
    let (mac, there) = (all(&two.mac), all(&two.there));
    let data = two.mac.json(&DRY, &[])["data"].clone();
    same(&mac, &all(&two.mac));
    same(&there, &all(&two.there));
    let goes = keys(&data, "goes");
    for unit in [
        "project:odd",
        "project:lantern-cove",
        "session:aa000001",
        "session:bb000001",
        "bot:scout",
        "automation:nightly",
        "prompt:trim",
        "setting:terminal",
        "skill:claude/tide-table",
        "vault:notes",
    ] {
        assert!(goes.contains(&unit.to_owned()), "{unit}: {goes:?}");
    }
    assert_eq!(
        keys(&data, "asks"),
        ["file:odd/.env", "file:odd/config/settings.json"]
    );
    assert_eq!(
        why(&data, "asks", "file:odd/.env"),
        "it looks like a file with keys"
    );
    assert_eq!(
        why(&data, "asks", "file:odd/config/settings.json"),
        "a GitHub token is in it"
    );
    assert_eq!(keys(&data, "running"), ["session:e5e5e5e5"]);
    assert_eq!(
        why(&data, "stays", "file:odd: node_modules/"),
        "git ignores it"
    );
    assert_eq!(
        why(&data, "stays", "file:odd: out"),
        "it is a link that leads out of the folder"
    );
    assert_eq!(
        why(&data, "careful", "session:aa000001"),
        "a GitHub token is in its chat"
    );
    assert!(why(&data, "careful", "session:bb000002").contains("commands will not work there"));
    assert!(why(&data, "careful", "session:cc000001").contains("was not tried"));
    assert_eq!(data["connect"], json!(["git at code.example"]));
    assert_eq!(data["fits"], true);
    assert!(data["bytes"].as_u64().unwrap() > 1000);
    for secret in [PASSWORD.to_owned(), key()] {
        assert!(
            !data.to_string().contains(&secret),
            "a key is named, never printed"
        );
    }
}

#[test]
fn what_is_on_the_mac_is_on_the_machine_and_the_mac_is_as_it_was() {
    let two = two();
    let before = all(&two.mac);
    go(&two, &[]);
    same(&before, &all(&two.mac));

    let (here, there) = (odd(&two.mac), odd(&two.there));
    for args in [
        &["status", "--porcelain"][..],
        &["log", "--format=%H"],
        &["branch"],
    ] {
        let shown = git(&there, args);
        // What was held back shows only there as not being there.
        let own = git(&here, args)
            .replace("?? config/\n", "")
            .replace("?? out\n", "");
        assert_eq!(shown, own, "{args:?}");
    }
    let tree = worktree(&two.there);
    assert_eq!(git(&tree, &["status", "--porcelain"]), "?? kelp.txt\n");
    assert_eq!(git(&tree, &["branch", "--show-current"]), "session/kelp\n");
    git(&there, &["fsck", "--strict"]);
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&there.join("notes.txt")), 0o600);
    assert_eq!(mode(&there.join("run.sh")), 0o700);
    assert_eq!(mode(&there), 0o700);
    assert_eq!(mode(&two.there.home.join("vault")), 0o700);
    assert_eq!(
        std::fs::read_link(there.join("inside")).unwrap(),
        Path::new("notes.txt")
    );

    let list = two.there.json(&["projects", "--json"], &[]);
    let project = list["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "odd")
        .unwrap()
        .clone();
    assert_eq!(project["path"], json!(there));
    let kelp = two.there.json(&["show", "aa000002", "--json"], &[])["data"].to_string();
    assert!(
        kelp.contains(tree.to_str().unwrap()) && !kelp.contains(two.mac.home.to_str().unwrap()),
        "{kelp}"
    );

    // Each chat is where its agent looks for the new folder.
    let chat = format!("{}/{CLAUDE}", chats(&there));
    assert!(two.there.read(&format!("{chat}.jsonl")).contains(&key()));
    two.there.read(&format!("{chat}/subagents/agent-1.jsonl"));
    two.there.read(&format!("{}/{KELP}.jsonl", chats(&tree)));
    two.there.read(&format!(
        ".codex/sessions/2026/01/01/rollout-2026-01-01T10-00-00-{CODEX}.jsonl"
    ));
    let blob = |live: &Live, id: &str| {
        let file = live
            .home
            .join(format!(".gemini/antigravity-cli/conversations/{id}.db"));
        sqlite(&file, "select hex(data) from trajectory_metadata_blob")
    };
    let hex = |path: &Path| -> String {
        path.to_str()
            .unwrap()
            .bytes()
            .map(|b| format!("{b:02X}"))
            .collect()
    };
    let known = blob(&two.there, AGY);
    assert_eq!(known.matches(&hex(&there)).count(), 3);
    assert!(!known.contains(&hex(&two.mac.home)));
    assert_eq!(
        blob(&two.there, AGY_ODD),
        "7B7D",
        "an unknown record goes as it is"
    );

    // No sign-in crosses, no name is a command, and what is on both is on in one.
    for (path, text) in all(&two.there) {
        assert!(!text.contains(PASSWORD), "{path}");
        let name = path.rsplit('/').next().unwrap();
        assert!(
            !["x", "y.txt", "y", ".env", "out", "settings.json"].contains(&name),
            "{path}"
        );
        assert!(!path.contains("node_modules"), "{path}");
    }
    assert!(!two.mac.read("ssh.log").contains(ODD));
    let bots = two.there.json(&["bots", "list", "--json"], &[])["data"].to_string();
    assert_eq!(bots.matches("\"paused\"").count(), 2, "{bots}");
    let rules = two.there.read(".mesa/default/automations.yaml");
    assert!(!rules.contains("enabled: true"), "{rules}");
    let config = two.there.read(".mesa/default/config.yaml");
    assert!(
        config.contains("fontSize: 15") && !config.contains("Reef"),
        "{config}"
    );
    let held: Value =
        serde_json::from_str(&two.there.read(".mesa/default/audit/moved.json")).unwrap();
    assert!(
        held["sessions"]["aa000001"].is_string()
            && !held["receipts"].as_array().unwrap().is_empty()
    );
    assert!(
        two.mac
            .read(".mesa/default/audit/events.jsonl")
            .contains("machine.moved_to")
    );
}

#[test]
fn what_is_asked_about_goes_when_the_person_says_so() {
    let two = two();
    let said = two
        .mac
        .said(&[&DRY[..], &["--take", "file:odd/other"]].concat(), "", &[]);
    assert!(message(&said).contains("names nothing"), "{said}");
    go(
        &two,
        &[
            "--take",
            "file:odd/.env",
            "--only",
            "odd",
            "--without",
            "vault",
            "--without",
            "settings",
        ],
    );
    assert!(odd(&two.there).join(".env").exists());
    let left = two.there.home.join("code/lantern-cove");
    assert!(!left.exists() && !odd(&two.there).join("config").exists());
    // The machine gets a vault of its own, without a note.
    assert!(two.there.home.join("vault").is_dir());
    assert!(!two.there.home.join("vault/wiki/Lamp oil.md").exists());
    let data = two.mac.json(&["machines", "moves", "--json"], &[])["data"][0].clone();
    assert_eq!(
        (&data["state"], &data["without"]),
        (&json!("copied"), &json!(["vault", "settings"]))
    );
    // The rest can go later.
    go(&two, &["--without", "vault"]);
    assert!(left.exists());
}

#[test]
fn a_copy_that_was_cut_off_goes_on_and_nothing_goes_twice() {
    let whole = two();
    go(&whole, &[]);
    let shown = |two: &Two| -> Vec<String> {
        let names = all(&two.there).into_iter().map(|(path, _)| path);
        // Some are named by when they were written.
        let names = names.filter(|n| {
            !n.contains("history.git/objects")
                && (!n.contains("receipts/") || n.contains("receipts/2026/01"))
        });
        // An agent names a chat's folder after the home.
        let named = |n: String| match n.split_once("-home-") {
            Some((_, rest)) => rest.to_owned(),
            None => n,
        };
        names.map(named).collect()
    };
    let two = Two::bare(mac());
    let place = odd(&two.there).join("notes.txt");
    let mut inode = None;
    let mut cuts = Vec::new();
    // Each run is cut a little later than the one before, now a request and now its answer.
    for lines in 1..60 {
        let what = ["cut", "lost"][lines % 2];
        two.mode(&format!("{what}{lines}"));
        let args = ["machines", "move", "tide", "--yes", "--json"];
        let said = two.mac.said(&args, "", &[]);
        if said["ok"] == true {
            break;
        }
        // Refused is a request whose second line was lost.
        let code = said["error"]["code"].as_str().unwrap();
        assert!(
            ["machine_lost", "machine_away", "machine_refused"].contains(&code),
            "{said}"
        );
        let moves = two.mac.json(&["machines", "moves", "--json"], &[])["data"].clone();
        cuts.push(moves[0]["state"].as_str().unwrap_or_default().to_owned());
        let now = std::fs::metadata(&place).ok().map(|m| m.ino());
        assert!(
            inode.is_none() || inode == now,
            "a file that arrived is not sent again"
        );
        inode = now;
    }
    assert!(
        inode.is_some() && cuts.iter().filter(|s| *s == "copying").count() > 3,
        "{cuts:?}"
    );
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    go(&two, &[]);
    assert_eq!(inode, Some(std::fs::metadata(&place).unwrap().ino()));
    assert_eq!(shown(&whole), shown(&two));
}

#[test]
fn what_the_machine_has_is_not_written_over() {
    let two = Two::new();
    let own = two.there.read("code/lantern-cove/README.md") + "of the machine\n";
    two.there.write("code/lantern-cove/README.md", &own);
    two.there.write(&format!("code/{ODD}/mine.txt"), "mine\n");
    let two = Two::of(mac(), {
        let there = Live::new();
        there.write("code/lantern-cove/README.md", &own);
        there.write(&format!("code/{ODD}/mine.txt"), "mine\n");
        there
    });
    let vault = tree(&two.there, "vault");
    let data = go(&two, &[]);
    assert_eq!(
        keys(&data, "clashes"),
        ["project:lantern-cove", "project:my-app", "project:odd"]
    );
    assert!(
        why(&data, "clashes", "project:lantern-cove").contains("there is a project lantern-cove")
    );
    assert!(why(&data, "clashes", "project:odd").contains("there is a folder"));
    assert_eq!(
        why(&data, "stays", "session:aa000001"),
        "the project odd does not go"
    );
    assert_eq!(data["vault"]["state"], "own");
    assert_eq!(two.there.read("code/lantern-cove/README.md"), own);
    assert_eq!(tree(&two.there, &format!("code/{ODD}")).len(), 1);
    for (path, text) in vault {
        assert_eq!(two.there.read(&format!("vault/{path}")), text, "{path}");
    }
    assert!(two.there.home.join("code/tide-mill/mesa.yaml").exists());
}

#[test]
fn undo_removes_what_came_and_leaves_what_changed_there() {
    let two = two();
    go(&two, &[]);
    let mac = all(&two.mac);
    // One session was gone on with, one project has a new file, and one note was edited.
    let record = two.there.read(".mesa/default/sessions/aa000002.json");
    two.there.write(
        ".mesa/default/sessions/aa000002.json",
        &record.replace("Kelp", "Kelp forest"),
    );
    two.there.write("code/tide-mill/new.txt", "new\n");
    two.there.write("vault/wiki/Lamp oil.md", "changed there\n");
    // Looking at a project is no change.
    git(&two.there.home.join("code/lantern-cove"), &["status"]);
    let data = two.mac.json(&UNDO, &[])["data"].clone();
    assert_eq!(
        keys(&data, "stays"),
        [
            "project:odd",
            "project:tide-mill",
            "session:aa000002",
            "vault:notes",
            "worktree:.mesa/default/worktrees/odd/session-kelp"
        ]
    );
    assert!(why(&data, "stays", "project:tide-mill").contains("new.txt is new there"));
    assert!(why(&data, "stays", "project:odd").contains("needs it"));
    assert!(why(&data, "stays", "vault:notes").contains("Lamp oil.md"));
    assert!(!two.there.home.join("code/lantern-cove").exists());
    assert!(!two.there.home.join("vault/wiki/Boat list.md").exists());
    assert!(odd(&two.there).join("notes.txt").exists());
    let left = two.there.json(&["sessions", "--all", "--json"], &[])["data"].to_string();
    assert!(
        left.contains("aa000002") && !left.contains("aa000001"),
        "{left}"
    );
    same(&mac, &all(&two.mac));

    // Once the rest is as it came, it goes too.
    two.there
        .write(".mesa/default/sessions/aa000002.json", &record);
    std::fs::remove_file(two.there.home.join("code/tide-mill/new.txt")).unwrap();
    std::fs::remove_file(two.there.home.join("vault/wiki/Lamp oil.md")).unwrap();
    let data = two.mac.json(&UNDO, &[])["data"].clone();
    assert_eq!(data["stays"], json!([]));
    for gone in [
        "code",
        ".claude/projects",
        ".mesa/default/vault-history.git",
    ] {
        assert!(
            tree(&two.there, gone).is_empty(),
            "{gone}: {:?}",
            tree(&two.there, gone)
        );
    }
    let said = two.mac.said(&UNDO, "", &[]);
    assert_eq!(said["error"]["code"], "not_found");

    // All of it can go again, the vault too.
    go(&two, &[]);
    for file in ["vault/wiki/Boat list.md", "vault/index.md", "vault/log.md"] {
        assert_eq!(two.there.read(file), two.mac.read(file), "{file}");
    }
}

#[test]
fn a_machine_made_again_under_its_name_gets_all_of_it() {
    let two = two();
    let again = || {
        for gone in [".mesa/default", "vault", "code", ".claude"] {
            std::fs::remove_dir_all(two.there.home.join(gone)).unwrap();
        }
    };
    go(&two, &[]);
    again();
    go(&two, &[]);
    // Also when Mesa was set up there before.
    again();
    let vault = two.there.home.join("vault");
    let new = ["init", "--vault", vault.to_str().unwrap(), "--json"];
    two.there.json(&new, &[]);
    go(&two, &[]);
    assert!(odd(&two.there).join("notes.txt").exists());
    assert!(two.there.home.join("vault/wiki/Boat list.md").exists());
    // Also when taking it back was cut off before: the undo ends, with nothing to remove.
    two.mode("cut4");
    assert_eq!(two.mac.said(&UNDO, "", &[])["ok"], false);
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    again();
    assert_eq!(two.mac.json(&UNDO, &[])["data"]["stays"], json!([]));
    go(&two, &[]);
    assert!(odd(&two.there).join("notes.txt").exists());
    assert!(two.there.home.join("vault/wiki/Boat list.md").exists());
}

#[test]
fn a_vault_that_was_taken_back_in_part_is_filled_again() {
    let two = two();
    go(&two, &[]);
    two.there.write("vault/wiki/Lamp oil.md", "changed there\n");
    // An undo that was cut off is ended first: what it removed is not what a person removed.
    two.mode("cut4");
    assert_eq!(two.mac.said(&UNDO, "", &[])["ok"], false);
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    let args = ["machines", "move", "tide", "--yes", "--json"];
    let said = two.mac.said(&args, "", &[]);
    assert!(message(&said).contains("moves undo tide"), "{said}");
    two.mac.json(&UNDO, &[]);
    assert!(!two.there.home.join("vault/wiki/Boat list.md").exists());
    let data = go(&two, &[]);
    assert_eq!(data["vault"]["state"], "goes", "{data}");
    for file in ["vault/wiki/Boat list.md", "vault/index.md"] {
        assert_eq!(two.there.read(file), two.mac.read(file), "{file}");
    }
    assert_eq!(two.there.read("vault/wiki/Lamp oil.md"), "changed there\n");
    // It is whole now: a note that is removed there stays removed.
    std::fs::remove_file(two.there.home.join("vault/wiki/Boat list.md")).unwrap();
    assert_eq!(go(&two, &[])["vault"]["state"], "there");
    assert!(!two.there.home.join("vault/wiki/Boat list.md").exists());
}

#[test]
fn only_a_person_moves_and_a_company_is_told() {
    let two = two();
    let session = [("MESA_SESSION_ID", "e5e5e5e5")];
    for args in [
        &DRY[..],
        &UNDO,
        &["machines", "moves", "use", "tide", "--yes", "--json"],
    ] {
        let said = two.mac.said(args, "", &session);
        assert!(
            message(&said).contains("person") || message(&said).contains("terminal"),
            "{said}"
        );
    }
    let said = two.there.said(
        &["machines", "arrive", "--json"],
        r#"{"do":"look","folders":[]}"#,
        &session,
    );
    assert_eq!(said["ok"], false, "{said}");
    let said = two
        .mac
        .said(&["machines", "move", "tide", "--json"], "", &[]);
    assert!(message(&said).contains("--yes"), "{said}");
    two.mac.managed(json!({"feedback": false}));
    let data = two.mac.said(&DRY, "", &[]);
    assert_eq!(data["data"]["companyRules"], "not_applied", "{data}");
}
