//! The app cases of the keys that hide where a folder's history does not show them (ADR-0051).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::os::unix::fs::symlink;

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
