//! What a pull request's author changed between two of its heads, told by git in the project's own
//! checkout. Only objects are fetched: no branch, tag or FETCH_HEAD there changes.

use serde_json::Value;

use crate::cli::output::Failure;
use crate::git::command::{Look, checked_branch, command, commit, has_commit, must, said};
use crate::prs::reach::Reached;
use crate::prs::review::head::FETCH_SECONDS;

const DIFF_SECONDS: u64 = 30;

/// The patch from `reviewed` to the head of `pr` (`mesa prs show`), less what its base brought in, and
/// how many commits of its own came with it; none when `reviewed` is gone.
pub fn since(
    at: &Reached,
    pr: &Value,
    head_ref: &str,
    reviewed: &str,
) -> Result<Option<(String, u64)>, Failure> {
    let cwd = at.path.as_str();
    let text = |key: &str| pr[key].as_str().unwrap_or_default();
    let from = remote(at, text("headRepo"))?;
    let head_ref = match at.provider {
        "github" => format!("refs/{head_ref}"),
        _ => format!("refs/heads/{}", branch(cwd, head_ref)?),
    };
    let Some(head) = bring(cwd, &from, text("headSha"), &head_ref)? else {
        return Err(Failure::usage("its head moved while it was read"));
    };
    let base = base(cwd, pr)?;
    let Some(reviewed) = bring(cwd, &from, reviewed, reviewed)? else {
        return Ok(None);
    };
    let forked = |of: &str| said(cwd, &["merge-base", &base, of]).map_err(failed);
    let fork = forked(&head)?;
    let before = match (&fork, forked(&reviewed)?) {
        (Some(fork), _) if !has_commit(cwd, &reviewed, fork) => {
            with_base(cwd, &reviewed, fork, None)?
        }
        // A force push took a merge of the base out again.
        (Some(fork), Some(had)) if *fork != had => with_base(cwd, &reviewed, fork, Some(&had))?,
        _ => reviewed.clone(),
    };
    let look = Look::default();
    let patch = must(
        cwd,
        &look.args(&[&before, &head]),
        "cannot compare",
        DIFF_SECONDS,
    );
    let patch = patch.map_err(failed)?;
    Ok(Some((patch, commits(cwd, &reviewed, &head, fork)?)))
}

fn failed(failed: crate::sessions::window::tmux::Failed) -> Failure {
    Failure::new(failed.code, failed.message)
}

/// `name`, which the provider gave, when git takes it as a branch: never an option or a refspec.
fn branch(cwd: &str, name: &str) -> Result<String, Failure> {
    checked_branch(cwd, name)
        .map_err(failed)?
        .map_err(Failure::usage)
}

/// Where the head is fetched from: origin, or the `fork` it is in, reached as origin is.
fn remote(at: &Reached, fork: &str) -> Result<String, Failure> {
    if fork.is_empty() {
        return Ok("origin".to_owned());
    }
    let args = ["remote", "get-url", "origin"];
    let origin = said(&at.path, &args).map_err(failed)?.unwrap_or_default();
    Ok(origin.replacen(&at.repo, fork, 1))
}

/// The commit `sha` names, fetched as `wanted` when the checkout does not have it; none when the remote
/// does not have it either.
fn bring(cwd: &str, from: &str, sha: &str, wanted: &str) -> Result<Option<String>, Failure> {
    // What the provider names goes to a fetch: a hash, never an option or a refspec.
    if sha.is_empty() || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Failure::usage("the provider named a commit that is none"));
    }
    if let Ok(here) = commit(cwd, sha) {
        return Ok(Some(here));
    }
    let quiet = ["fetch", "--quiet", "--no-tags", "--no-write-fetch-head"];
    let args = [&quiet[..], &["--refmap=", "--end-of-options", from, wanted]].concat();
    let ran = command(cwd, &args, FETCH_SECONDS).map_err(failed)?;
    if ran.ok {
        return Ok(commit(cwd, sha).ok());
    }
    let why = ran.detail().unwrap_or_default();
    let gone = ["not our ref", "unadvertised object", "find remote ref"];
    if gone.iter().any(|words| why.contains(words)) {
        return Ok(None);
    }
    Err(Failure::usage(format!("cannot fetch {wanted}: {why}")))
}

/// The tip of the base. An open pull request's is asked of origin, as the one the provider names can be
/// older than what was merged into the branch; a closed one's is as it was before the merge.
fn base(cwd: &str, pr: &Value) -> Result<String, Failure> {
    let known = pr["baseSha"].as_str().unwrap_or_default();
    let name = format!(
        "refs/heads/{}",
        branch(cwd, pr["base"].as_str().unwrap_or_default())?
    );
    let mut tip = String::new();
    if pr["state"] == "open" {
        let args = ["ls-remote", "origin", &name];
        let listed = must(cwd, &args, "cannot ask origin for the base", FETCH_SECONDS);
        let listed = listed.map_err(failed)?;
        tip = listed
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_owned();
    }
    let (sha, wanted) = match tip.is_empty() {
        true => (known, known),
        false => (tip.as_str(), name.as_str()),
    };
    let found = bring(cwd, "origin", sha, wanted)?;
    found.ok_or_else(|| Failure::usage("its base branch is gone"))
}

/// The tree of `reviewed` with `base` merged in, in place of the newer base it `had` when given, so that
/// what differs in the base is on neither side's account. Where the two conflict it keeps the reviewed lines: how that was settled is the author's.
fn with_base(cwd: &str, reviewed: &str, base: &str, had: Option<&str>) -> Result<String, Failure> {
    let had = had.map(|had| format!("--merge-base={had}"));
    let merge = |more: &[&str]| {
        let args = [
            &["merge-tree", "--write-tree"],
            had.as_deref().as_slice(),
            more,
            &[reviewed, base],
        ]
        .concat();
        command(cwd, &args, DIFF_SECONDS).map_err(failed)
    };
    let mut ran = merge(&["-Xours"])?;
    // A git before 2.43 has no -X here: it leaves its conflict marks in the lines.
    if !matches!(ran.code, Some(0 | 1)) {
        ran = merge(&[])?;
    }
    match (ran.code, ran.stdout.lines().next()) {
        (Some(0 | 1), Some(tree)) => Ok(tree.to_owned()),
        _ => Err(Failure::usage(format!(
            "cannot leave out what the base brought in: {}",
            ran.detail().unwrap_or_default()
        ))),
    }
}

/// How many commits `head` has that are not merges, the base's, or one of `reviewed` moved by a rebase.
fn commits(cwd: &str, reviewed: &str, head: &str, fork: Option<String>) -> Result<u64, Failure> {
    let range = format!("{reviewed}...{head}");
    let not_base = fork.map(|fork| format!("^{fork}"));
    let mut args = vec!["rev-list", "--count", "--no-merges", "--cherry-pick"];
    args.extend(["--right-only", &range]);
    args.extend(not_base.as_deref());
    let count = must(cwd, &args, "cannot count the commits", DIFF_SECONDS).map_err(failed)?;
    Ok(count.trim().parse().unwrap_or(0))
}
