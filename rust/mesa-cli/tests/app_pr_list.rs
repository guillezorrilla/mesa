//! The app cases of what `mesa prs` asks Bitbucket for: a fake twg that counts its calls, and what is
//! kept of each pull request between two reads.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use serde_json::{Value, json};

/// A list has one file for all of it, and each pull request one of its own; `limited` has the words of the
/// calls that Bitbucket answers with 429.
const TWG: &str = r#"case "$*" in '--version'*) echo '1.6.0'; exit 0 ;; esac
echo "$*" >> "$HOME/asked"
if [ -e "$HOME/limited" ] && echo "$*" | grep -qf "$HOME/limited"; then
  printf 'Error: Bitbucket API error: 429 \nSend feedback:\n  Open: feedback form\n' >&2; exit 1
fi
case "$*" in
  'whoami'*) echo '{"data": {"accountId": "me1"}}' ;;
  *'pull-requests query '*'--state OPEN '*) cat "$HOME/open.json" ;;
  *'pull-requests query '*) echo '[]' ;;
  'bitbucket repo query '*) echo '[{"full_name": "kelp/lantern-cove"}]' ;;
  'bitbucket pull-requests get '*)
    shift 3; items=
    for n; do
      case "$n" in --*) break ;; esac
      items="$items,{\"input\": \"$n\", \"ok\": true, \"data\": $(cat "$HOME/pr-$n.json")}"
    done
    echo "{\"items\": [${items#,}]}" ;;
  *'pull-requests diffstat '*) echo '[{"new": {"path": "src/tide.rs"}, "lines_added": 9, "lines_removed": 1}]' ;;
  *'pull-requests conflicts '*) echo '[]' ;;
  *'pull-requests comment get 1 '*) echo '{"id": 5, "inline": {"path": "src/tide.rs", "to": 7}, "pending": false}' ;;
  *'pull-requests comment resolve '*) echo '{"id": 5, "status": "resolved"}' ;;
  *) echo "fake twg: refused $*" >&2; exit 97 ;;
esac
"#;

struct Cove {
    live: Live,
    prs: Vec<Value>,
}

fn person(id: &str) -> Value {
    json!({"uuid": format!("{{{id}}}"), "account_id": id, "display_name": id})
}

/// lantern-cove on Bitbucket: 1 asks for my review, 2 is not for me, 3 is mine and 4 I approved.
fn cove() -> Cove {
    let live = Live::new();
    let origin = "https://bitbucket.org/kelp/lantern-cove.git";
    let project = live.home.join("code/lantern-cove");
    live.git(&project, &["remote", "add", "origin", origin]);
    live.tool("twg", TWG);
    let pr = |n: u32, author: &str, reviewers: Value, participants: Value| {
        json!({"id": n, "title": format!("Tide change {n}"), "description": "Rings at high tide",
            "state": "OPEN", "draft": false, "updated_on": "2026-01-02T09:00:00Z", "comment_count": 1,
            "links": {"html": {"href": format!("https://bitbucket.org/kelp/lantern-cove/pull-requests/{n}")}},
            "source": {"branch": {"name": "feat/tide"}, "commit": {"hash": format!("aaaa{n}")}},
            "destination": {"branch": {"name": "main"}}, "author": person(author),
            "reviewers": reviewers, "participants": participants,
            "_commits": [{"date": "2026-01-02T08:00:00Z"}], "_statuses": [],
            "_tasks": [{"id": 8, "content": {"raw": "Ask the harbour"}}],
            "_comments": [{"id": 5, "user": person("ann"), "content": {"raw": "Off by one"},
                "inline": {"path": "src/tide.rs", "to": 7}, "created_on": "2026-01-02T09:00:00Z",
                "deleted": false, "pending": false}]})
    };
    let approved = json!([{"user": person("me1"), "approved": true, "state": "approved",
        "participated_on": "2026-01-02T10:00:00Z"}]);
    let cove = Cove {
        prs: vec![
            pr(1, "rosa", json!([person("me1")]), json!([])),
            pr(2, "rosa", json!([]), json!([])),
            pr(3, "me1", json!([]), json!([])),
            pr(4, "rosa", json!([person("me1")]), approved),
        ],
        live,
    };
    cove.keep();
    cove
}

const KEPT: &str = "prs/.bitbucket/kelp/lantern-cove.json";

impl Cove {
    /// Has twg answer with the pull requests as they are now.
    fn keep(&self) {
        self.live.write("open.json", &json!(self.prs).to_string());
        for pr in &self.prs {
            let name = format!("pr-{}.json", pr["id"]);
            self.live.write(&name, &pr.to_string());
        }
    }

    /// The list, and the calls about pull requests of their own: what, and their numbers.
    fn look(&self, more: &[&str]) -> (Value, Vec<String>) {
        self.live.write("asked", "");
        let args = [&["prs", "--done", "--json"], more].concat();
        let listed = self.live.json(&args, &[]);
        (listed["data"].clone(), self.asked())
    }

    fn asked(&self) -> Vec<String> {
        let asked = self.live.read("asked");
        let own = asked.lines().filter_map(|call| {
            let call = call.strip_prefix("bitbucket pull-requests ")?;
            let call = call.split(" --").next()?;
            (!call.starts_with("query")).then(|| call.to_owned())
        });
        let mut own: Vec<String> = own.collect();
        own.sort();
        own
    }

    fn file(&self) -> std::path::PathBuf {
        self.live.home.join(".mesa/default").join(KEPT)
    }

    /// Makes all that is kept `minutes` older.
    fn age(&self, minutes: i64) {
        let text = std::fs::read_to_string(self.file()).unwrap();
        let mut kept: Value = serde_json::from_str(&text).unwrap();
        for (_, pr) in kept["prs"].as_object_mut().unwrap() {
            pr["at"] = json!(pr["at"].as_i64().unwrap() - minutes * 60_000);
        }
        std::fs::write(self.file(), kept.to_string()).unwrap();
    }
}

const NONE: [&str; 0] = [];
const WAIT: &str = "Bitbucket asks Mesa to wait. Try again in a minute.";

#[test]
fn a_second_read_asks_only_for_what_changed() {
    let mut cove = cove();
    let (first, asked) = cove.look(&[]);
    // Only the rows that show, mine too, are asked for their size and conflicts.
    let own = [
        "conflicts 1",
        "conflicts 3",
        "conflicts 4",
        "diffstat 1",
        "diffstat 3",
        "diffstat 4",
        "get 1 2 3 4",
    ];
    assert_eq!(asked, own);
    let numbers: Vec<&Value> = first["prs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["number"])
        .collect();
    assert_eq!(numbers, [1, 3, 4], "{first}");
    let place = |listed: &Value, at: usize| {
        let row = &listed["prs"][at];
        (row["turn"].clone(), row["reason"].clone())
    };
    assert_eq!(place(&first, 1), (json!("mine"), json!("comments")));
    let (mine, asked) = cove.look(&["--mine"]);
    assert_eq!((&mine["prs"], asked.len()), (&json!([first["prs"][1]]), 0));
    assert_eq!(first["prs"][0]["additions"], 9);
    let kept = std::fs::read_to_string(cove.file()).unwrap();
    for words in ["Off by one", "Rings at high tide", "Ask the harbour"] {
        assert!(!kept.contains(words), "{kept}");
    }

    assert_eq!(cove.look(&[]), (first, NONE.map(str::to_owned).to_vec()));

    // One is pushed.
    cove.prs[0]["updated_on"] = json!("2026-01-03T09:00:00Z");
    cove.prs[0]["source"]["commit"]["hash"] = json!("bbbb1");
    cove.keep();
    assert_eq!(cove.look(&[]).1, ["conflicts 1", "diffstat 1", "get 1"]);

    // Mine is approved, and its thread resolved.
    cove.prs[2]["updated_on"] = json!("2026-01-03T09:00:00Z");
    cove.prs[2]["participants"] = json!([{"user": person("ann"), "approved": true,
        "state": "approved", "participated_on": "2026-01-03T09:00:00Z"}]);
    cove.prs[2]["_comments"][0]["resolution"] = json!({"type": "resolved"});
    cove.keep();
    let (listed, asked) = cove.look(&[]);
    assert_eq!(asked, ["conflicts 3", "get 3"]);
    assert_eq!(place(&listed, 1), (json!("mine"), json!("approved")));

    // One is commented on, which moves only the count: its size stays.
    let comment = json!({"id": 6, "user": person("rosa"), "content": {"raw": "Why?"},
        "created_on": "2026-01-04T09:00:00Z", "deleted": false, "pending": false});
    cove.prs[3]["_comments"]
        .as_array_mut()
        .unwrap()
        .push(comment);
    cove.prs[3]["comment_count"] = json!(2);
    cove.keep();
    let (listed, asked) = cove.look(&[]);
    assert_eq!(asked, ["conflicts 4", "get 4"]);
    let four = listed["prs"].as_array().unwrap().iter();
    let four = four.clone().find(|p| p["number"] == 4).unwrap();
    assert_eq!(four["reason"], "replies", "{listed}");
    assert_eq!(four["additions"], 9);
}

#[test]
fn one_that_does_not_answer_is_not_asked_at_every_look() {
    let cove = cove();
    let gone = "*'diffstat 4 '*|*'conflicts 4 '*) echo \"$*\" >> \"$HOME/asked\"; echo 'Error: Resource not found.' >&2; exit 1 ;;";
    common::prs::also(&cove.live, "twg", gone);
    let (first, _) = cove.look(&[]);
    assert_eq!(first["prs"][2]["files"], Value::Null, "{first}");
    assert_eq!(cove.look(&[]), (first, NONE.map(str::to_owned).to_vec()));
    // Its size may read the next time.
    let again = [
        "conflicts 1",
        "conflicts 3",
        "conflicts 4",
        "diffstat 4",
        "get 1 3 4",
    ];
    assert_eq!(cove.look(&["--fresh"]).1, again);
}

#[test]
fn what_is_kept_is_read_again_in_time_on_refresh_and_after_an_act() {
    let cove = cove();
    cove.look(&[]);
    let shown = ["conflicts 1", "conflicts 3", "conflicts 4", "get 1 3 4"];
    assert_eq!(cove.look(&["--fresh"]).1, shown);
    cove.age(5);
    assert_eq!(cove.look(&[]).1, NONE);
    cove.age(6);
    assert_eq!(cove.look(&[]).1, shown);
    cove.age(60);
    assert_eq!(
        cove.look(&[]).1,
        ["conflicts 1", "conflicts 3", "conflicts 4", "get 1 2 3 4"]
    );

    cove.live
        .json(&["prs", "resolve", "lantern-cove", "1", "5", "--json"], &[]);
    // The limit right after it still leaves the row.
    cove.live.write("limited", "pull-requests get");
    let (listed, asked) = cove.look(&[]);
    assert_eq!(asked, ["get 1"]);
    assert_eq!(listed["prs"].as_array().map(Vec::len), Some(3), "{listed}");
    cove.live.write("limited", "none of them");
    assert_eq!(cove.look(&[]).1, ["conflicts 1", "get 1"]);
}

/// A read that began before an act may have what was there before it.
#[test]
fn a_read_that_an_act_overtakes_is_not_kept() {
    let cove = cove();
    cove.look(&[]);
    let mesa = env!("CARGO_BIN_EXE_mesa");
    let act = format!(
        "*'conflicts 1 '*) [ -e \"$HOME/acted\" ] || {{ touch \"$HOME/acted\"; '{mesa}' prs resolve lantern-cove 1 5 --json >/dev/null; }}; echo '[]'; exit 0 ;;"
    );
    common::prs::also(&cove.live, "twg", &act);
    cove.look(&["--fresh"]);
    assert!(cove.live.home.join("acted").exists());
    assert_eq!(cove.look(&[]).1, ["get 1"]);
}

#[test]
fn a_limit_stops_the_read_and_keeps_the_list() {
    let mut cove = cove();
    // Nothing is kept yet, and it is not said that there is nothing.
    cove.live.write("limited", "pull-requests get");
    let (listed, asked) = cove.look(&[]);
    assert_eq!(asked, ["get 1 2 3 4"]);
    let wait = json!([{"project": "lantern-cove", "reason": WAIT}]);
    assert_eq!((&listed["problems"], &listed["quiet"]), (&wait, &json!([])));
    assert_eq!(listed.get("missing"), None, "{listed}");

    cove.live.write("limited", "none of them");
    let (first, _) = cove.look(&[]);
    assert_eq!(first["problems"], json!([]));
    cove.prs[0]["updated_on"] = json!("2026-01-03T09:00:00Z");
    cove.keep();
    for limited in [
        "pull-requests query",
        "pull-requests get",
        "pull-requests conflicts",
    ] {
        cove.live.write("limited", limited);
        let (listed, asked) = cove.look(&["--fresh"]);
        assert_eq!(listed["problems"], wait, "{limited}");
        assert_eq!(listed["prs"].as_array().map(Vec::len), Some(3), "{listed}");
        let facts = |listed: &Value| {
            let rows = listed["prs"].as_array().unwrap().clone();
            let keys = [
                "number",
                "turn",
                "reason",
                "additions",
                "conflict",
                "checks",
                "mayMerge",
            ];
            rows.iter()
                .map(|r| keys.map(|k| r[k].clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(facts(&listed), facts(&first), "{limited}");
        assert!(
            limited != "pull-requests query" || asked.is_empty(),
            "{asked:?}"
        );
    }

    // Only the commits of one were cut short.
    cove.live.write("limited", "none of them");
    let part =
        json!([{"operation": "pull request commits", "message": "Too many", "statusCode": 429}]);
    cove.prs[0]["_failures"] = part;
    cove.prs[0]["_commits"] = json!([]);
    cove.keep();
    let (listed, _) = cove.look(&["--fresh"]);
    assert_eq!(listed["problems"], wait);
    assert_eq!(listed["prs"][0]["since"], first["prs"][0]["since"]);
}

/// Who is behind each pull request comes from Mesa's own records: a review, findings and a branch,
/// with no more calls.
#[test]
fn the_sessions_behind_them_ask_bitbucket_nothing() {
    let cove = cove();
    cove.look(&[]);
    let (_, before) = cove.look(&[]);
    let review = json!({"pr": 1, "round": 1, "mode": "drafts", "head": "a".repeat(40)});
    cove.live.session("ho000001", json!({"bot": "scout"}));
    cove.live
        .session("rev00001", json!({"review": review, "parent": "ho000001"}));
    cove.live.session(
        "aaaa0001",
        json!({"name": "Tide alarms", "gitBranch": "feat/tide"}),
    );
    let found = json!({"findings": [{"id": "9", "session": "ho000001", "agent": "claude", "score": 8,
        "at": "2026-01-02T09:00:00Z", "body": "Round once"}]});
    cove.live.write(
        ".mesa/default/prs/lantern-cove/4.findings.json",
        &found.to_string(),
    );
    let (listed, asked) = cove.look(&[]);
    assert_eq!(asked, before);
    let behind = |number: u32| {
        let rows = listed["prs"].as_array().unwrap();
        let row = rows.iter().find(|row| row["number"] == number).unwrap();
        let session = &row["sessions"][0];
        json!([session["id"], session["bot"], session["as"]])
    };
    assert_eq!(behind(1), json!(["rev00001", "scout", "review"]));
    assert_eq!(behind(3), json!(["aaaa0001", null, "branch"]));
    assert_eq!(behind(4), json!(["ho000001", "scout", "findings"]));

    // A second round, and a Home that was removed.
    let again = json!({"pr": 1, "round": 2, "mode": "drafts", "head": "a".repeat(40)});
    cove.live.session("rev00002", json!({"review": again}));
    let home = cove.live.home.join(".mesa/default/sessions/ho000001.json");
    std::fs::remove_file(home).unwrap();
    let (listed, _) = cove.look(&[]);
    let sessions = |number: u32| {
        let rows = listed["prs"].as_array().unwrap();
        rows.iter().find(|row| row["number"] == number).unwrap()["sessions"].clone()
    };
    let ids = [&sessions(1)[0]["id"], &sessions(1)[1]["id"]].map(Value::clone);
    assert_eq!(ids, ["rev00002", "rev00001"]);
    assert_eq!(sessions(4)[0]["gone"], true);
}
