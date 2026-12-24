//! The hosts' own programs, run for Mesa's pull requests as the account a repository uses. What says so is in the
//! environment of that one program alone. On a Mac, and where there is one account, they run as they are.

use super::account::{self, Login};
use super::hosts::{Host, by_id};
use super::notes::Notes;
use super::{accounts, bitbucket, choice};
use crate::shared::process::{Ran, run, run_in, run_input_env};

/// What has gh use the account of `repo`. It never falls back to another one.
fn token_of(repo: &str) -> Result<Option<String>, String> {
    let Some(host) = by_id("github") else {
        return Ok(None);
    };
    let Some(repo) = choice::repository(repo) else {
        return Ok(None);
    };
    let account = choice::of(host, &repo, None).map_err(|stuck| stuck.words(&repo))?;
    let Some(account) = account else {
        return Ok(None);
    };
    let token = accounts::token(&account);
    token
        .map(Some)
        .ok_or_else(|| format!("gh gave no token for {account}, the account that {repo} uses"))
}

fn not_run(why: String) -> Ran {
    Ran {
        ok: false,
        code: None,
        stdout: String::new(),
        stderr: why,
        failed: String::new(),
    }
}

/// `gh` for `repo`, `owner/name`.
pub fn gh(repo: &str, args: &[&str], seconds: u64) -> Option<Ran> {
    match token_of(repo) {
        Ok(None) => run("gh", args, seconds),
        Ok(Some(token)) => run_input_env("gh", args, seconds, b"", &[("GH_TOKEN", &token)]),
        Err(why) => Some(not_run(why)),
    }
}

/// `gh` in the folder `cwd`, for the repository that is there.
pub fn gh_in(cwd: &str, args: &[String], seconds: u64) -> Option<Ran> {
    // Only a machine with accounts of Mesa's has to know which one it is.
    let known = by_id("github").is_some_and(|host| !Notes::of(host).all().is_empty());
    let repo = known.then(|| super::projects::repo_at(cwd)).flatten();
    let token = match repo.map_or(Ok(None), |repo| token_of(&repo)) {
        Ok(token) => token,
        Err(why) => return Some(not_run(why)),
    };
    let env: Vec<(&str, &str)> = token.iter().map(|t| ("GH_TOKEN", t.as_str())).collect();
    run_in("gh", args, seconds, cwd, &[], &env)
}

/// `twg`, for Bitbucket.
pub fn twg(args: &[&str], seconds: u64) -> Option<Ran> {
    match bitbucket::env() {
        None => run("twg", args, seconds),
        Some(env) => {
            let env = env.each_ref().map(|(key, value)| (*key, value.as_str()));
            run_input_env("twg", args, seconds, b"", &env)
        }
    }
}

/// Whether a provider's program can act here, where its own check says no: one GitHub account of several works,
/// or Bitbucket's token does with no Atlassian login.
pub fn works(provider: &str) -> bool {
    let kept = |host: &&Host| !Notes::of(host).all().is_empty();
    by_id(provider)
        .filter(kept)
        .is_some_and(|host| account::read(host).token == Login::Works)
}
