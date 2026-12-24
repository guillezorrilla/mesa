//! Bitbucket with an email and an API token alone: what twg is given of them, for its one run, and what the
//! token may do.

use serde_json::Value;

use super::hosts::{Host, by_id};
use super::notes::Notes;
use super::projects::{self, Tried};
use super::{settings, token};
use crate::shared::process::{Ran, run_input_env};

const SECONDS: u64 = 30;

/// twg's own variables for a token of Bitbucket's and whose it is.
fn with(email: &str, token: &str) -> [(&'static str, String); 2] {
    [
        ("TWG_BBC_USER", email.to_owned()),
        ("TWG_BBC_TOKEN", token.to_owned()),
    ]
}

/// What twg is run with here; none where it has a token of its own.
pub fn env() -> Option<[(&'static str, String); 2]> {
    let host = by_id("bitbucket")?;
    let notes = Notes::of(host);
    let email = notes.get("mesa.email")?;
    Some(with(email, &token::kept(host)?))
}

/// The account id behind the kept token, as a member of the workspace of `repo` has it.
pub fn me(repo: &str) -> Option<String> {
    let host = by_id("bitbucket")?;
    if let Some(me) = Notes::of(host).get("mesa.me") {
        return Some(me.to_owned());
    }
    let me = member(&env()?, repo).ok().flatten()?;
    let _ = settings::change(host, |notes| notes.set("mesa.me", Some(&me)));
    Some(me)
}

/// What is wrong with a token.
pub enum Wrong {
    Refused,
    /// The permission it lacks.
    Lacks(&'static str),
}

type Env = [(&'static str, String); 2];

fn twg(env: &Env, args: &[&str]) -> Option<Ran> {
    let env = env.each_ref().map(|(key, value)| (*key, value.as_str()));
    let args = [args, &["--output", "json", "--output-summary", "none"]].concat();
    run_input_env("twg", &args, SECONDS, b"", &env)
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

fn member(env: &Env, repo: &str) -> Result<Option<String>, Wrong> {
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
            _ => Wrong::Refused,
        });
    }
    let Some(repo) = repo else {
        return Ok(None);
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
