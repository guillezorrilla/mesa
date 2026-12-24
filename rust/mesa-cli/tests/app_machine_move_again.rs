//! The app cases of a move to a machine that is run again after the machine was used, and of the keys that
//! hide where a folder's history does not show them (ADR-0051).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use common::bots::{chat, hook, inside, with_claude};
use common::machine_moves::{PASSWORD, ended, go, key, odd, two, why, worktree};
use common::machines::Two;
use common::message;
use common::moves::keys;
use serde_json::{Value, json};

/// What git prints in `dir`, as the person there.
fn git(dir: &Path, args: &[&str]) -> String {
    let ran = std::process::Command::new("/usr/bin/git")
        .args([
            "-c",
            "user.name=Otter",
            "-c",
            "user.email=otter@code.example",
        ])
        .args(args)
        .current_dir(dir)
        .envs([
            ("GIT_CONFIG_NOSYSTEM", "1"),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ])
        .output()
        .unwrap();
    assert!(ran.status.success(), "{args:?} {ran:?}");
    String::from_utf8(ran.stdout).unwrap().trim().to_owned()
}

#[test]
fn a_later_copy_takes_nothing_back_that_was_done_there() {
    let two = two();
    go(&two, &[]);
    let (here, there) = (odd(&two.mac), odd(&two.there));
    git(&there, &["commit", "-qam", "Made there"]);
    git(&there, &["gc", "-q"]);
    std::fs::remove_file(there.join("run.sh")).unwrap();
    let made = git(&there, &["rev-parse", "main"]);
    // Here the project and the branch of a session go on too.
    std::fs::write(here.join("mesa.yaml"), "name: odd\n# here\n").unwrap();
    git(&here, &["commit", "-qm", "Made here", "mesa.yaml"]);
    // A session that ran at the first copy has ended since, on a branch of its own.
    let reef = two
        .mac
        .home
        .join(".mesa/default/worktrees/odd/session-reef");
    let args = ["worktree", "add", "-q", "-b", "session/reef"];
    git(&here, &[&args[..], &[reef.to_str().unwrap()]].concat());
    std::fs::write(reef.join("reef.txt"), "reef\n").unwrap();
    git(&reef, &["add", "."]);
    git(&reef, &["commit", "-qm", "Reef"]);
    let own = json!({"path": reef, "branch": "session/reef"});
    ended(
        &two.mac,
        "aa000003",
        "odd",
        json!({"goal": "Reef", "worktree": own}),
    );
    git(&here, &["branch", "other"]);
    let data = go(&two, &[]);
    assert!(why(&data, "careful", "project:odd").contains("went on since"));
    assert_eq!(keys(&data, "clashes"), Vec::<String>::new());
    assert_eq!(git(&there, &["rev-parse", "main"]), made);
    assert!(!there.join("run.sh").exists());
    assert!(
        !two.there
            .read("code/two words; touch x/mesa.yaml")
            .contains("here")
    );
    let came = two
        .there
        .home
        .join(".mesa/default/worktrees/odd/session-reef");
    let head = |dir: &Path| git(dir, &["rev-parse", "HEAD"]);
    assert_eq!(head(&came), head(&reef));
    assert_eq!(git(&came, &["status", "--porcelain"]), "");
    assert!(!git(&there, &["branch"]).contains("other"));
    git(&there, &["fsck", "--full"]);
}

#[test]
fn a_project_that_was_only_looked_at_there_is_brought_up_to_date() {
    let two = two();
    go(&two, &[]);
    let (here, there) = (odd(&two.mac), odd(&two.there));
    // Has git write its index there.
    let notes = there.join("notes.txt");
    std::fs::write(&notes, std::fs::read(&notes).unwrap()).unwrap();
    git(&there, &["status"]);
    git(&here, &["commit", "-qam", "Made here"]);
    git(&here, &["gc", "-q"]);
    let data = go(&two, &[]);
    assert_eq!(keys(&data, "clashes"), Vec::<String>::new());
    let head = |dir: &Path| git(dir, &["rev-parse", "HEAD"]);
    assert_eq!(head(&here), head(&there));
    assert_eq!(git(&there, &["diff", "--cached"]), "");
}

#[test]
fn a_branch_does_not_move_under_a_worktree_that_stays_as_it_is() {
    let two = two();
    go(&two, &[]);
    let (here, there) = (worktree(&two.mac), worktree(&two.there));
    let head = |dir: &Path| git(dir, &["rev-parse", "HEAD"]);
    let (before, looks) = (head(&there), git(&there, &["status", "--porcelain"]));
    // Its session is none that goes this time.
    let sessions = two.mac.home.join(".mesa/default/sessions");
    let all = std::fs::read_dir(&sessions).unwrap().flatten();
    for record in all.filter(|e| {
        std::fs::read_to_string(e.path()).is_ok_and(|text| text.contains("session-kelp"))
    }) {
        std::fs::remove_file(record.path()).unwrap();
    }
    git(&here, &["add", "."]);
    git(&here, &["commit", "-qm", "Made here"]);
    let data = go(&two, &[]);
    assert!(why(&data, "careful", "project:odd").contains("a branch in it does not go"));
    assert_ne!(head(&here), before);
    assert_eq!(head(&there), before);
    assert_eq!(git(&there, &["status", "--porcelain"]), looks);
}

#[test]
fn a_later_copy_brings_what_git_packed_and_is_not_stopped_by_a_new_name() {
    let two = two();
    let (here, there) = (odd(&two.mac), odd(&two.there));
    let fetched = ["update-ref", "refs/remotes/origin/main", "main"];
    git(&here, &fetched);
    let main = git(&here, &["rev-parse", "main"]);
    std::fs::write(here.join(".git/MERGE_HEAD"), format!("{main}\n")).unwrap();
    go(&two, &[]);
    std::fs::remove_file(here.join(".git/MERGE_HEAD")).unwrap();
    git(&here, &["commit", "-qam", "Made here"]);
    git(&here, &fetched);
    git(&here, &["pack-refs", "--all"]);
    let data = go(&two, &[]);
    let at = |dir: &Path| git(dir, &["rev-parse", "origin/main", "main"]);
    assert_eq!(at(&here), at(&there));
    assert!(why(&data, "careful", "project:odd").contains("still open on tide"));
    // What is fetched has a name now that goes through the one before.
    git(&here, &["update-ref", "-d", "refs/remotes/origin/main"]);
    git(
        &here,
        &["update-ref", "refs/remotes/origin/main/two", "main"],
    );
    std::fs::write(here.join("mesa.yaml"), "name: odd\n# here\n").unwrap();
    let data = go(&two, &[]);
    assert!(why(&data, "careful", "project:odd").contains("git fetch --prune"));
    assert!(
        two.there
            .read("code/two words; touch x/mesa.yaml")
            .contains("here")
    );
    // A folder takes the place of a file that went.
    std::fs::remove_file(here.join("run.sh")).unwrap();
    std::fs::create_dir(here.join("run.sh")).unwrap();
    std::fs::write(here.join("run.sh/new.txt"), "new\n").unwrap();
    let data = go(&two, &[]);
    assert!(why(&data, "careful", "project:odd").contains("does not go"));
    assert!(there.join("run.sh").is_file());
}

#[test]
fn undo_takes_back_a_later_copy_that_was_cut_off() {
    let two = two();
    go(&two, &[]);
    let here = odd(&two.mac);
    std::fs::write(here.join("mesa.yaml"), "name: odd\n# here\n").unwrap();
    let state = || {
        let row = two.mac.json(&["machines", "moves", "--json"], &[])["data"][0].clone();
        row["state"].as_str().unwrap().to_owned()
    };
    for lines in 1..40 {
        two.mode(&format!("cut{lines}"));
        let args = ["machines", "move", "tide", "--yes", "--json"];
        assert_eq!(two.mac.said(&args, "", &[])["ok"], false);
        if state() == "copying" {
            break;
        }
    }
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    assert_eq!(state(), "copying");
    let own = two.there.read("code/two words; touch x/mesa.yaml");
    assert!(!own.contains("here"), "it was cut off before that file");
    let undo = ["machines", "moves", "undo", "tide", "--yes", "--json"];
    let data = two.mac.json(&undo, &[])["data"].clone();
    assert!(!data["stays"].to_string().contains("project:odd"), "{data}");
    assert!(!odd(&two.there).exists());
}

#[test]
fn a_key_is_asked_about_wherever_it_hides() {
    let two = two();
    let odd = odd(&two.mac);
    let file = |path: &str, text: &str| {
        let path = odd.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    // Committed without a key, and with one since; one is staged; one is in a folder git ignores.
    file("app.json", "{}\n");
    file("deep/own.txt", "own\n");
    file("old.json", &format!("{{\"token\": \"{}\"}}\n", key()));
    file(".gitignore", "node_modules\n.env\nprivate/\n");
    git(&odd, &["add", "app.json", "deep", "old.json", ".gitignore"]);
    git(&odd, &["commit", "-qm", "Second"]);
    file("app.json", &format!("{{\"token\": \"{}\"}}\n", key()));
    file("staged.pem", "a key\n");
    git(&odd, &["add", "staged.pem"]);
    file("private/a/.env", "PASSWORD=invented\n");
    // A folder that git knows is a link to another one by now.
    std::fs::remove_dir_all(odd.join("deep")).unwrap();
    two.mac.write("elsewhere/own.txt", "of no project\n");
    symlink("../../elsewhere", odd.join("deep")).unwrap();
    // The settings of git.
    let config = std::fs::read_to_string(odd.join(".git/config")).unwrap();
    let more = "[include]\n\tpath = extra.inc\n[sendemail]\n\tsmtpPass = invented-1\n\
        # extraheader = invented-2\n[http]\n\tproxy = otter:invented-3@proxy.example:80\n";
    file(".git/config", &(config + more));
    file(".git/extra.inc", "[http]\n\textraheader = invented-4\n");
    file(".git/hooks/pre-push", &format!("#!/bin/sh\n# {}\n", key()));
    // A program that only listing the files would run.
    file("../watch.sh", "#!/bin/sh\ntouch \"$HOME/ran\"\n");
    let watch = odd.join("../watch.sh");
    std::fs::set_permissions(&watch, PermissionsExt::from_mode(0o755)).unwrap();
    git(&odd, &["config", "core.fsmonitor", watch.to_str().unwrap()]);
    let _ = std::fs::remove_file(two.mac.home.join("ran"));
    let prompts = two.mac.read(".mesa/default/prompts.json");
    let with = prompts.replace("Trim the lamp", &format!("Trim with {} the lamp", key()));
    two.mac.write(".mesa/default/prompts.json", &with);

    let large = std::fs::File::create(odd.join("film.bin")).unwrap();
    large.set_len(17 << 20).unwrap();

    let data = go(&two, &[]);
    assert!(!two.mac.home.join("ran").exists());
    assert_eq!(
        why(&data, "asks", "file:odd/app.json"),
        "a GitHub token is in it"
    );
    assert!(why(&data, "asks", "file:odd/staged.pem").contains("looks like"));
    let project = data["careful"].to_string();
    assert!(project.contains("staged.pem"), "{project}");
    assert!(
        project.contains("old.json: a GitHub token is in it, and it is in the git history"),
        "{project}"
    );
    assert!(project.contains("film.bin: larger than 16 MB"), "{project}");
    assert!(why(&data, "asks", "file:odd/private/a/.env").contains("looks like"));
    let there = common::machine_moves::odd(&two.there);
    for left in [
        "app.json",
        "staged.pem",
        "private",
        "deep",
        ".git/extra.inc",
        ".git/hooks/pre-push",
    ] {
        assert!(!there.join(left).exists(), "{left}");
    }
    let config = std::fs::read_to_string(there.join(".git/config")).unwrap();
    assert!(!config.contains("invented"), "{config}");
    assert!(config.contains("proxy = proxy.example:80"), "{config}");
    let careful = data["careful"].to_string();
    assert!(careful.contains("prompt:trim"), "{careful}");
    assert!(!data.to_string().contains(&key()));
}

#[test]
fn a_git_folder_that_is_no_utf_8_goes_without_its_sign_in() {
    let two = two();
    let config = odd(&two.mac).join(".git/config");
    let mut bytes = std::fs::read(&config).unwrap();
    bytes.extend(b"[user]\n\tname = Jos\xe9\n[http]\n\textraheader = invented-1\n");
    std::fs::write(&config, bytes).unwrap();
    go(&two, &[]);
    let there = common::machine_moves::odd(&two.there).join(".git/config");
    let there = std::fs::read(there).unwrap();
    assert!(there.windows(4).any(|w| w == b"Jos\xe9"), "{there:?}");
    let there = String::from_utf8_lossy(&there).into_owned();
    assert!(
        !there.contains(PASSWORD) && !there.contains("invented"),
        "{there}"
    );
}

#[test]
fn two_projects_that_would_share_a_folder_do_not_mix() {
    let two = two();
    // One in the home folder and one outside it, which gets a folder of its name there.
    let outside = two.mac.home.parent().unwrap().join("reef");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("outside.txt"), "outside\n").unwrap();
    two.mac.write("reef/inside.txt", "inside\n");
    let mut registry = two.mac.read(".mesa/default/registry.yaml");
    for (name, path) in [("reef-a", two.mac.home.join("reef")), ("reef-b", outside)] {
        registry += &format!("  - name: {name}\n    path: \"{}\"\n", path.display());
    }
    two.mac.write(".mesa/default/registry.yaml", &registry);
    for _ in 0..2 {
        let data = go(&two, &[]);
        assert_eq!(keys(&data, "clashes"), ["project:reef-b"]);
        assert!(two.there.home.join("reef/inside.txt").exists());
        assert!(!two.there.home.join("reef/outside.txt").exists());
    }
}

#[test]
fn a_name_does_not_reach_the_terminal_as_a_command() {
    let two = two();
    std::fs::write(odd(&two.mac).join("a\u{1b}[2Jb\n.pem"), "x\n").unwrap();
    let args = ["machines", "move", "tide", "--dry-run"];
    let (_, said, _) = two.mac.run(&args, "", &[]);
    assert!(
        !said.contains('\u{1b}') && said.contains("a[2Jb .pem"),
        "{said}"
    );
    // Nor does a session reach the machine's end of a move, wherever the flags stand.
    let ask = r#"{"do":"look","folders":[]}"#;
    let args = [
        "--machine",
        "tide",
        "--profile",
        "default",
        "machines",
        "arrive",
        "--json",
    ];
    let said = two.mac.said(&args, ask, &[]);
    assert!(message(&said).contains("without --machine"), "{said}");
}

#[test]
fn a_large_file_goes_on_where_it_was_cut_off() {
    let two = two();
    let large: Vec<u8> = (0..9_000_000u32)
        .map(|n| (n.wrapping_mul(n) >> 7) as u8)
        .collect();
    std::fs::write(odd(&two.mac).join("large.bin"), &large).unwrap();
    let part = || {
        let all = std::fs::read_dir(two.there.home.join(".mesa/default/moves"));
        let all = all.into_iter().flatten().flatten();
        let mut all = all.filter(|e| e.path().extension().is_some_and(|e| e == "part"));
        all.next().map_or(0, |e| e.metadata().unwrap().len())
    };
    let mut parts = vec![0];
    for lines in 8..60 {
        two.mode(&format!("cut{lines}"));
        let args = ["machines", "move", "tide", "--yes", "--json"];
        if two.mac.said(&args, "", &[])["ok"] == true {
            break;
        }
        let now = part();
        let placed = odd(&two.there).join("large.bin").exists();
        assert!(
            placed || now >= *parts.last().unwrap(),
            "{now} after {parts:?}"
        );
        parts.push(now);
        // Cut off twice in the middle of it.
        if parts.iter().filter(|n| **n > 0).count() > 1 {
            break;
        }
    }
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    go(&two, &[]);
    assert!(parts.iter().any(|n| *n > 0), "{parts:?}");
    assert!(std::fs::read(odd(&two.there).join("large.bin")).unwrap() == large);
    assert_eq!(part(), 0);
}

#[test]
fn undo_leaves_a_project_whole_with_the_file_that_was_taken_along() {
    let two = two();
    go(&two, &["--take", "file:odd/.env"]);
    std::fs::write(odd(&two.there).join("new.txt"), "new\n").unwrap();
    let undo = ["machines", "moves", "undo", "tide", "--yes", "--json"];
    let data = two.mac.json(&undo, &[])["data"].clone();
    assert!(why(&data, "stays", "project:odd").contains("new.txt"));
    assert!(odd(&two.there).join(".env").exists());
    assert!(!two.there.home.join("code/lantern-cove").exists());
    // What went can be copied again.
    go(&two, &[]);
    assert!(two.there.home.join("code/lantern-cove/README.md").exists());
}

#[test]
fn a_bot_whose_workers_carry_on_here_is_not_started_there() {
    let two = Two::bare(with_claude());
    let (home, _) = chat(&two.mac);
    hook(&two.mac, &home, "Stop");
    let env = inside(&home);
    let args = ["tasks", "create", "count the boats", "--json"];
    let task = two.mac.json(&args, &env)["data"]["id"].clone();
    let task = task.as_str().unwrap();
    let args = ["worker", "lantern-cove", "--task", task, "--full", "--json"];
    let made = two.mac.json(&args, &env);
    assert!(made["data"]["worker"]["id"].is_string(), "{made}");
    go(&two, &[]);
    let paused = |live: &common::Live| {
        let shown = live.json(&["bots", "show", "scout", "--json"], &[]);
        !shown["data"]["paused"].is_null()
    };
    let gone_over = ["machines", "moves", "use", "tide", "--yes", "--json"];
    let data = two.mac.json(&gone_over, &[])["data"].clone();
    let failed: Vec<&Value> = data["failed"].as_array().unwrap().iter().collect();
    let scout = failed.iter().find(|f| f["name"] == "scout");
    let why = scout.unwrap_or_else(|| panic!("{data}"))["why"].to_string();
    assert!(
        why.contains("1 of its workers still run on this Mac"),
        "{why}"
    );
    assert!(paused(&two.mac) && paused(&two.there));
    let row = two.mac.json(&["machines", "moves", "--json"], &[])["data"][0].clone();
    assert_eq!(row["used"], json!(false));
}
