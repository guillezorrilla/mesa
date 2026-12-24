//! The app cases of the keys that hide where a folder's history does not show them (ADR-0051).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::process::Command;

use common::machine_moves::{PASSWORD, git, go, key, odd, two, why};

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
    common::chmod(&watch, 0o755);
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
fn a_sign_in_does_not_cross_however_its_line_is_written() {
    let two = two();
    let config = odd(&two.mac).join(".git/config");
    let text = std::fs::read_to_string(&config).unwrap();
    let more = concat!(
        "[http]\textraheader = invented-1\n",
        "[http]extraheader\t= invented-2\n",
        "[http] extraheader = a]b invented-3\n",
        "[http \"https://a]b.example/\"] cookieFile\t= /invented-4\n",
        // A comment does not go on in the next line, and neither does an escaped backslash.
        "[tide]\n\tpool = 1 # shallow \\\n\ttoken = invented-5\n",
        "[tide]\n\tpath = C:\\\\\n\ttoken = invented-6\n",
        "[tide]\n\tlow = 2 ; password=invented-7\n",
        "[remote \"quoted\"]\n\turl = https://otter:\"invented 8\"@code.example/a.git\n",
        "[remote \"split\"]\n\turl = https://otter:inven\\\nted-9@code.example/b.git\n",
        "[remote \"slash\"]\n\turl = https://otter:invented/10@code.example/c.git\n",
        "[remote \"query\"]\n\turl = https://code.example/d.git?access_token=invented-11\n",
        "[tide]\n\tapiKey = invented-12\n",
        "[remote \"good\"] url = \"https://code.example/good.git\"\n",
    );
    std::fs::write(&config, text + more).unwrap();
    let data = go(&two, &[]);
    let there = common::machine_moves::odd(&two.there);
    let config = std::fs::read_to_string(there.join(".git/config")).unwrap();
    for gone in ["invented", "ted-9", "/10@"] {
        assert!(!config.contains(gone), "{gone}: {config}");
    }
    let good = ["config", "--get", "remote.good.url"];
    assert_eq!(git(&there, &good), "https://code.example/good.git\n");
    assert_eq!(git(&there, &["config", "--get", "tide.pool"]), "1\n");
    // What may be a sign-in is named, without what is in it.
    let stays = data["stays"].to_string();
    for named in ["remote.slash.url", "remote.query.url", "and 1 more"] {
        assert!(stays.contains(named), "{named}: {stays}");
    }
    assert!(!data.to_string().contains("invented"), "{data}");
}

#[test]
fn the_settings_of_a_repository_inside_are_cleaned_whatever_it_is_called() {
    let two = two();
    let modules = odd(&two.mac).join(".git/modules");
    for name in ["logs", "refs", "objects", "info"] {
        let own = modules.join(name);
        std::fs::create_dir_all(own.join("objects")).unwrap();
        std::fs::write(own.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(own.join("config"), "[http]\n\textraheader = invented-1\n").unwrap();
        std::fs::write(
            own.join("notes.inc"),
            "[http]\n\textraheader = invented-2\n",
        )
        .unwrap();
    }
    let lfs = odd(&two.mac).join(".git/lfs");
    std::fs::create_dir_all(lfs.join("logs")).unwrap();
    std::fs::create_dir_all(lfs.join("objects")).unwrap();
    std::fs::write(lfs.join("logs/a.log"), "header = invented-3\n").unwrap();
    std::fs::write(lfs.join("objects/a"), "large\n").unwrap();
    // A remote's branch may be called `objects/reef`.
    let git = odd(&two.mac).join(".git");
    let line = "0 1 Otter <otter@tide.example> 1 +0000\tpull https://";
    for (path, text) in [
        ("modules/info/lfs/objects/b", "large\n".to_owned()),
        (
            "modules/info/refs/remotes/origin/HEAD",
            "ref: refs/remotes/origin/main\n".to_owned(),
        ),
        (
            "modules/info/refs/remotes/origin/objects/reef",
            format!("{}\n", "1".repeat(40)),
        ),
        ("logs/refs/remotes/origin/HEAD", String::new()),
        (
            "logs/refs/remotes/origin/objects/reef",
            format!("{line}otter:invented-4@code.example/x: a\n"),
        ),
        (
            "logs/refs/remotes/origin/pool",
            format!("{line}code.example/x?private_token=invented-5: a\n"),
        ),
    ] {
        std::fs::create_dir_all(git.join(path).parent().unwrap()).unwrap();
        std::fs::write(git.join(path), text).unwrap();
    }
    go(&two, &[]);
    let there = common::machine_moves::odd(&two.there).join(".git");
    assert!(there.join("modules/objects/config").exists());
    assert!(there.join("modules/info/lfs/objects/b").exists());
    assert!(
        there
            .join("modules/info/refs/remotes/origin/objects/reef")
            .exists()
    );
    assert!(there.join("logs/refs/remotes/origin/objects/reef").exists());
    assert!(there.join("lfs/objects/a").exists());
    for (path, text) in common::moves::tree(&two.there, "code") {
        assert!(!text.contains("invented"), "{path}: {text}");
    }
}

#[test]
fn a_staged_key_is_named_though_its_file_has_a_name_that_does_not_read() {
    let two = two();
    let odd = odd(&two.mac);
    std::fs::write(odd.join("a.txt"), format!("Jos\u{e9} {}\n", key())).unwrap();
    let blob = git(&odd, &["hash-object", "-w", "a.txt"]);
    std::fs::remove_file(odd.join("a.txt")).unwrap();
    // This Mac's disk has no such name, git's index may.
    let entry = [b"100644,", blob.trim().as_bytes(), b",caf\xe9.txt"].concat();
    let ran = Command::new("/usr/bin/git")
        .args(["update-index", "--add", "--cacheinfo"])
        .arg(OsStr::from_bytes(&entry))
        .current_dir(&odd)
        .output()
        .unwrap();
    assert!(ran.status.success(), "{ran:?}");
    // One that is no UTF-8 and was committed with a key goes with the history.
    let latin = [b"Jos\xe9 ", key().as_bytes(), b"\n"].concat();
    std::fs::write(odd.join("latin.txt"), latin).unwrap();
    git(&odd, &["add", "latin.txt"]);
    git(&odd, &["commit", "-qm", "Latin", "--", "latin.txt"]);
    let careful = go(&two, &[])["careful"].to_string();
    assert!(
        careful.contains("caf\u{fffd}.txt: a GitHub token is in it"),
        "{careful}"
    );
    assert!(
        careful.contains("latin.txt: a GitHub token is in it, and it is in the git history"),
        "{careful}"
    );
}
