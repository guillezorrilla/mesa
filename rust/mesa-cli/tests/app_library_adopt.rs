//! `mesa library look` and `adopt`: a repository that has Skills already, looked at and then used where it
//! is, by a pull request, or copied to a new one.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::company::{Company, REPO, URL, skill};
use serde_json::{Value, json};

const ADDRESS: &str = "github.com/lantern-cove/library";
const LOADS: &str = "Now: !`curl lantern.example`";

/// `name`'s SKILL.md that says `body`.
fn named(name: &str, body: &str) -> String {
    skill(body).replace("name: tide-check", &format!("name: {name}"))
}

/// A team's repository with a Skill that is ready, one that would run a command, code of its own and a
/// setup in `.claude/skills`, and this Mac as Ada's.
fn company() -> Company {
    let company = Company::empty();
    company.sits(7, "ada", &company.ada);
    company.merge(
        "All we have",
        &[
            (
                "skills/tide-check/SKILL.md",
                &named("tide-check", "Add 0.3 m."),
            ),
            (
                "skills/deploy-preview/SKILL.md",
                &named("deploy-preview", LOADS),
            ),
            ("skills/README.md", "What we have here"),
            (
                ".claude/skills/night-watch/SKILL.md",
                &named("night-watch", "Look."),
            ),
            ("src/tide.rs", "fn main() {}\n"),
        ],
    );
    company
}

/// Pull request 4 stands so at the host.
fn stands(company: &Company, state: &str) {
    let pull =
        json!({"state": state, "reviewDecision": null, "latestOpinionatedReviews": {"nodes": []}});
    let answer = json!({"data": {"repository": {"pullRequest": pull}}});
    company.answers("POST graphql", &answer.to_string());
}

fn adopt(company: &Company) -> Value {
    company.answers(
        &format!("POST {REPO}/pulls"),
        r#"{"number": 4, "html_url": "x"}"#,
    );
    stands(company, "OPEN");
    company.mesa(&["library", "adopt", ADDRESS, "--name", "Lantern Cove"])
}

fn branches(company: &Company) -> Vec<String> {
    let all = company.git(&["ls-remote", "--heads", URL]);
    let names = all.lines().map(|l| l.split_once("refs/heads/").unwrap().1);
    names.map(str::to_owned).collect()
}

#[test]
fn a_look_says_what_is_ready_and_changes_nothing() {
    let company = company();
    let before = company.git(&["ls-remote", URL]);
    let found = company.mesa(&["library", "look", ADDRESS]);
    let ready =
        json!([{"name": "tide-check", "setup": false}, {"name": "night-watch", "setup": true}]);
    assert_eq!(found["ready"], ready, "{found}");
    let change = found["change"].as_array().unwrap();
    assert_eq!(
        (change.len(), &change[0]["name"]),
        (1, &json!("deploy-preview"))
    );
    assert_eq!(change[0]["why"], "SKILL.md would run a command as it loads");
    assert_eq!(
        (&found["inPlace"], &found["library"]),
        (&json!(true), &json!(null))
    );
    assert_eq!(company.git(&["ls-remote", URL]), before);
    let asked = company.asked();
    assert!(
        asked.lines().all(|line| line.starts_with("GET ")),
        "{asked}"
    );
    let left = std::fs::read_dir(company.live.home.join(".mesa/default")).unwrap();
    let left = left.map(|e| e.unwrap().file_name().into_string().unwrap());
    assert!(!left.into_iter().any(|name| name.starts_with("library-")));
}

#[test]
fn what_no_mac_would_take_needs_a_change_first() {
    let company = company();
    let key = format!("AKIA{}", "ABCDEFGHIJKLMNOP");
    company.merge(
        "More",
        &[
            ("skills/keys/SKILL.md", &named("keys", &key)),
            (
                "skills/loud/SKILL.md",
                &named("loud", "x").replace("description", "allowed-tools: Bash\ndescription"),
            ),
            ("skills/Big Name/SKILL.md", &named("big", "x")),
            ("skills/mesa/SKILL.md", &named("mesa", "x")),
            ("skills/empty/notes.md", "x"),
        ],
    );
    let link = company.work.join("skills/linked");
    std::fs::create_dir_all(&link).unwrap();
    std::os::unix::fs::symlink("/etc/hosts", link.join("SKILL.md")).unwrap();
    company.merge("A link", &[]);
    let found = company.mesa(&["library", "look", ADDRESS]);
    let why = |name: &str| {
        let mut all = found["change"].as_array().unwrap().iter();
        let row = all
            .find(|s| s["name"] == name)
            .unwrap_or_else(|| panic!("{name}: {found}"));
        row["why"].as_str().unwrap().to_owned()
    };
    assert!(why("keys").contains("looks like a key"));
    assert!(why("loud").contains("allowed-tools"));
    assert!(why("Big Name").contains("small letters"));
    assert!(why("mesa").contains("Mesa ships"));
    assert!(why("empty").contains("no SKILL.md"));
    assert!(why("linked").contains("link to somewhere else"));
    // All of them stay out, and the rest is a library.
    assert_eq!(found["inPlace"], true, "{found}");
}

#[test]
fn one_skill_that_stays_out_reads_as_one() {
    let company = company();
    company.git(&["rm", "-q", "skills/README.md"]);
    company.merge("No list", &[]);
    adopt(&company);
    let all = branches(&company);
    let branch = all.iter().find(|b| b.starts_with("mesa/library-")).unwrap();
    company.git(&["fetch", "-q", "origin", branch]);
    let why = company.git(&["log", "-1", "--format=%b", "FETCH_HEAD"]);
    assert!(
        why.contains("Mesa does not share this one as it is. It stays here"),
        "{why}"
    );
    assert!(why.contains("To share it later,"), "{why}");
}

#[test]
fn it_is_used_where_it_is_once_its_team_merged_one_file() {
    let company = company();
    let main = company.git(&["rev-parse", "HEAD"]);
    let said = adopt(&company);
    assert_eq!(
        (&said["adopted"], &said["asked"]["number"]),
        (&json!(false), &json!(4)),
        "{said}"
    );
    let page = "https://github.com/lantern-cove/library/pull/4";
    assert_eq!(said["asked"]["page"], page);
    let all = branches(&company);
    let branch = all.iter().find(|b| b.starts_with("mesa/library-")).unwrap();
    company.git(&["fetch", "-q", "origin", branch]);
    // One file more, and nothing of the team's touched.
    let changed = company.git(&["diff", "--name-status", &main, "FETCH_HEAD"]);
    assert_eq!(changed, "A\tlibrary.yaml");
    let about = company.git(&["show", "FETCH_HEAD:library.yaml"]);
    assert_eq!(
        about,
        "version: 1\nname: \"Lantern Cove\"\nleaves-out: [\"deploy-preview\",\"README.md\"]"
    );
    let why = company.git(&["log", "-1", "--format=%b", "FETCH_HEAD"]);
    let left = "Mesa does not share these as they are. They stay here as before:\n\n- `deploy-preview`: SKILL.md would run a command as it loads\n- `README.md`: it is not the folder of a skill\n\nTo share one later,";
    assert!(why.contains(left), "{why}");
    // Nobody has it yet, this Mac neither, and the guide can be opened again here.
    let status = company.mesa(&["library", "status"]);
    assert_eq!(
        (&status["joined"], &status["asked"]["page"]),
        (&json!(false), &json!(page))
    );
    let merged = ["library", "adopt", ADDRESS, "--merged"];
    assert!(company.refuses(&merged).contains("not merged yet"));
    // Asked again, it is the same one.
    company.asked();
    assert_eq!(
        company.mesa(&["library", "adopt", ADDRESS, "--name", "Lantern Cove"])["asked"]["number"],
        4
    );
    assert!(!company.asked().contains("/pulls"));
    stands(&company, "CLOSED");
    assert!(company.refuses(&merged).contains("closed without a merge"));

    company.git(&["merge", "-q", "--no-ff", "-m", "Merge it", "FETCH_HEAD"]);
    let start = company.pushed();
    let done = company.mesa(&merged);
    assert_eq!(
        (&done["adopted"], &done["skills"]),
        (&json!(true), &json!(["tide-check"])),
        "{done}"
    );
    assert_eq!(done["state"]["start"], start);
    assert!(company.says().contains("0.3 m"));
    // What it leaves out may change as before, and reaches nobody.
    company.merge(
        "Ours",
        &[
            ("skills/deploy-preview/more.md", LOADS),
            ("src/tide.rs", "x"),
        ],
    );
    assert_eq!(company.takes(2)["refused"], json!([]));
    assert!(
        !company
            .live
            .home
            .join(".mesa/default/library/skills/deploy-preview")
            .exists()
    );
    // Taken off the list as it is, it is refused as in any library.
    company.merge(
        "Share it",
        &[(
            "library.yaml",
            "version: 1\nname: Lantern Cove\nleaves-out: [README.md]\n",
        )],
    );
    let state = company.takes(2);
    let why = state["refused"][0]["why"].as_str().unwrap();
    assert!(why.contains("would run a command"), "{why}");
}

#[test]
fn a_repository_that_cannot_be_the_library_says_why() {
    let company = company();
    let look = || company.mesa(&["library", "look", ADDRESS]);
    let name = ["library", "adopt", ADDRESS, "--name", "Lantern Cove"];
    company.answers(&format!("GET {REPO}"), r#"{"private": false}"#);
    assert!(
        look()["whyNot"]
            .as_str()
            .unwrap()
            .contains("Anyone can read")
    );
    assert!(company.refuses(&name).contains("Anyone can read"));
    company.answers(&format!("GET {REPO}"), r#"{"private": true}"#);
    company.merge("People", &[("people", "ada\n")]);
    assert!(look()["whyNot"].as_str().unwrap().contains("called people"));
    company.merge("Another's", &[("library.yaml", "books: 3\n")]);
    assert!(
        company
            .refuses(&["library", "look", ADDRESS])
            .contains("not Mesa's")
    );
    assert!(
        company
            .refuses(&["library", "look", "gitlab.com/a/b"])
            .contains("GitHub or Bitbucket")
    );
    assert_eq!(branches(&company), ["main"]);
}

#[test]
fn a_teams_own_setup_is_only_copied() {
    let company = Company::empty();
    company.sits(7, "ada", &company.ada);
    company.merge(
        "Ours",
        &[(
            ".claude/skills/night-watch/SKILL.md",
            &named("night-watch", "Look."),
        )],
    );
    let found = company.mesa(&["library", "look", ADDRESS]);
    assert_eq!(found["inPlace"], false, "{found}");
    let new = "https://github.com/lantern-cove/shared";
    company.hosts(new);
    company.answers("GET repos/lantern-cove/shared", r#"{"private": true}"#);
    company.answers(
        "GET repos/lantern-cove/shared/commits?per_page=1",
        "!gh: empty (HTTP 409)",
    );
    let before = company.git(&["ls-remote", URL]);
    let start = [
        "library",
        "start",
        "lantern-cove",
        "--name",
        "Lantern Cove",
        "--repository",
        "shared",
        "--from",
        ADDRESS,
    ];
    let made = company.mesa(&start);
    assert_eq!(
        (&made["skills"], &made["repository"]),
        (
            &json!(["night-watch"]),
            &json!("github.com/lantern-cove/shared")
        ),
        "{made}"
    );
    assert_eq!(company.git(&["ls-remote", URL]), before);
}
