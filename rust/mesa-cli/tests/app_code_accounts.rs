//! The app cases of a machine with more than one GitHub account (ADR-0057), over stand-ins for SSH, GitHub and
//! gh: `pebble` is the account that was there first and `kelp` the other one.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Instant;

use common::code_hosts::Hosts;
use common::machines::SignIn;
use common::{holding, message, until};
use serde_json::{Value, json};

const KELP: &str = "k3lp-secret";

/// A machine whose projects are at `remotes`, with `reef/kelp` for kelp alone, `tide/cove` for pebble alone and
/// `tide/shared` for both.
fn hosts(lantern_cove: &str, my_app: &str) -> Hosts {
    let hosts = Hosts::new(lantern_cove, my_app);
    hosts.there().write("hosts/github.com/good.kelp", KELP);
    hosts.repository("github.com/tide/cove", &["pebble"]);
    hosts.repository("github.com/reef/kelp", &["kelp"]);
    hosts.repository("github.com/tide/shared", &["pebble", "kelp"]);
    hosts.repository("github.com/tide/hidden", &["nobody"]);
    hosts
}

fn ended(hosts: &Hosts, args: &[&str]) -> Value {
    let args = [&["code", "tide", "--sign-in", "github"], args].concat();
    let mut sign_in = SignIn::start(&hosts.two, &args);
    let last = sign_in.lines.by_ref().map_while(Result::ok).last().unwrap();
    serde_json::from_str(&last).unwrap()
}

/// Signs in pebble, then kelp.
fn both(hosts: &Hosts) {
    assert_eq!(ended(hosts, &[])["ok"], true);
    hosts.there().write("gh.next", "kelp");
    let added = ended(hosts, &["--another"]);
    assert_eq!(added["ok"], true, "{added}");
}

fn two() -> Hosts {
    let hosts = hosts(
        "https://github.com/tide/cove.git",
        "git@github.com:reef/kelp.git",
    );
    both(&hosts);
    hosts
}

fn names(host: &Value) -> Vec<(String, bool)> {
    let all = host["accounts"].as_array().unwrap().iter();
    let mut all: Vec<_> = all
        .map(|one| {
            let name = one["name"].as_str().unwrap().to_owned();
            (name, one["active"] == true)
        })
        .collect();
    all.sort();
    all
}

#[test]
fn each_project_uses_the_account_that_can_read_it() {
    let hosts = hosts(
        "https://github.com/tide/cove.git",
        "git@github.com:reef/kelp.git",
    );
    assert_eq!(ended(&hosts, &[])["ok"], true);
    assert_eq!(hosts.project("my-app")["why"], "no-access");
    hosts.there().write("gh.next", "kelp");
    assert_eq!(ended(&hosts, &["--another"])["ok"], true);

    // Plain git finds the account by itself, before anyone looks at the page.
    hosts.pushes("my-app");
    hosts.pushes("lantern-cove");
    let github = hosts.host("github");
    assert_eq!(github["state"], "signed-in");
    // gh's own active account is the one it was.
    let known = [("kelp".to_owned(), false), ("pebble".to_owned(), true)];
    assert_eq!(names(&github), known);
    assert_eq!(hosts.project("lantern-cove")["account"], "pebble");
    assert_eq!(hosts.project("my-app")["account"], "kelp");
    let log = hosts.there().read("gh.log");
    assert_eq!(log.matches("switch").count(), 1, "{log}");
    let remote = hosts.shell("-c", "my-app", "git config remote.origin.url");
    let remote = String::from_utf8_lossy(&remote.stdout).into_owned();
    assert_eq!(remote, "git@github.com:reef/kelp.git\n");

    // Mesa's pull requests go by it too, each run with its own token.
    hosts.there().json(&["prs", "--json"], &[]);
    let asked = hosts.there().read("gh.api");
    let of = |repo: &str| {
        let line = asked.lines().find(|line| line.contains(repo));
        line.unwrap_or_else(|| panic!("{asked}"))
    };
    assert!(
        of("owner=tide").starts_with("api pebble by token"),
        "{asked}"
    );
    assert!(of("owner=reef").starts_with("api kelp by token"), "{asked}");
    for home in [&hosts.two.mac.home, &hosts.there().home.join(".mesa")] {
        assert_eq!(holding(home, KELP), Vec::<PathBuf>::new());
    }
}

#[test]
fn a_new_repository_finds_its_account_and_one_nobody_reads_ends_with_no_prompt() {
    let hosts = two();
    let run = |line: &str| hosts.shell("-c", "lantern-cove", line);
    let cloned = run("git clone -q https://github.com/reef/kelp.git ../new-clone");
    assert!(cloned.status.success(), "{cloned:?}");
    hosts.repository("github.com/reef/sub", &["kelp"]);
    let sub = run(
        "git -c user.name=Ada -c user.email=ada@example.com commit -q --allow-empty -m Tide && git push -q $HOME/hosts/github.com/reef/sub.git HEAD:main && git submodule add -q https://github.com/reef/sub.git sub",
    );
    assert!(sub.status.success(), "{sub:?}");

    // A name may start with a dot.
    hosts.repository("github.com/reef/.github", &["kelp"]);
    let dots = run("git clone -q https://github.com/reef/.github ../dots");
    assert!(dots.status.success(), "{dots:?}");

    // As LFS asks, for a path below the repository's.
    let mut child = hosts
        .there()
        .command(&["code", "credential", "get"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let asked = "protocol=https\nhost=github.com\npath=reef/kelp.git/info/lfs\n\n";
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(asked.as_bytes()).unwrap();
    drop(stdin);
    let said = child.wait_with_output().unwrap().stdout;
    let said = String::from_utf8(said).unwrap();
    assert_eq!(said, format!("username=kelp\npassword={KELP}\n"));

    let from = Instant::now();
    // With a prompt allowed, so that it is Mesa's answer that ends it.
    let none = run("GIT_TERMINAL_PROMPT=1 git clone -q https://github.com/tide/hidden.git ../none");
    assert!(!none.status.success());
    let words = String::from_utf8_lossy(&none.stderr).into_owned();
    assert!(
        words.contains("no GitHub account of this machine can read tide/hidden"),
        "{words}"
    );
    assert!(from.elapsed().as_secs() < 40);

    // Nor does git wait for a gh that does not answer.
    hosts.there().write("gh.slow", "");
    let from = Instant::now();
    let slow = run("GIT_TERMINAL_PROMPT=1 git clone -q https://github.com/tide/shared.git ../slow");
    let words = String::from_utf8_lossy(&slow.stderr).into_owned();
    assert!(words.contains("did not say which account"), "{words}");
    assert!(from.elapsed().as_secs() < 25);
}

#[test]
fn a_host_that_does_not_answer_is_not_said_to_refuse() {
    let hosts = two();
    hosts.there().write("silent", "");
    assert_eq!(hosts.project("my-app")["why"], "no-answer");
}

#[test]
fn an_account_signed_out_by_hand_leaves_its_projects_to_the_other() {
    let hosts = hosts(
        "https://github.com/tide/shared.git",
        "https://github.com/tide/cove.git",
    );
    both(&hosts);
    hosts.code(&["--use", "lantern-cove", "--account", "kelp"]);
    std::fs::remove_file(hosts.there().home.join("gh/kelp")).unwrap();
    hosts.pushes("lantern-cove");
    let shared = hosts.project("lantern-cove");
    assert_eq!(
        (&shared["ok"], &shared["account"]),
        (&json!(true), &Value::Null)
    );
}

#[test]
fn the_hosts_own_name_in_capitals_stands_for_no_account() {
    let hosts = hosts(
        "git@GitHub.com:tide/shared.git",
        "git@GitHub.com:reef/kelp.git",
    );
    both(&hosts);
    // No peer decides, so it is gh's active one, as for any that both read.
    assert_eq!(hosts.project("lantern-cove")["account"], "pebble");
}

#[test]
fn letters_of_another_size_in_an_address_are_the_same_host() {
    let hosts = hosts("git@GitHub.com:tide/cove.git", "git@Work-GH:reef/kelp.git");
    hosts.two.mac.write("aliases", "Work-GH github.com\n");
    both(&hosts);
    assert_eq!(hosts.project("lantern-cove")["ok"], true);
    assert_eq!(hosts.project("my-app")["account"], "kelp");
    hosts.pushes("lantern-cove");
    hosts.pushes("my-app");
}

#[test]
fn one_that_both_read_uses_the_active_one_until_the_person_says_another() {
    let hosts = hosts(
        "https://github.com/tide/shared.git",
        "https://github.com/reef/kelp.git",
    );
    both(&hosts);
    let shared = hosts.project("lantern-cove");
    assert_eq!(
        (&shared["ok"], &shared["why"], &shared["account"]),
        (&json!(true), &Value::Null, &json!("pebble"))
    );
    let said = hosts.code(&["--use", "my-app", "--account", "pebble"]);
    assert!(message(&said).contains("cannot read reef/kelp"), "{said}");
    let said = hosts.code(&["--use", "lantern-cove", "--account", "dune"]);
    assert!(message(&said).contains("kelp, pebble"), "{said}");
    let used = hosts.code(&["--use", "lantern-cove", "--account", "kelp"]);
    assert_eq!(used["data"]["account"], "kelp", "{used}");
    hosts.pushes("lantern-cove");
    let shared = hosts.project("lantern-cove");
    assert_eq!(
        (&shared["ok"], &shared["account"]),
        (&json!(true), &json!("kelp"))
    );
    // It is chosen again.
    hosts.code(&["--use", "lantern-cove", "--account", "pebble"]);
    assert_eq!(hosts.project("lantern-cove")["account"], "pebble");
}

#[test]
fn a_name_in_the_address_says_which_of_two() {
    let hosts = hosts(
        "https://kelp@github.com/tide/shared.git",
        "https://github.com/reef/kelp.git",
    );
    both(&hosts);
    assert_eq!(hosts.project("lantern-cove")["account"], "kelp");
}

#[test]
fn an_alias_of_the_macs_is_known_by_its_host_and_says_which_of_two() {
    let hosts = hosts(
        "git@github-reef:tide/shared.git",
        "git@github-reef:reef/kelp.git",
    );
    hosts
        .two
        .mac
        .write("aliases", "github-reef github.com\nsecret-key 10.0.0.4\n");
    // As ssh says it of a name it has no host for.
    hosts.there().tool("ssh", "[ \"$1\" = -G ] && { echo \"hostname $3\"; exit 0; }\necho \"ssh: Could not resolve hostname github-reef\" >&2\nexit 255\n");
    // Its host is shown before the sign-in too, with nothing written there.
    let before = hosts.host("github");
    assert_eq!(before["projects"].as_array().unwrap().len(), 2, "{before}");
    assert_eq!(before["projects"][0]["why"], "not-signed-in");
    both(&hosts);
    let shared = hosts.project("lantern-cove");
    assert_eq!(
        (&shared["ok"], &shared["account"]),
        (&json!(true), &json!("kelp")),
        "{shared}"
    );
    hosts.pushes("lantern-cove");
    hosts.pushes("my-app");
    let there = hosts.there();
    let rules = there.read(".mesa/git/github.gitconfig");
    assert!(
        rules.contains("github-reef") && !rules.contains("secret-key"),
        "{rules}"
    );
    // One that this machine's own SSH knows is its own.
    there.tool(
        "ssh",
        "[ \"$1\" = -G ] && { echo 'hostname github.com'; exit 0; }\nexit 255\n",
    );
    hosts.code(&[]);
    assert!(
        !there
            .read(".mesa/git/github.gitconfig")
            .contains("github-reef")
    );
}

#[test]
fn a_name_that_is_not_plain_is_refused() {
    let hosts = two();
    for alias in ["a b=github.com", "-x=github.com", "x=evil.example.com", "x"] {
        let alias = format!("--alias={alias}");
        let said = hosts.there().said(&["code", &alias, "--json"], "", &[]);
        assert!(message(&said).contains("work=github.com"), "{said}");
    }
}

#[test]
fn signing_out_of_one_leaves_the_other() {
    let hosts = two();
    hosts.code(&[]);
    let out = hosts.code(&["--sign-out", "github", "--account", "kelp"]);
    assert_eq!(out["ok"], true, "{out}");
    let github = hosts.host("github");
    assert_eq!(names(&github), [("pebble".to_owned(), true)]);
    assert_eq!(hosts.project("my-app")["why"], "no-access");
    hosts.pushes("lantern-cove");
    let rules = hosts.there().read(".mesa/git/github.gitconfig");
    assert!(!rules.contains("kelp"), "{rules}");
    // And of all that Mesa made.
    assert_eq!(hosts.code(&["--sign-out", "github"])["ok"], true);
    assert_eq!(hosts.host("github")["state"], "not-signed-in");
    assert!(!hosts.there().read(".gitconfig").contains(".mesa/git"));
}

#[test]
fn an_account_signed_in_by_hand_is_the_persons() {
    let hosts = two();
    hosts.there().write("hosts/github.com/good.dune", "dun3");
    hosts.there().write("gh/dune", "dun3");
    let said = hosts.code(&["--sign-out", "github", "--account", "dune"]);
    assert!(message(&said).contains("gh auth logout"), "{said}");
    assert_eq!(hosts.code(&["--sign-out", "github"])["ok"], true);
    let gh = std::fs::read_dir(hosts.there().home.join("gh")).unwrap();
    let left: Vec<_> = gh.map(|one| one.unwrap().file_name()).collect();
    assert_eq!(left, ["dune"]);
}

#[test]
fn a_mesa_that_ended_in_the_middle_puts_the_account_back_at_the_next_look() {
    let hosts = hosts(
        "https://github.com/tide/cove.git",
        "https://github.com/reef/kelp.git",
    );
    assert_eq!(ended(&hosts, &[])["ok"], true);
    let there = hosts.there();
    there.write("gh.next", "kelp");
    there.write("crash", "");
    ended(&hosts, &["--another"]);
    until("kelp is signed in", || {
        there.read("gh.active").trim() == "kelp"
    });
    std::fs::remove_file(there.home.join("crash")).unwrap();
    let github = hosts.host("github");
    let known = [("kelp".to_owned(), false), ("pebble".to_owned(), true)];
    assert_eq!(names(&github), known, "{github}");
    assert_eq!(hosts.project("my-app")["account"], "kelp");

    // The person's own switch since then is theirs.
    there.write("hosts/github.com/good.dune", "dun3");
    there.write("gh.next", "dune");
    there.write("crash", "");
    ended(&hosts, &["--another"]);
    until("dune is signed in", || {
        there.read("gh.active").trim() == "dune"
    });
    std::fs::remove_file(there.home.join("crash")).unwrap();
    there.write("gh.active", "kelp");
    hosts.code(&[]);
    assert_eq!(there.read("gh.active").trim(), "kelp");

    // One that had ended and signs in again is a new one too.
    there.write("gh/dune", "old");
    there.write("crash", "");
    ended(&hosts, &["--another"]);
    until("dune is signed in again", || {
        there.read("gh.active").trim() == "dune"
    });
    std::fs::remove_file(there.home.join("crash")).unwrap();
    hosts.code(&[]);
    assert_eq!(there.read("gh.active").trim(), "kelp");
}

#[test]
fn the_same_account_again_and_an_old_gh_say_so() {
    let hosts = two();
    assert_eq!(ended(&hosts, &["--another"])["reason"], "same");
    assert_eq!(hosts.there().read("gh.active").trim(), "pebble");
    hosts.there().write("gh.old", "");
    assert_eq!(ended(&hosts, &["--another"])["reason"], "old");
}

#[test]
fn a_machine_signed_in_before_gets_the_new_rules_without_a_sign_in() {
    let hosts = hosts(
        "ssh://git@ssh.github.com:443/tide/cove.git",
        "https://github.com/tide/cove.git",
    );
    let there = hosts.there();
    there.write("gh/pebble", "g00d-secret");
    there.write("gh.active", "pebble");
    // What Mesa wrote for it until then.
    let gh = there.bin.join("gh");
    let file = there.home.join(".mesa/git/github.gitconfig");
    there.write(
        ".mesa/git/github.gitconfig",
        &format!(
            "[credential \"https://github.com\"]\n\thelper = \n\thelper = !'{}' auth git-credential\n[url \"https://github.com/\"]\n\tinsteadOf = git@github.com:\n[mesa]\n\tlogin = true\n",
            gh.display()
        ),
    );
    there.write(
        ".gitconfig",
        &format!("[include]\n\tpath = {}\n", file.display()),
    );
    assert_eq!(hosts.host("github")["state"], "signed-in");
    hosts.pushes("lantern-cove");
    assert!(!hosts.two.mac.home.join("opened").exists());
    // And Mesa still knows that the login is its own.
    assert_eq!(hosts.code(&["--sign-out", "github"])["ok"], true);
    assert!(!there.home.join("gh/pebble").exists());
}

#[test]
fn which_of_two_an_earlier_mesa_signed_in_is_not_guessed() {
    let hosts = two();
    let there = hosts.there();
    let file = ".mesa/git/github.gitconfig";
    let rules = there.read(file);
    let start = rules.find("[mesa]").unwrap();
    there.write(
        file,
        &format!("{}[mesa]\n\tlogin = true\n", &rules[..start]),
    );
    let said = hosts.code(&["--sign-out", "github"]);
    assert!(message(&said).contains("gh auth logout"), "{said}");
    std::fs::remove_file(there.home.join("gh/pebble")).unwrap();
    there.write("gh.active", "kelp");
    hosts.code(&[]);
    assert_eq!(hosts.code(&["--sign-out", "github"])["ok"], true);
    assert!(there.home.join("gh/kelp").exists());
}

#[test]
fn accounts_that_gh_had_before_are_each_used_from_the_first_sign_in() {
    let hosts = hosts(
        "https://github.com/tide/cove.git",
        "https://github.com/reef/kelp.git",
    );
    let there = hosts.there();
    there.write("gh/pebble", "g00d-secret");
    there.write("gh/kelp", KELP);
    there.write("gh.active", "pebble");
    assert_eq!(ended(&hosts, &[])["ok"], true);
    hosts.pushes("my-app");
    hosts.pushes("lantern-cove");
}

#[test]
fn an_account_that_ended_keeps_its_repositories() {
    let hosts = hosts(
        "https://github.com/tide/shared.git",
        "https://github.com/tide/cove.git",
    );
    both(&hosts);
    hosts.code(&["--use", "lantern-cove", "--account", "kelp"]);
    hosts.there().write("gh/kelp", "0ld-secret");
    let shared = hosts.project("lantern-cove");
    assert_eq!(
        (&shared["why"], &shared["account"]),
        (&json!("ended"), &json!("kelp"))
    );
    hosts.there().write("gh/kelp", KELP);
    hosts.pushes("lantern-cove");
    assert_eq!(hosts.project("lantern-cove")["account"], "kelp");
}

#[test]
fn a_helper_of_the_machines_own_stays_the_one_for_what_it_reads() {
    let hosts = hosts(
        "https://github.com/tide/cove.git",
        "https://github.com/reef/kelp.git",
    );
    let there = hosts.there();
    let own = "[credential \"https://github.com\"]\n\thelper = \"!echo used >> $HOME/own; printf 'username=pebble\\\\npassword=g00d-secret\\\\n' #\"\n";
    there.write(".gitconfig", own);
    there.write("gh/pebble", "g00d-secret");
    there.write("gh.active", "pebble");
    there.write("gh.next", "kelp");
    assert_eq!(ended(&hosts, &["--another"])["ok"], true);
    assert_eq!(hosts.project("lantern-cove")["ok"], true);
    assert_eq!(hosts.project("my-app")["account"], "kelp");
    hosts.pushes("my-app");
    // Pull requests need an account for it, and git does not.
    let prs = hosts.shell("-c", "my-app", "mesa prs --json");
    let asked = there.read("gh.api");
    assert!(asked.contains("owner=tide"), "{asked} {prs:?}");
    std::fs::remove_file(there.home.join("own")).unwrap();
    hosts.pushes("lantern-cove");
    assert!(there.read("own").contains("used"));
    let rules = there.read(".mesa/git/github.gitconfig");
    assert!(
        !rules.contains("[credential \"https://github.com\"]"),
        "{rules}"
    );
    assert!(there.read(".gitconfig").starts_with(own));
}

#[test]
fn gh_in_a_projects_folder_uses_its_account_and_the_active_one_stays() {
    let hosts = two();
    let home = &hosts.there().home;
    let first = home.join(".mesa/git/bin");
    let gh = |project: &str, before: &str| {
        let line = format!(
            "{before} PATH='{}':\"$PATH\" gh api graphql",
            first.display()
        );
        hosts.shell("-c", project, &line)
    };
    let last = || {
        let log = hosts.there().read("gh.api");
        log.lines().last().unwrap_or_default().to_owned()
    };
    let log = hosts.there().read("gh.log");
    for (project, account) in [("lantern-cove", "pebble"), ("my-app", "kelp")] {
        let ran = gh(project, "");
        assert!(ran.status.success(), "{project}: {ran:?}");
        assert!(
            last().starts_with(&format!("api {account} by token")),
            "{}",
            last()
        );
    }
    // A token the person gave goes before.
    gh("my-app", "GH_TOKEN=g00d-secret");
    assert!(last().starts_with("api pebble by token"), "{}", last());
    // No account is switched to, and no token is kept or shown.
    assert_eq!(hosts.there().read("gh.active").trim(), "pebble");
    assert_eq!(hosts.there().read("gh.log"), log);
    assert_eq!(holding(&home.join(".mesa"), KELP), Vec::<PathBuf>::new());
    // One that no account reads is said, and gh is its own there: much of it is not about the folder.
    let hidden = "https://github.com/tide/hidden.git";
    hosts.there().git(
        &hosts.folder("my-app"),
        &["remote", "set-url", "origin", hidden],
    );
    let ran = gh("my-app", "");
    let why = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(
        ran.status.success() && why.contains("tide/hidden"),
        "{ran:?}"
    );
    assert!(!last().contains("by token"), "{}", last());
    // With another HOME it still finds the real one, not itself.
    let ran = gh("my-app", "timeout 20 env HOME=/nowhere");
    let why = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(
        ran.status.code() != Some(124) && !why.contains("not installed"),
        "{ran:?}"
    );
    // With one account gh is its own again.
    hosts.code(&["--sign-out", "github", "--account", "kelp"]);
    assert!(!first.join("gh").exists());
}

#[test]
fn a_gh_of_the_persons_own_is_never_replaced() {
    let hosts = hosts(
        "https://github.com/tide/cove.git",
        "git@github.com:reef/kelp.git",
    );
    hosts
        .there()
        .write(".local/bin/gh", "#!/bin/sh\necho mine\n");
    both(&hosts);
    assert!(hosts.there().read(".local/bin/gh").contains("mine"));
}
