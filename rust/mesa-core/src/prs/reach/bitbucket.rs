//! Bitbucket asked through one `twg` call (bitbucket-pr.ts `twg`), and who I am there.

use serde_json::Value;

use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::fields::int;

/// JSON_OUT: twg's JSON alone on stdout, also under an agent.
const JSON_OUT: [&str; 4] = ["--output", "json", "--output-summary", "none"];

/// BATCH: the most numbers one `pull-requests get` takes.
pub const BATCH: usize = 25;

/// `twg`: one call, 60 s, its JSON answer.
pub fn run(args: &[&str]) -> Option<Result<Value, ReadFailure>> {
    run_within(args, 60)
}

pub(crate) fn run_within(args: &[&str], seconds: u64) -> Option<Result<Value, ReadFailure>> {
    let all: Vec<&str> = args.iter().chain(&JSON_OUT).copied().collect();
    crate::code::programs::twg(&all, seconds).map(crate::prs::reach::failure::json_of)
}

/// Who I am in `repo`: the account of the token Mesa keeps on a machine, else the one twg is signed in to.
pub fn me(repo: &str) -> Result<String, ReadFailure> {
    if let Some(me) = crate::code::bitbucket::me(repo) {
        return Ok(me);
    }
    let who = run(&["whoami"]).unwrap_or(Err(("timeout", None)))?;
    me_of(&who).ok_or(("invalid-data", None))
}

/// The account id of `twg whoami`'s answer.
fn me_of(whoami: &Value) -> Option<String> {
    whoami["data"]["accountId"].as_str().map(str::to_owned)
}

/// Pull request `n` with its comments and build statuses.
pub(crate) fn whole(repo: &str, n: &str) -> Result<Value, ReadFailure> {
    twg(&[
        "bitbucket",
        "pull-requests",
        "get",
        n,
        "--comments",
        "--statuses",
        "--repo",
        repo,
    ])
}

/// Whether `twg` could not read `what` of `pr`: it gives an empty list then, and names it here.
pub(crate) fn unread(pr: &Value, what: &str) -> bool {
    let mut failures = pr["_failures"].as_array().into_iter().flatten();
    failures.any(|f| f["operation"] == what)
}

/// A pull request's state in Mesa's words: `open`, `merged` or `closed`.
pub(crate) fn state_of(state: &str) -> Option<&'static str> {
    match state {
        "OPEN" => Some("open"),
        "MERGED" => Some("merged"),
        "DECLINED" | "SUPERSEDED" => Some("closed"),
        _ => None,
    }
}

/// The head commit of `pr`, its hash shortened by Bitbucket.
pub(crate) fn head_of(pr: &Value) -> Option<&str> {
    pr["source"]["commit"]["hash"].as_str()
}

/// OpenPrs: `[{id}]`, each id as String() writes it.
pub fn open_ids(raw: &Value) -> Option<Vec<String>> {
    let rows = raw.as_array()?;
    rows.iter()
        .map(|r| int(r.as_object()?.get("id")?).map(crate::shared::formats::js_json::number_text))
        .collect()
}

/// bitbucket-pr.ts `twg`: one call with its JSON alone on stdout, 60 s; past it, `timeout`.
pub fn twg(args: &[&str]) -> Result<Value, ReadFailure> {
    run(args).unwrap_or(Err(("timeout", None)))
}
