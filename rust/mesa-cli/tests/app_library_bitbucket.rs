//! A Company library at Bitbucket, whose fake twg answers from files: started, changed by a pull request
//! and taken, with what Bitbucket does not enforce said.

#[allow(dead_code)]
mod common;

use common::company::{CY, Company, SKILL, skill};
use serde_json::{Value, json};

const REPO: &str = "lantern-cove/mesa-library";
/// Each call is a line in `log`; its answer is the file of its first words, and one without is refused.
const TWG: &str = r#"#!/bin/sh
D='[dir]'
echo "$*" >> "$D/log"
case "$1 $2" in 'bitbucket repo'|'bitbucket pull-requests') name="$2-$3" ;; *) name=$1 ;; esac
[ "$3" = branch-restriction ] && name=rules
[ -f "$D/$name" ] || { echo "$name: not found" >&2; exit 1; }
cat "$D/$name"
"#;

struct Bitbucket(Company);

impl Bitbucket {
    fn new() -> Bitbucket {
        let company = Company::empty();
        let host = company.live.root.join("host.git");
        let rewrite = format!(
            "[url \"{}\"]\n\tinsteadOf = https://bitbucket.org/{REPO}\n",
            host.display()
        );
        let config = company.live.read(".gitconfig") + &rewrite;
        company.live.write(".gitconfig", &config);
        let dir = company.fakes();
        std::fs::create_dir_all(&dir).unwrap();
        company
            .live
            .tool("twg", &TWG.replace("[dir]", dir.to_str().unwrap()));
        let bitbucket = Bitbucket(company);
        bitbucket.says(
            "whoami",
            json!({"data": {"accountId": "557058:ada", "name": "Ada <Pebble>"}}),
        );
        bitbucket.says("repo-create", json!({}));
        bitbucket.says("repo-get", json!({"is_private": true}));
        bitbucket.says("rules", json!([]));
        bitbucket.says("pull-requests-query", json!([]));
        bitbucket
    }

    fn says(&self, call: &str, answer: Value) {
        std::fs::write(self.0.fakes().join(call), answer.to_string()).unwrap();
    }

    fn start(&self) -> Value {
        let start = [
            "library",
            "start",
            "lantern-cove",
            "--name",
            "Lantern Cove",
            "--host",
            "bitbucket",
        ];
        self.0.mesa(&start)
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.0.fakes().join("log")).unwrap_or_default()
    }
}

fn who(id: &str) -> Value {
    json!({"account_id": id, "uuid": id, "display_name": id})
}

/// Pull request 4 as Bitbucket has it.
fn pull(state: &str, commit: &str, participants: Value) -> Value {
    json!({"id": 4, "title": "Add more", "state": state, "author": who("ada"), "participants": participants,
        "source": {"commit": {"hash": "bbb"}}, "destination": {"branch": {"name": "main"}},
        "merge_commit": {"hash": commit.get(..12)}, "closed_on": "2026-12-22T10:30:00.1+00:00"})
}

#[test]
fn a_library_at_bitbucket_is_started_changed_and_taken() {
    let at = Bitbucket::new();
    let company = &at.0;
    let started = at.start();
    assert_eq!(started["host"], "Bitbucket", "{started}");
    assert_eq!(started["repository"], format!("bitbucket.org/{REPO}"));
    assert_eq!(started["state"]["asksApproval"], false);
    assert!(
        at.log()
            .contains("repo create mesa-library --workspace lantern-cove --private")
    );
    company.git(&["fetch", "-q", "origin"]);
    let by = company.git(&["log", "-1", "--format=%an %ae", "origin/main"]);
    assert_eq!(by.trim(), "Ada Pebble 557058-ada@bitbucket.invalid");
    let (_, said, _) = company.live.run(&["library", "status"], "", &[]);
    assert!(
        said.contains("Bitbucket does not ask for an approval") && said.contains("Premium"),
        "{said}"
    );

    company.git(&["reset", "-q", "--hard", "origin/main"]);
    let commit = company.push(CY, "Add more", &[(SKILL, &skill("Add 0.5 m."))]);
    at.says("pull-requests-query", json!([{"id": 4}]));
    let approved = json!([{"user": who("cy"), "approved": true, "state": "approved"}]);
    let merged = pull("MERGED", &commit, approved);
    at.says(
        "pull-requests-get",
        json!({"items": [{"ok": true, "data": merged}]}),
    );
    at.says("pull-requests-activity", json!([
        {"pull_request": {"id": 4}, "update": {"date": "2026-12-22T10:00:00.1+00:00", "author": who("ada"), "source": {"commit": {"hash": "bbb"}}}},
        {"pull_request": {"id": 4}, "approval": {"date": "2026-12-22T10:10:00.1+00:00", "user": who("cy")}}]));
    let version = company.takes(2)["version"].clone();
    assert_eq!(
        (&version["approver"], &version["author"], &version["url"]),
        (
            &json!("cy"),
            &json!("ada"),
            &json!(format!("https://bitbucket.org/{REPO}/pull-requests/4"))
        )
    );
    assert!(company.says().contains("0.5 m"));
}

#[test]
fn a_change_is_a_pull_request_there() {
    let at = Bitbucket::new();
    let company = &at.0;
    at.start();
    company.git(&["fetch", "-q", "origin"]);
    company.git(&["reset", "-q", "--hard", "origin/main"]);
    company.push(CY, "Add more", &[(SKILL, &skill("Add 0.5 m."))]);
    company.takes(2);
    let save = format!("--text={}", skill("Add 0.6 m."));
    company.mesa(&["library", "change", "tide-check"]);
    company.mesa(&[
        "library",
        "change",
        "tide-check",
        "--file",
        "SKILL.md",
        &save,
    ]);
    let seen = company.mesa(&["library", "diff", "tide-check"])["id"].clone();
    let propose = [
        "library",
        "propose",
        "tide-check",
        "--why=- Low water",
        "--seen",
        seen.as_str().unwrap(),
    ];
    // An answer without its number is looked up by the branch.
    at.says("pull-requests-create", json!({}));
    at.says("pull-requests-query", json!([{"id": 4}]));
    let sent = company.mesa(&propose);
    assert_eq!(
        sent["url"],
        format!("https://bitbucket.org/{REPO}/pull-requests/4")
    );
    let log = at.log();
    assert!(
        log.contains("--description=- Low water") && log.contains("--dest main"),
        "{log}"
    );
    let stands = |state: &str, participants: Value| {
        at.says("pull-requests-get", pull(state, "", participants));
        company.mesa(&["library", "take"]);
        company.mesa(&["library", "status"])["drafts"][0]["stands"].clone()
    };
    assert_eq!(stands("OPEN", json!([])), "open");
    let own = json!([{"user": who("ada"), "approved": true, "state": "approved"}]);
    assert_eq!(stands("OPEN", own), "open");
    let yes = json!([{"user": who("cy"), "approved": true, "state": "approved"}]);
    assert_eq!(stands("OPEN", yes), "approved");
    let no = json!([{"user": who("cy"), "approved": false, "state": "changes_requested"}]);
    assert_eq!(stands("OPEN", no), "changes");
    assert_eq!(stands("DECLINED", json!([])), Value::Null);
    let told = company.told();
    assert!(told[0].contains("closed"), "{told:?}");
}

#[test]
fn a_bot_is_installed_improved_and_proposed_there() {
    let at = Bitbucket::new();
    let company = &at.0;
    at.start();
    company.git(&["fetch", "-q", "origin"]);
    company.git(&["reset", "-q", "--hard", "origin/main"]);
    let mut bot =
        json!({"kind": "mesa-bot", "version": 1, "name": "gull", "purpose": "Count gulls"});
    company.push(CY, "Add a bot", &[("bots/gull.json", &bot.to_string())]);
    company.takes(2);
    let id = company.mesa(&["library", "bot", "gull"])["id"].clone();
    company.mesa(&["library", "install", "gull", "--seen", id.as_str().unwrap()]);
    bot["purpose"] = json!("Count the gulls twice");
    bot["effort"] = json!("max");
    company.push(CY, "Twice", &[("bots/gull.json", &bot.to_string())]);
    company.takes(3);
    let here = company.mesa(&["bots", "show", "gull"]);
    assert_eq!(
        (&here["purpose"], &here["effort"]),
        (&json!("Count the gulls twice"), &Value::Null)
    );
    company.mesa(&["bots", "set", "gull", "purpose", "Count all birds"]);
    let base = ["library", "propose-bot", "gull", "--parts", "purpose"];
    let look = company.mesa(&[&base[..], &["--check"]].concat());
    at.says("pull-requests-create", json!({}));
    at.says("pull-requests-query", json!([{"id": 4}]));
    let send = [
        "--seen",
        look["id"].as_str().unwrap(),
        "--why",
        "More birds",
    ];
    let sent = company.mesa(&[&base[..], &send].concat());
    assert_eq!(
        sent["url"],
        format!("https://bitbucket.org/{REPO}/pull-requests/4")
    );
    assert_eq!(
        company.mesa(&["library", "bots"])["sent"][0]["url"],
        sent["url"]
    );
}

#[test]
fn nothing_is_started_where_it_cannot_be_told_to_be_private() {
    let at = Bitbucket::new();
    let start = |more: &[&str]| {
        let start = [
            "library",
            "start",
            "lantern-cove",
            "--name",
            "Lantern Cove",
            "--host",
        ];
        at.0.refuses(&[&start[..], more].concat())
    };
    for answer in [json!({"is_private": false}), json!({})] {
        at.says("repo-get", answer);
        assert!(start(&["bitbucket"]).contains("does not say that"));
    }
    std::fs::remove_file(at.0.fakes().join("repo-create")).unwrap();
    assert!(start(&["bitbucket"]).contains("give another with --repository"));
    assert!(start(&["bitbucket", "--signed"]).contains("at GitHub"));
    assert!(start(&["gitlab"]).contains("github or bitbucket"));
    assert_eq!(at.0.mesa(&["library", "status"])["joined"], false);
}
