//! The app cases of what a machine's projects need of their hosts (ADR-0057), and of the programs put there.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::code_hosts::Hosts;
use common::http;
use common::machines::SignIn;
use ring::digest::{SHA256, digest};
use serde_json::{Value, json};

/// The last line of a sign-in.
fn ended(hosts: &Hosts, args: &[&str]) -> Value {
    let args = [&["code", "tide", "--sign-in"], args].concat();
    let mut sign_in = SignIn::start(&hosts.two, &args);
    let last = sign_in.lines.by_ref().map_while(Result::ok).last().unwrap();
    serde_json::from_str(&last).unwrap()
}

#[test]
fn each_project_that_git_does_not_reach_is_named_with_why() {
    let hosts = Hosts::new(
        "git@work-gh:tide/cove.git",
        "https://git.example.com/tide/cove.git",
    );
    hosts.good("git.example.com", "x");
    let said = hosts.code(&[]);
    let all = said["data"]["hosts"].as_array().unwrap();
    let why = |host: &str| {
        let host = all.iter().find(|h| h["host"] == host);
        host.unwrap_or_else(|| panic!("{said}"))["projects"][0]["why"].clone()
    };
    assert_eq!(why("work-gh"), "alias");
    assert_eq!(why("git.example.com"), "no-button");
    // One that could not be cloned there yet: its host is shown, with what this Mac says of it.
    let also = hosts.code(&["--also", "https://bitbucket.org/tide/kelp.git"]);
    let all = also["data"]["hosts"].as_array().unwrap();
    let bitbucket = all.iter().find(|h| h["id"] == "bitbucket").unwrap();
    assert_eq!(bitbucket["projects"], json!([]));
    assert_eq!(bitbucket["state"], "not-signed-in");
    assert!(bitbucket["command"].as_str().unwrap().contains("twg login"));
    let text = hosts.two.mac.run(&["machines", "code", "tide"], "", &[]).1;
    assert!(text.contains("its remote says work-gh"), "{text}");
    assert!(text.contains("no sign-in for git.example.com"), "{text}");
}

#[test]
fn a_repository_the_account_may_not_see_is_not_a_missing_sign_in() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "https://github.com/kelp/hidden.git",
    );
    assert_eq!(ended(&hosts, &["github"])["ok"], true);
    let github = hosts.host("github");
    let project = |name: &str| {
        let all = github["projects"].as_array().unwrap();
        all.iter().find(|p| p["name"] == name).unwrap()["why"].clone()
    };
    assert_eq!(project("lantern-cove"), Value::Null);
    assert_eq!(project("my-app"), "no-access");
    hosts.good("github.com", "another");
    assert_eq!(hosts.host("github")["state"], "ended");
}

#[test]
fn what_the_machine_had_stays() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "git@github.com:tide/cove.git",
    );
    let there = hosts.there();
    there.write("gh/pebble", "g00d-secret");
    there.write("gh.active", "pebble");
    let own = "[url \"https://github.com/\"]\n\tinsteadOf = git@github.com:\n[user]\n\tname = Reef\n\temail = reef@example.com\n";
    there.write(".gitconfig", own);
    assert_eq!(hosts.host("github")["state"], "unfinished");
    // Signed in already, so no page opens.
    assert_eq!(ended(&hosts, &["github"])["ok"], true);
    assert!(!hosts.two.mac.home.join("opened").exists());
    hosts.pushes("my-app");
    assert_eq!(hosts.code(&["--sign-out", "github"])["ok"], true);
    assert_eq!(there.read("gh/pebble"), "g00d-secret");
    assert!(there.read(".gitconfig").starts_with(own));
}

#[test]
fn a_machine_with_both_steps_done_before_goes_on_with_them() {
    let hosts = Hosts::new(
        "https://bitbucket.org/tide/cove.git",
        "git@bitbucket.org:tide/cove.git",
    );
    let there = hosts.there();
    there.write("twg.in", "");
    there.write("twg.token", "g00d-secret");
    assert_eq!(hosts.host("bitbucket")["state"], "unfinished");
    let mut sign_in = SignIn::start(&hosts.two, &["code", "tide", "--sign-in", "bitbucket"]);
    let mut lines = sign_in.lines.by_ref().map_while(Result::ok);
    assert!(lines.any(|line| line.contains("\"token\"")));
    sign_in.code("ada@example.com g00d-secret");
    let last = sign_in.lines.by_ref().map_while(Result::ok).last().unwrap();
    assert!(last.contains("\"ok\":true"), "{last}");
    hosts.pushes("lantern-cove");
    hosts.pushes("my-app");
    // As an earlier Mesa left it: git's token kept, and nothing of whose it is.
    let file = ".mesa/git/bitbucket.gitconfig";
    let rules = there.read(file);
    there.write(file, &rules[..rules.find("[mesa]").unwrap()]);
    let bitbucket = hosts.host("bitbucket");
    assert_eq!(bitbucket["state"], "signed-in", "{bitbucket}");
    assert_eq!(bitbucket["extra"], Value::Null, "{bitbucket}");
    hosts.pushes("my-app");
    // Its login ends, and is the one thing asked again.
    there.write("twg.ended", "");
    assert_eq!(hosts.host("bitbucket")["state"], "ended");
    let mut again = SignIn::start(&hosts.two, &["code", "tide", "--sign-in", "bitbucket"]);
    let last = again.lines.by_ref().map_while(Result::ok).last().unwrap();
    assert!(last.contains("\"ok\":true"), "{last}");
    assert_eq!(hosts.host("bitbucket")["state"], "signed-in");
}

#[test]
fn a_project_with_a_way_of_its_own_is_not_an_ended_sign_in() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "https://github.com/tide/cove.git",
    );
    assert_eq!(ended(&hosts, &["github"])["ok"], true);
    let folder = hosts.folder("my-app");
    let old = "!printf 'username=ada\\npassword=old\\n' #";
    for value in ["", old] {
        hosts.there().git(
            &folder,
            &[
                "config",
                "--add",
                "credential.https://github.com.helper",
                value,
            ],
        );
    }
    let github = hosts.host("github");
    assert_eq!(github["state"], "signed-in");
    let all = github["projects"].as_array().unwrap();
    let mine = all.iter().find(|p| p["name"] == "my-app").unwrap();
    assert_eq!(mine["why"], "own-way");
}

#[test]
fn a_name_and_an_email_that_the_person_gives_are_set() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "https://github.com/tide/cove.git",
    );
    let bad = hosts.code(&["--commit-name", "Ada\nReef"]);
    assert_eq!(bad["ok"], false, "{bad}");
    hosts.code(&["--commit-name", "Ada", "--commit-email", "ada@example.com"]);
    let set = hosts.code(&[])["data"]["identity"].clone();
    assert_eq!(set, json!({"name": "Ada", "email": "ada@example.com"}));
}

#[test]
fn the_name_of_this_mac_goes_there_and_what_git_has_there_stays() {
    let cove = "https://github.com/tide/cove.git";
    for own in ["", "[user]\n\tname = Kelp\n"] {
        let hosts = Hosts::new(cove, cove);
        hosts.two.mac.write(
            ".gitconfig",
            "[user]\n\tname = Ada Reef\n\temail = ada@example.com\n",
        );
        if !own.is_empty() {
            hosts.there().write(".gitconfig", own);
        }
        // An agent that looks gives nothing.
        hosts.two.mac.run(
            &["machines", "code", "tide", "--json"],
            "",
            &[("MESA_SESSION_ID", "aa000001")],
        );
        assert!(
            !std::fs::read_to_string(hosts.there().home.join(".gitconfig"))
                .unwrap_or_default()
                .contains("ada@example.com")
        );
        let set = hosts.code(&[])["data"]["identity"].clone();
        // What git has there stays.
        let name = if own.is_empty() { "Ada Reef" } else { "Kelp" };
        assert_eq!(set, json!({"name": name, "email": "ada@example.com"}));
    }
}

#[test]
fn bots_that_wait_for_a_sign_in_are_named() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "https://github.com/tide/cove.git",
    );
    let bot = [
        "bots",
        "create",
        "scout",
        "--project",
        "lantern-cove",
        "--purpose",
        "Watch the tide",
        "--json",
    ];
    hosts.there().json(&bot, &[]);
    let waits = hosts.code(&[])["data"]["waits"].clone();
    assert_eq!(waits[0]["name"], "scout", "{waits}");
    assert_eq!(waits[0]["host"], "GitHub", "{waits}");
    ended(&hosts, &["github"]);
    assert_eq!(hosts.code(&[])["data"]["waits"], json!([]));
}

/// The makers' servers, with a program in each: `wrong` publishes another sum.
fn makers(hosts: &Hosts, wrong: bool) {
    let there = hosts.there();
    let intel = std::env::consts::ARCH == "x86_64";
    let (gh_arch, twg_arch) = if intel {
        ("amd64", "x64")
    } else {
        ("arm64", "arm64")
    };
    let inside = format!("gh_9.0.1_linux_{gh_arch}");
    let whole = |tool: &str| {
        let body = std::fs::read(common::script_body(&there.bin.join(tool))).unwrap();
        [b"#!/bin/sh\n", &body[..]].concat()
    };
    let (gh, twg) = (whole("gh"), whole("twg"));
    let packed = there.root.join("packed");
    std::fs::create_dir_all(packed.join(&inside).join("bin")).unwrap();
    std::fs::write(packed.join(&inside).join("bin/gh"), gh).unwrap();
    let tar = std::process::Command::new("tar")
        .args(["-czf", "gh.tar.gz", &inside])
        .current_dir(&packed)
        .status();
    assert!(tar.unwrap().success());
    let packed = std::fs::read(packed.join("gh.tar.gz")).unwrap();
    for tool in ["gh", "twg"] {
        std::fs::remove_file(there.bin.join(tool)).unwrap();
    }
    let sum = move |file: &[u8]| match wrong {
        true => "0".repeat(64),
        false => digest(&SHA256, file)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    };
    let log = there.home.join("asked");
    let base = http::serve(there, move |request| {
        let path = request.line.split(' ').nth(1)?.to_owned();
        let mut asked = std::fs::read_to_string(&log).unwrap_or_default();
        asked.push_str(&format!("{path}\n"));
        std::fs::write(&log, asked).unwrap();
        let from = "/github.com/cli/cli/releases";
        let file = format!("{inside}.tar.gz");
        let twg_file = format!("twg-linux-{twg_arch}-v9.0.2");
        let atlassian = "/teamwork-graph.atlassian.com/cli";
        let body = if path == format!("{from}/latest") {
            let to = "Location: https://github.com/cli/cli/releases/tag/v9.0.1\r\n";
            return Some((302, to.to_owned(), Vec::new()));
        } else if path == format!("{from}/download/v9.0.1/{file}") {
            packed.clone()
        } else if path == format!("{from}/download/v9.0.1/gh_9.0.1_checksums.txt") {
            format!("{}  {file}\n", sum(&packed)).into_bytes()
        } else if path == format!("{atlassian}/install") {
            b"DEFAULT_VERSION=\"9.0.2\"\n".to_vec()
        } else if path == format!("{atlassian}/{twg_file}") {
            twg.clone()
        } else if path == format!("{atlassian}/SHA256SUMS-v9.0.2") {
            format!("{}  {twg_file}\n", sum(&twg)).into_bytes()
        } else {
            return Some((404, String::new(), Vec::new()));
        };
        Some((200, String::new(), body))
    });
    // This computer's programs without a gh or twg of its own, as GitHub's runners have one.
    let system = there.root.join("system");
    std::fs::create_dir(&system).unwrap();
    for folder in ["/usr/bin", "/bin"] {
        for entry in std::fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            if entry.file_name() != "gh" && entry.file_name() != "twg" {
                // One in both folders is linked already.
                let _ = std::os::unix::fs::symlink(entry.path(), system.join(entry.file_name()));
            }
        }
    }
    let path = format!("{}:{}", there.bin.display(), system.display());
    let env = format!("export MESA_TEST_BASE_URL={base}\nexport PATH='{path}'\n");
    there.write("more-env", &env);
}

#[test]
fn a_missing_program_is_put_there_after_its_sum_and_its_terms() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "https://bitbucket.org/tide/cove.git",
    );
    makers(&hosts, false);
    assert_eq!(hosts.host("bitbucket")["installed"], false);
    assert_eq!(ended(&hosts, &["bitbucket"])["reason"], "terms");
    assert!(
        !hosts.there().home.join("asked").exists(),
        "downloaded before the terms"
    );
    assert_eq!(ended(&hosts, &["github"])["ok"], true);
    let mut sign_in = SignIn::start(
        &hosts.two,
        &["code", "tide", "--sign-in", "bitbucket", "--agree"],
    );
    assert_eq!(sign_in.next()["type"], "installing");
    assert_eq!(sign_in.next()["type"], "token");
    let own = std::fs::read_dir(hosts.there().home.join(".local/bin")).unwrap();
    let mut own: Vec<_> = own.map(|entry| entry.unwrap().file_name()).collect();
    own.sort();
    assert_eq!(own, ["gh", "twg"]);
}

#[test]
fn a_program_that_is_not_its_makers_is_not_put_there() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "https://bitbucket.org/tide/cove.git",
    );
    makers(&hosts, true);
    assert_eq!(ended(&hosts, &["github"])["reason"], "checksum");
    assert_eq!(
        ended(&hosts, &["bitbucket", "--agree"])["reason"],
        "checksum"
    );
    assert!(!hosts.there().home.join(".local/bin/gh").exists());
    assert!(!hosts.there().home.join(".local/bin/twg").exists());
}
