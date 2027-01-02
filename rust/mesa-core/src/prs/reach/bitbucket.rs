//! Bitbucket asked through one `twg` call (bitbucket-pr.ts `twg`), and who I am there.

use serde_json::Value;

use crate::prs::reach::failure::{ReadFailure, json_of};
use crate::prs::reach::fields::int;
use crate::shared::process::Ran;

/// JSON_OUT: twg's JSON alone on stdout, also under an agent.
const JSON_OUT: [&str; 4] = ["--output", "json", "--output-summary", "none"];

/// BATCH: the most numbers one `pull-requests get` takes.
pub const BATCH: usize = 25;

/// `twg`: one call, 60 s, its JSON answer.
pub fn run(args: &[&str]) -> Option<Result<Value, ReadFailure>> {
    run_within(args, 60)
}

pub(crate) fn run_within(args: &[&str], seconds: u64) -> Option<Result<Value, ReadFailure>> {
    ran(args, seconds).map(answer_of)
}

/// The pull requests of `repo` that `which` asks for.
pub(crate) fn listed(repo: &str, which: &[&str]) -> Result<Value, ReadFailure> {
    let query = ["bitbucket", "pull-requests", "query", "--repo", repo];
    twg(&[&query[..], which].concat()).map(unwrapped)
}

/// The list of a query, which twg wraps when it is asked by the time of a merge.
pub(crate) fn unwrapped(mut raw: Value) -> Value {
    raw.get_mut("values").map(Value::take).unwrap_or(raw)
}

/// The reason of a read that Bitbucket refused as Mesa asked too much (429).
pub(crate) const LIMITED: &str = "limited";
pub(crate) const WAIT: &str = "Bitbucket asks Mesa to wait. Try again in a minute.";

/// One call's JSON, its failure told apart when it is the limit.
fn answer_of(ran: Ran) -> Result<Value, ReadFailure> {
    json_of(ran).map_err(|(reason, why)| match why {
        Some(why) if is_limit(&why) => (LIMITED, Some(why)),
        why => (reason, why),
    })
}

fn is_limit(why: &str) -> bool {
    let why = why.to_lowercase();
    let words = ["error: 429", "status: 429", "rate_limited", "rate limit"];
    words.iter().any(|w| why.contains(w))
}

/// Whether `failure`, of one item or of a part of one, is the limit.
fn is_limited(failure: &Value) -> bool {
    failure["statusCode"] == 429 || failure["message"].as_str().is_some_and(is_limit)
}

fn ran(args: &[&str], seconds: u64) -> Option<Ran> {
    let all: Vec<&str> = args.iter().chain(&JSON_OUT).copied().collect();
    crate::code::programs::twg(&all, seconds)
}

/// Both get and activity can return usable items even when twg exits 3.
pub(crate) fn batch_answer(args: &[&str]) -> Option<Result<Value, ReadFailure>> {
    let ran = ran(args, 60)?;
    if let Some(Some(raw)) = crate::shared::formats::js_json::parse(&ran.stdout)
        && raw["items"].is_array()
    {
        return Some(Ok(raw));
    }
    Some(answer_of(ran))
}

/// The pull requests one `get` gave, and the numbers of those that did not read.
pub(crate) struct Batch {
    pub prs: Vec<Value>,
    pub missing: Vec<String>,
    /// Bitbucket asked Mesa to wait before all of it was read.
    pub limited: bool,
}

/// The pull requests `ids` of `repo`, BATCH at most, with their comments and build statuses. twg fails the
/// whole call when it could not read one of them, or a part of one, and gives the rest all the same.
pub(crate) fn batch(repo: &str, ids: &[String]) -> Option<Result<Batch, ReadFailure>> {
    batch_with(repo, ids, &["--comments", "--statuses"])
}

/// The library needs only the pull requests themselves, without the extra reads for Reviews.
pub(crate) fn batch_with(
    repo: &str,
    ids: &[String],
    extra: &[&str],
) -> Option<Result<Batch, ReadFailure>> {
    let mut args = vec!["bitbucket", "pull-requests", "get"];
    args.extend(ids.iter().map(String::as_str));
    args.extend_from_slice(extra);
    args.extend(["--repo", repo]);
    let mut raw = match batch_answer(&args)? {
        Ok(raw) => raw,
        Err(("failed", why)) if ids.len() == 1 && !is_refused(why.as_deref()) => Value::Null,
        Err(failure) => return Some(Err(failure)),
    };
    let mut limited = false;
    let prs = match raw.get_mut("items").map(Value::take) {
        // `{ok, data}` each.
        Some(Value::Array(items)) => {
            limited = items.iter().any(|i| {
                let parts = i["data"]["_failures"].as_array().into_iter().flatten();
                is_limited(&i["error"]) || parts.into_iter().any(is_limited)
            });
            let read = items.into_iter().filter(|i| i["ok"] == true);
            read.map(|mut i| i["data"].take()).collect()
        }
        // One alone may be wrapped in data, or fail as a call does.
        _ if raw.is_null() || raw["ok"] == false => Vec::new(),
        _ => vec![raw.get_mut("data").map(Value::take).unwrap_or(raw)],
    };
    let missing = ids.iter().filter(|id| {
        let is = |pr: &Value| number_of(pr).as_ref() == Some(id);
        !prs.iter().any(is)
    });
    let missing = missing.cloned().collect();
    Some(Ok(Batch {
        prs,
        missing,
        limited,
    }))
}

/// Whether twg's words are that the account may not read, which is no matter of one pull request.
fn is_refused(why: Option<&str>) -> bool {
    let refusals = ["HTTP status: 401", "HTTP status: 403", "twg login"];
    why.is_some_and(|why| refusals.iter().any(|words| why.contains(words)))
}

/// The number of the pull request `pr`, as String() writes it.
pub(crate) fn number_of(pr: &Value) -> Option<String> {
    int(pr.get("id")?).map(crate::shared::formats::js_json::number_text)
}

/// Who I am in `repo`: the account of the token Mesa keeps on a machine, else the one twg is signed in to.
pub fn me(repo: &str) -> Result<String, ReadFailure> {
    if let Some(me) = crate::code::bitbucket::me(repo) {
        return Ok(me);
    }
    whoami()
}

/// Who twg is signed in as.
pub(super) fn whoami() -> Result<String, ReadFailure> {
    me_of(&twg(&["whoami"])?).ok_or(("invalid-data", None))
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
    raw.as_array()?.iter().map(number_of).collect()
}

/// bitbucket-pr.ts `twg`: one call with its JSON alone on stdout, 60 s; past it, `timeout`.
pub fn twg(args: &[&str]) -> Result<Value, ReadFailure> {
    run(args).unwrap_or(Err(("timeout", None)))
}
