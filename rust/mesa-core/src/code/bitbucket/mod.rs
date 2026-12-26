//! Bitbucket with an email and an API token alone: what twg is given of them, for its one run.

pub mod token;
mod trial;

use super::hosts::by_id;
use super::notes::Notes;
use super::settings;
use crate::shared::process::{Ran, run_input_env};

type Env = [(&'static str, String); 2];

/// twg's own variables for a token of Bitbucket's and whose it is.
fn with(email: &str, token: &str) -> Env {
    [
        ("TWG_BBC_USER", email.to_owned()),
        ("TWG_BBC_TOKEN", token.to_owned()),
    ]
}

/// What twg is run with here; none where it has a token of its own.
pub fn env() -> Option<Env> {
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
    let me = trial::member(&env()?, repo).ok().flatten()?;
    let _ = settings::change(host, |notes| notes.set("mesa.me", Some(&me)));
    Some(me)
}

pub fn run(env: &Env, args: &[&str], seconds: u64) -> Option<Ran> {
    let env = env.each_ref().map(|(key, value)| (*key, value.as_str()));
    run_input_env("twg", args, seconds, b"", &env)
}
