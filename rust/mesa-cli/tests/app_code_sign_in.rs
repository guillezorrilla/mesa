//! The app cases of a machine's sign-in to GitHub and Bitbucket (ADR-0057), over stand-ins for SSH, both
//! hosts and their programs.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;

use common::code_hosts::{GITHUB, Hosts};
use common::machines::SignIn;
use common::{holding, message};
use serde_json::{Value, json};

/// What the person pastes.
const TOKEN: &str = "ada@example.com g00d-secret";
const TOKENS: &str = "https://id.atlassian.com/manage-profile/security/api-tokens";

fn start(hosts: &Hosts, host: &str) -> SignIn {
    SignIn::start(&hosts.two, &["code", "tide", "--sign-in", host])
}

fn end(ok: bool, reason: Value) -> Value {
    json!({"type": "end", "ok": ok, "reason": reason})
}

/// Follows a sign-in to its end, with `token` for each one it asks.
fn finished(mut sign_in: SignIn, token: &str) -> Value {
    loop {
        let line = sign_in.next();
        match line["type"].as_str() {
            Some("token") => sign_in.code(token),
            Some("end") => return line,
            _ => {}
        }
    }
}

#[test]
fn github_works_in_every_shell_after_its_sign_in_and_is_taken_back_whole() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "git@github.com:tide/cove.git",
    );
    hosts
        .there()
        .write(".gitconfig", "[alias]\n\tst = status\n");
    assert_eq!(hosts.host("github")["state"], "not-signed-in");
    let mut sign_in = start(&hosts, "github");
    let page = json!({"type": "page", "url": GITHUB, "code": "3199-BD75"});
    assert_eq!(sign_in.next(), page);
    assert_eq!(hosts.two.mac.read("opened"), format!("{GITHUB}\n"));
    assert_eq!(sign_in.next()["type"], "checking");
    assert_eq!(sign_in.next(), end(true, Value::Null));
    assert!(hosts.there().read("gh.log").contains("--scopes workflow"));

    let named = hosts.code(&[
        "--commit-name",
        "Ada Reef",
        "--commit-email",
        "ada@example.com",
    ]);
    assert_eq!(named["data"]["name"], "Ada Reef", "{named}");
    hosts.pushes("lantern-cove");
    hosts.pushes("my-app");
    let github = hosts.host("github");
    assert_eq!(
        (&github["state"], &github["account"]),
        (&json!("signed-in"), &json!("pebble"))
    );
    for project in github["projects"].as_array().unwrap() {
        assert_eq!(project["ok"], true, "{github}");
    }
    // The remotes are as they were.
    let remote = hosts.shell("-c", "my-app", "git config remote.origin.url");
    assert_eq!(
        String::from_utf8_lossy(&remote.stdout),
        "git@github.com:tide/cove.git\n"
    );
    assert_eq!(
        holding(&hosts.two.mac.home, "g00d-secret"),
        Vec::<PathBuf>::new()
    );

    assert_eq!(hosts.code(&["--sign-out", "github"])["ok"], true);
    let left = hosts.there().read(".gitconfig");
    assert!(
        left.contains("st = status") && !left.contains(".mesa/git"),
        "{left}"
    );
    assert!(!hosts.there().home.join("gh/pebble").exists());
    assert_eq!(hosts.host("github")["state"], "not-signed-in");
}

#[test]
fn bitbucket_takes_an_email_and_a_token_that_are_tried_first() {
    let hosts = Hosts::new(
        "https://ada@bitbucket.org/tide/cove.git",
        "ssh://git@bitbucket.org/tide/cove.git",
    );
    let mut sign_in = start(&hosts, "bitbucket");
    let token = sign_in.next();
    assert_eq!(token["type"], "token");
    // What the token is to be is chosen on the page, from the same list that is shown.
    let page = token["url"].as_str().unwrap().to_owned();
    assert!(page.starts_with(&format!("{TOKENS}?")), "{page}");
    assert!(page.contains("appId=bitbucket"), "{page}");
    let chosen = page.split_once("selectedScopes=").unwrap().1;
    let scopes = token["scopes"].to_string();
    let plain = [
        ("%5B", "["),
        ("%22", "\""),
        ("%3A", ":"),
        ("%2C", ","),
        ("%5D", "]"),
    ];
    let chosen = plain
        .iter()
        .fold(chosen.to_owned(), |all, (from, to)| all.replace(from, to));
    assert_eq!(chosen, scopes);
    assert_eq!(token["scopes"][1], "read:workspace:bitbucket");
    assert_eq!(token["uses"][1], "to know which pull requests are yours");
    // Of another person, wrong, alone, and one that may not do all of it.
    for wrong in [
        "kelp@example.com g00d-secret",
        "ada@example.com wr0ng-secret",
        "g00d-secret",
    ] {
        sign_in.code(wrong);
        assert_eq!(sign_in.next()["type"], "checking");
        let again = json!({"type": "again", "lacks": null});
        assert_eq!(sign_in.next(), again, "{wrong}");
    }
    for lacks in ["pullrequest", "workspace"] {
        hosts.there().write("lacks", lacks);
        sign_in.code(TOKEN);
        assert_eq!(sign_in.next()["type"], "checking");
        let scope = format!("read:{lacks}:bitbucket");
        assert_eq!(sign_in.next()["lacks"], scope);
    }
    hosts.there().write("scopeless", "");
    sign_in.code(TOKEN);
    assert_eq!(sign_in.next()["type"], "checking");
    assert_eq!(sign_in.next()["lacks"], "scopes");
    std::fs::remove_file(hosts.there().home.join("scopeless")).unwrap();
    for secret in ["wr0ng-secret", "g00d-secret"] {
        let there = holding(&hosts.there().home.join(".mesa"), secret);
        assert_eq!(there, Vec::<PathBuf>::new());
    }
    hosts.there().write("lacks", "");
    sign_in.code(TOKEN);
    assert_eq!(sign_in.next()["type"], "checking");
    assert_eq!(sign_in.next(), end(true, Value::Null));
    assert_eq!(hosts.two.mac.read("opened"), format!("{page}\n"));
    // Pull requests are read with no Atlassian login.
    let prs = hosts.there().json(&["prs", "--json"], &[]);
    assert_eq!(prs["data"]["problems"], json!([]), "{prs}");
    assert_eq!(prs["data"]["blocked"], json!([]), "{prs}");

    hosts.code(&[
        "--commit-name",
        "Ada Reef",
        "--commit-email",
        "ada@example.com",
    ]);
    hosts.pushes("lantern-cove");
    hosts.pushes("my-app");
    assert_eq!(hosts.host("bitbucket")["state"], "signed-in");
    assert_eq!(
        holding(&hosts.two.mac.home, "g00d-secret"),
        Vec::<PathBuf>::new()
    );

    // Weeks later the token has ended: the check says so, and only the token is asked for again.
    hosts.good("bitbucket.org", "new-secret");
    let ended = hosts.host("bitbucket");
    assert_eq!(ended["state"], "ended", "{ended}");
    assert_eq!(ended["projects"][0]["why"], "ended", "{ended}");
    let mut again = start(&hosts, "bitbucket");
    assert_eq!(again.next()["type"], "token");
    again.code("ada@example.com new-secret");
    assert_eq!(finished(again, ""), end(true, Value::Null));
    hosts.pushes("my-app");
    assert_eq!(hosts.code(&["--sign-out", "bitbucket"])["ok"], true);
    assert_eq!(
        holding(&hosts.there().home.join(".mesa"), "new-secret"),
        Vec::<PathBuf>::new()
    );
}

#[test]
fn the_atlassian_login_is_an_extra_that_gives_twg_the_token() {
    let hosts = Hosts::new(
        "https://bitbucket.org/tide/cove.git",
        "https://bitbucket.org/tide/cove.git",
    );
    let signed = finished(start(&hosts, "bitbucket"), TOKEN);
    assert_eq!(signed, end(true, Value::Null));
    assert_eq!(hosts.host("bitbucket")["extra"], false);
    assert!(!hosts.there().home.join("twg.token").exists());
    hosts.there().write(
        "sites",
        "◆  Choose a site\n│  ● kelp.example\n│  ○ tide.example\n└\n",
    );
    let extra = ["code", "tide", "--sign-in", "bitbucket", "--atlassian"];
    let mut sign_in = SignIn::start(&hosts.two, &extra);
    assert_eq!(sign_in.next()["code"], "D841-C7CA");
    let sites = json!({"type": "choose", "names": ["kelp.example", "tide.example"]});
    assert_eq!(sign_in.next(), sites);
    sign_in.code("dune.example");
    assert_eq!(sign_in.next()["type"], "again");
    sign_in.code("tide.example");
    assert_eq!(sign_in.next()["type"], "checking");
    assert_eq!(sign_in.next(), end(true, Value::Null));
    assert_eq!(hosts.there().read("typed"), "1b5b420a");
    // The token is twg's own now, for one a person or an agent types.
    assert_eq!(hosts.there().read("twg.token"), "g00d-secret");
    assert_eq!(hosts.host("bitbucket")["extra"], true);

    // Without that login all but the extra goes on.
    hosts.there().write("twg.ended", "");
    let without = hosts.host("bitbucket");
    assert_eq!(
        (&without["state"], &without["extra"]),
        (&json!("signed-in"), &json!(false))
    );
    std::fs::remove_file(hosts.there().home.join("twg.ended")).unwrap();
    // A new token is given to twg too.
    hosts.good("bitbucket.org", "new-secret");
    let renewed = finished(start(&hosts, "bitbucket"), "ada@example.com new-secret");
    assert_eq!(renewed, end(true, Value::Null));
    assert_eq!(hosts.there().read("twg.token"), "new-secret");
    assert_eq!(hosts.host("bitbucket")["extra"], true);
    assert_eq!(hosts.code(&["--sign-out", "bitbucket"])["ok"], true);
    assert!(!hosts.there().home.join("twg.token").exists());
}

#[test]
fn every_address_of_a_host_works_with_plain_git() {
    let hosts = Hosts::new(
        "git@ssh.bitbucket.org:tide/cove.git",
        "ssh://git@altssh.bitbucket.org:443/tide/cove.git",
    );
    let signed = finished(start(&hosts, "bitbucket"), TOKEN);
    assert_eq!(signed, end(true, Value::Null));
    hosts.pushes("my-app");
    for remote in [
        "git@ssh.bitbucket.org:tide/cove.git",
        "ssh://git@ssh.bitbucket.org/tide/cove.git",
        "ssh://git@bitbucket.org:22/tide/cove.git",
        "git@altssh.bitbucket.org:tide/cove.git",
    ] {
        let set = format!("git remote set-url origin {remote}");
        assert!(hosts.shell("-c", "lantern-cove", &set).status.success());
        hosts.pushes("lantern-cove");
        let kept = hosts.shell("-c", "lantern-cove", "git config remote.origin.url");
        assert_eq!(String::from_utf8_lossy(&kept.stdout).trim(), remote);
    }
}

#[test]
fn the_token_is_given_to_git_for_bitbucket_over_https_alone() {
    let hosts = Hosts::new(
        "https://bitbucket.org/tide/cove.git",
        "https://github.com/tide/cove.git",
    );
    assert_eq!(
        finished(start(&hosts, "bitbucket"), TOKEN),
        end(true, Value::Null)
    );
    let answer = |operation: &str, asked: &str| {
        let mut command = hosts.there().command(&["code", "credential", operation]);
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(asked.as_bytes())
            .unwrap();
        String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
    };
    let own = "protocol=https\nhost=bitbucket.org\n\n";
    assert!(answer("get", own).ends_with("password=g00d-secret\n"));
    assert_eq!(answer("erase", own), "");
    for other in [
        "protocol=http\nhost=bitbucket.org\n\n",
        "protocol=https\nhost=bitbucket.org.example.com\n\n",
        "protocol=https\nhost=bitbucket.org:8443\n\n",
        "protocol=https\nhost=github.com\n\n",
        "",
    ] {
        assert_eq!(answer("get", other), "", "{other}");
    }
}

#[test]
fn a_sign_in_that_does_not_end_well_says_why_and_sets_nothing() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "https://bitbucket.org/tide/cove.git",
    );
    hosts.there().write("refuse", "");
    assert_eq!(
        finished(start(&hosts, "github"), ""),
        end(false, json!("refused"))
    );
    hosts
        .there()
        .write("gh.page", "https://github.com.example.com/login/device");
    std::fs::remove_file(hosts.two.mac.home.join("opened")).unwrap();
    assert_eq!(
        finished(start(&hosts, "github"), ""),
        end(false, json!("no-page"))
    );
    assert!(!hosts.two.mac.home.join("opened").exists());
    // The connection drops.
    hosts.there().write("gh.page", GITHUB);
    hosts.two.mode("drop");
    assert_eq!(
        finished(start(&hosts, "github"), ""),
        end(false, json!("lost"))
    );
    hosts.two.answers();
    assert!(!hosts.there().home.join(".mesa/git").exists());
    assert!(!hosts.there().home.join(".gitconfig").exists());
    // A question Mesa has no answer for, in the extra: what came before it holds.
    hosts.there().write("sites", "◆  Your site\n│  _\n└\n");
    let extra = ["code", "tide", "--sign-in", "bitbucket", "--atlassian"];
    let asks = finished(SignIn::start(&hosts.two, &extra), TOKEN);
    assert_eq!(asks, end(false, json!("asks")));
    let bitbucket = hosts.host("bitbucket");
    assert_eq!(
        (&bitbucket["state"], &bitbucket["extra"]),
        (&json!("signed-in"), &json!(false))
    );
}

#[test]
fn only_a_person_signs_a_machine_in_and_only_from_its_mac() {
    let hosts = Hosts::new(
        "https://github.com/tide/cove.git",
        "https://github.com/tide/cove.git",
    );
    let mac = &hosts.two.mac;
    let args = ["machines", "code", "tide", "--sign-in", "github", "--json"];
    let said = mac.said(&args, "", &[("MESA_SESSION_ID", "ab12cd34")]);
    assert!(message(&said).contains("a person's to do"), "{said}");
    let there = ["--machine", "tide", "code", "sign-in", "github", "--json"];
    let said = mac.said(&there, "", &[]);
    assert!(message(&said).contains("mesa machines code tide"), "{said}");
    let said = mac.said(&["code", "--json"], "", &[]);
    assert!(message(&said).contains("Linux machine"), "{said}");
}
