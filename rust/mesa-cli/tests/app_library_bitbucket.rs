//! A Company library at Bitbucket, whose fake twg answers from files: started, changed by a pull request
//! and taken, with what Bitbucket does not enforce said.

use crate::common;

use common::company::{CY, Company, SKILL, skill};
use serde_json::{Value, json};

const REPO: &str = "lantern-cove/mesa-library";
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
        company.has_twg();
        Bitbucket(company)
    }

    fn says(&self, call: &str, answer: Value) {
        self.0.twg_says(call, answer);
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
        self.0.twg_asked()
    }
}

fn who(id: &str) -> Value {
    json!({"account_id": id, "uuid": id, "display_name": id})
}

/// Pull request 4 as twg gives it: one that is merged names who merged it, and no moment.
fn pull(state: &str, commit: &str, participants: Value) -> Value {
    json!({"id": 4, "created_on": "2026-12-22T10:00:00.1+00:00", "updated_on": "2026-12-22T10:30:01.1+00:00", "closed_by": who("ada"), "title": "Add more", "state": state, "author": who("ada"), "participants": participants,
        "source": {"commit": {"hash": "bbb"}}, "destination": {"branch": {"name": "main"}},
        "merge_commit": {"hash": commit.get(..12)}})
}

/// The log of pull request 4: pushed by Ada, approved by Cy and merged by Ada.
fn log_of_four() -> Value {
    let update = |at: &str, state: &str| {
        json!({"pull_request": {"id": 4}, "update": {"date": format!("2026-12-22T10:{at}:00.1+00:00"), "state": state,
            "author": who("ada"), "source": {"commit": {"hash": "bbb"}}}})
    };
    json!([
        update("30", "MERGED"),
        {"pull_request": {"id": 4}, "approval": {"date": "2026-12-22T10:10:00.1+00:00", "user": who("cy")}},
        update("00", "OPEN"),
    ])
}

/// What twg answers when it is asked about several at once, or one.
fn items(data: Value) -> Value {
    json!({"items": [{"input": "4", "ok": true, "data": data}], "summary": {"requested": 1}, "partial": false})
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
    at.says("pull-requests-get", items(merged));
    at.says("pull-requests-activity", items(log_of_four()));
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
fn a_missing_bitbucket_pull_request_keeps_the_other_library_merges() {
    let at = Bitbucket::new();
    let company = &at.0;
    at.start();
    company.git(&["fetch", "-q", "origin"]);
    company.git(&["reset", "-q", "--hard", "origin/main"]);
    let commit = company.push(CY, "Local subject", &[(SKILL, &skill("Add 0.5 m."))]);
    at.says("pull-requests-query", json!([{"id": 5}, {"id": 4}]));
    let approved = json!([{"user": who("cy"), "approved": true}]);
    let merged = pull("MERGED", &commit, approved);
    let missing = json!({"input": "5", "ok": false, "error": {"message": "Gone"}});
    let batch = json!({"partial": true, "items": [
        missing, {"input": "4", "ok": true, "data": merged}
    ]});
    at.says("pull-requests-get", batch.clone());
    at.says("pull-requests-activity", items(log_of_four()));

    let taken = company.takes(2);
    assert_eq!(taken["version"]["approver"], "cy", "{taken}");
    let history = ["library", "history", "tide-check"];
    let all = company.mesa(&history);
    let version = &all["versions"][0];
    assert_eq!(version["title"], "Add more");
    assert_eq!(version["author"], "ada");
    assert_eq!(version["approver"], "cy");
    assert_eq!(
        version["url"],
        format!("https://bitbucket.org/{REPO}/pull-requests/4")
    );
    let why = "Could not read #5. Mesa tries again at the next read.";
    assert_eq!(taken["missing"], why);
    assert!(taken.get("problem").is_none());
    assert_eq!(company.takes(2)["missing"], why);
    assert_eq!(company.mesa(&["library", "status"])["missing"], why);
    assert_eq!(all["missing"], why);
    let (_, text, _) = company.live.run(&history, "", &[]);
    assert_eq!(
        text.lines()
            .filter(|line| line.contains('#'))
            .collect::<Vec<_>>(),
        [why]
    );
    assert!(!text.contains('{'), "{text}");
    assert!(at.log().contains("pull-requests activity 4 --limit"));

    let mut limited = batch;
    limited["items"][0]["error"]["statusCode"] = json!(429);
    at.says("pull-requests-get", limited);
    let asked = at.log();
    let wait = company.mesa(&history);
    assert_eq!(wait["versions"][0]["url"], version["url"]);
    assert!(
        wait["missing"]
            .as_str()
            .unwrap()
            .contains("asks Mesa to wait")
    );
    assert!(!at.log()[asked.len()..].contains("activity"));

    let mut other = pull("MERGED", "0123456789ab", json!([]));
    other["id"] = json!(5);
    at.says(
        "pull-requests-get",
        json!({"items": [
            {"ok": true, "data": other}, {"ok": true, "data": merged}
        ]}),
    );
    at.says(
        "pull-requests-activity",
        json!({"partial": true, "items": [
            missing, {"ok": true, "data": log_of_four()}
        ]}),
    );
    let partial = company.mesa(&history);
    assert_eq!(partial["versions"][0]["approver"], "cy");
    assert_eq!(
        partial["missing"],
        "Could not read Bitbucket pull request activity."
    );
    at.says("pull-requests-activity", items(log_of_four()));

    at.says(
        "pull-requests-get",
        json!({"partial": true, "items": [missing, {"input": "4", "ok": false}]}),
    );
    let none = company.mesa(&history);
    assert_eq!(none["versions"][0]["title"], "Local subject");
    assert_eq!(
        none["missing"],
        "Could not read #4, #5. Mesa tries again at the next read."
    );

    at.says("pull-requests-query", json!([{"id": 4}]));
    at.says("pull-requests-get", json!({"data": merged}));
    let again = company.mesa(&history);
    assert_eq!(again["versions"][0], *version);
    assert!(again.get("missing").is_none());
    assert!(company.takes(2).get("missing").is_none());

    std::fs::remove_file(company.fakes().join("pull-requests-activity")).unwrap();
    let no_log = company.mesa(&history);
    assert_eq!(no_log["versions"][0]["url"], version["url"]);
    assert!(no_log["versions"][0]["approver"].is_null());
    assert_eq!(
        no_log["missing"],
        "Could not read Bitbucket pull request activity."
    );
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

/// Bitbucket keeps the branch of a pull request that was declined.
#[test]
fn the_branch_of_a_proposal_that_a_newer_one_replaced_is_removed() {
    let at = Bitbucket::new();
    let company = &at.0;
    at.start();
    company.git(&["fetch", "-q", "origin"]);
    company.git(&["reset", "-q", "--hard", "origin/main"]);
    company.push(CY, "Add more", &[(SKILL, &skill("Add 0.5 m."))]);
    company.takes(2);
    company.mesa(&["library", "change", "tide-check"]);
    // The branches there after one more proposal, which twg says is number `number`.
    let propose = |number: u64, text: &str| {
        let save = format!("--text={}", skill(text));
        let change = ["library", "change", "tide-check", "--file", "SKILL.md"];
        company.mesa(&[&change[..], &[&save]].concat());
        let seen = company.mesa(&["library", "diff", "tide-check"])["id"].clone();
        let propose = [
            "library",
            "propose",
            "tide-check",
            "--why=Low water",
            "--seen",
        ];
        at.says("pull-requests-create", json!({"id": number}));
        company.mesa(&[&propose[..], &[seen.as_str().unwrap()]].concat());
        let there = company.git(&["ls-remote", "--heads", "origin", "mesa/*"]);
        let names = there.lines().filter_map(|l| l.split_once("refs/heads/"));
        names.map(|(_, name)| name.to_owned()).collect::<Vec<_>>()
    };
    at.says("pull-requests-decline", json!({}));
    let made_from = |branch: &str| {
        let mut old = pull("DECLINED", "", json!([]));
        old["source"]["branch"] = json!({"name": branch});
        at.says("pull-requests-get", items(old));
    };
    let first = propose(4, "Add 0.6 m.");
    assert_eq!(first.len(), 1, "{first:?}");
    made_from(&first[0]);
    let second = propose(5, "Add 0.7 m.");
    assert!(second.len() == 1 && second != first, "{second:?}");

    // Somebody pushed to this one, so it is not Mesa's alone.
    company.git(&["fetch", "-q", "origin", &second[0]]);
    company.git(&["checkout", "-q", "FETCH_HEAD"]);
    company.git(&["commit", "-q", "--allow-empty", "-m", "Mine too"]);
    let to = format!("HEAD:refs/heads/{}", second[0]);
    company.git(&["push", "-q", "origin", &to]);
    made_from(&second[0]);
    let third = propose(6, "Add 0.8 m.");
    assert!(third.len() == 2 && third.contains(&second[0]), "{third:?}");

    // Nor is one with another name, or one that is still open.
    company.git(&["push", "-q", "origin", "HEAD:refs/heads/mesa/mine"]);
    made_from("mesa/mine");
    let fourth = propose(7, "Add 0.9 m.");
    assert!(
        fourth.len() == 4 && fourth.contains(&"mesa/mine".into()),
        "{fourth:?}"
    );
    let newest = fourth
        .iter()
        .find(|b| !third.contains(b) && *b != "mesa/mine");
    made_from(newest.unwrap());
    std::fs::remove_file(company.fakes().join("pull-requests-decline")).unwrap();
    assert_eq!(propose(8, "Add 1.1 m.").len(), 5);
}

#[test]
fn what_twg_lacks_is_said_once_with_what_to_do() {
    let at = Bitbucket::new();
    let start = |look: &[&str]| {
        let start = [
            "library",
            "start",
            "lantern-cove",
            "--name=Lantern Cove",
            "--host=bitbucket",
        ];
        at.0.refuses(&[&start[..], look].concat())
    };
    // In twg's own words, which name the token when it is the sign-in that is missing.
    let token = "Error: Bitbucket authentication failed.\n\nYour Bitbucket token is missing or invalid. Run `twg setup bitbucket` to set one up.\n\n  Bitbucket Cloud commands require a separate Bitbucket API token.\n  Run: twg setup bitbucket\n";
    let out = "Error: Authentication failed.\n\nYou're not signed in. Run `twg login` to authenticate with your Atlassian account.\n";
    let fails = |call: &str, said: &str| {
        std::fs::write(at.0.fakes().join(call), format!("!{said}")).unwrap();
    };
    fails("repo-create", token);
    let said = start(&[]);
    assert!(said.contains("twg has no token for Bitbucket"), "{said}");
    assert_eq!(said.matches("twg setup bitbucket").count(), 1, "{said}");
    assert!(!said.contains("--repository"), "{said}");
    fails("whoami", out);
    let said = start(&["--look"]);
    assert!(
        said.contains("not signed in") && said.contains("Jira or Confluence"),
        "{said}"
    );
    assert_eq!(said.matches("twg login").count(), 1, "{said}");
    // A repository is looked at before anybody asks who is signed in.
    fails("repo-get", token);
    let look = [
        "library",
        "look",
        "https://bitbucket.org/lantern-cove/mesa-library",
    ];
    at.0.push(CY, "Add a skill", &[(SKILL, &skill("Add 0.5 m."))]);
    let said = at.0.refuses(&look);
    assert!(said.contains("not signed in to Atlassian"), "{said}");
    // What it says of anything else is its own, and ends with a whole word.
    let long = "Bitbucket denied this request. ".to_owned()
        + &"Then run: twg setup bitbucket. ".repeat(20);
    fails("repo-get", &long);
    let said = at.0.refuses(&look);
    let said = said.trim_end_matches('.');
    assert!(said.contains("denied this request"), "{said}");
    let last = said.rsplit(' ').next().unwrap();
    assert!(
        ["Then", "run:", "twg", "setup", "bitbucket"].contains(&last),
        "{said}"
    );
    std::fs::remove_file(at.0.live.bin.join("twg")).unwrap();
    let said = start(&["--look"]);
    assert!(
        said.contains("not on this Mac") && said.contains("brew install atlassian/twg/twg"),
        "{said}"
    );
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
