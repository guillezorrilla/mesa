//! A new token tried at Bitbucket before it is kept: whether it is taken, and what it may do.

use serde_json::Value;

use super::{Env, run, token, with};
use crate::code::hosts::Host;
use crate::code::projects::{self, Tried};
use crate::shared::process::Ran;

const SECONDS: u64 = 30;

/// What is wrong with a token.
pub enum Wrong {
    Refused,
    /// The permission it lacks.
    Lacks(&'static str),
    /// It was made without scopes, and Bitbucket takes none of those.
    NoScopes,
}

fn twg(env: &Env, args: &[&str]) -> Option<Ran> {
    let args = [args, &["--output", "json", "--output-summary", "none"]].concat();
    run(env, &args, SECONDS)
}

/// Its answer, or that the token lacks `scope`, which this call needs.
fn asked(env: &Env, args: &[&str], scope: &'static str) -> Result<Value, Wrong> {
    let said = twg(env, args).map(|ran| ran.stdout).unwrap_or_default();
    // Words for a person may follow its JSON.
    let said = serde_json::Deserializer::from_str(&said).into_iter::<Value>();
    let said = said.flatten().next().unwrap_or_default();
    match said["error"]["statusCode"].as_u64() {
        Some(403) => Err(Wrong::Lacks(scope)),
        _ => Ok(said),
    }
}

pub fn member(env: &Env, repo: &str) -> Result<Option<String>, Wrong> {
    let inbox = ["bitbucket", "inbox", "--repo", repo, "--limit", "1"];
    let inbox = asked(env, &inbox, "read:pullrequest:bitbucket")?;
    let Some(uuid) = inbox["currentUser"]["uuid"].as_str() else {
        return Ok(None);
    };
    let workspace = repo.split('/').next().unwrap_or_default();
    let get = [
        "bitbucket",
        "workspace",
        "member",
        "get",
        uuid,
        "-w",
        workspace,
    ];
    let member = asked(env, &get, "read:workspace:bitbucket")?;
    let id = [&member["user"], &member].map(|user| user["account_id"].as_str());
    Ok(id.into_iter().flatten().next().map(str::to_owned))
}

/// Tries `token` at Bitbucket, and with git and for pull requests at `repo` when there is one: the account id it
/// is for, where that shows. A permission to write shows only when something is written.
pub fn tried(
    host: &Host,
    email: &str,
    token: &str,
    repo: Option<&str>,
) -> Result<Option<String>, Wrong> {
    let env = with(email, token);
    let ran = twg(&env, &["doctor"]).ok_or(Wrong::Refused)?;
    let said: Value = serde_json::from_str(&ran.stdout).unwrap_or_default();
    let said = &said["data"]["bitbucket"];
    if said["ok"] != true {
        return Err(match said["status"].as_str() {
            Some("forbidden") => Wrong::Lacks("read:user:bitbucket"),
            // Bitbucket has one answer for a wrong token and one with no scopes, so this is only when it says more.
            _ if said.to_string().to_lowercase().contains("without scopes") => Wrong::NoScopes,
            _ => Wrong::Refused,
        });
    }
    let Some(repo) = repo else {
        // A workspace that anyone may see.
        let get = ["bitbucket", "workspace", "get", "-w", "atlassian"];
        return asked(&env, &get, "read:workspace:bitbucket").map(|_| None);
    };
    match projects::reads(host, repo, token::USER, token, projects::READ) {
        Tried::Refused | Tried::Unsigned => return Err(Wrong::Refused),
        Tried::Unseen => {
            let get = ["bitbucket", "repo", "get", "--repo", repo];
            asked(&env, &get, "read:repository:bitbucket")?;
        }
        _ => {}
    }
    member(&env, repo)
}
