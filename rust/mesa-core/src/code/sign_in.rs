//! This machine signed in to a host, and out again.

use super::account::{self, Login};
use super::hosts::Host;
use super::{projects, settings, token, tool};
use crate::agents::sign_in::hidden_terminal::HiddenTerminal;
use crate::agents::sign_in::run::talked;
use crate::agents::sign_in::talk::{Said, Talk, Why};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::process::run;

/// Does what is still to do of it: a login that works is left as it is.
pub fn sign_in(call: &Call, host: &Host, agreed: bool, talk: &Talk) -> Result<(), Why> {
    if !crate::shared::programs::which::on_path(host.tool) {
        if !agreed && !host.terms.is_empty() {
            return Err(Why::Terms);
        }
        talk.say(&Said::Installing);
        tool::install(host)?;
    }
    let mut account = account::read(host);
    let mut made = settings::made(host);
    if account.login != Login::Works {
        login(host, talk)?;
        talk.say(&Said::Checking);
        account = account::read(host);
        if account.login != Login::Works {
            return Err(Why::Refused);
        }
        made = true;
        // Said now, so that a sign-out finds it when the rest is left for later.
        settings::write(host, made).ok_or(Why::Settings)?;
    }
    if let Some((way, _)) = &host.token {
        let project = projects::folder_at(call, host);
        let project = project.as_deref();
        let git = settings::own_helper(host)
            || token::kept(host).is_some_and(|token| token::works(host, &token, project));
        let has = account.token == Login::Works;
        if !has || !git {
            token::ask(host, way, has, project, talk)?;
        }
    }
    settings::write(host, made).ok_or(Why::Settings)
}

/// The program's own login. With a terminal to write to and none to read from, gh asks nothing.
fn login(host: &Host, talk: &Talk) -> Result<(), Why> {
    let way = &host.login;
    let mut program = if way.keys.is_empty() {
        let line = format!("exec {} \"$@\" </dev/null", way.agent);
        let words = [&["-c", line.as_str(), way.agent], way.words].concat();
        HiddenTerminal::start("/bin/sh", &words)
    } else {
        HiddenTerminal::start(way.agent, way.words)
    }
    .map_err(|_| Why::NoPage)?;
    talked(way, talk, &mut program)
}

/// Takes back what Mesa set, and no login the machine had before.
pub fn sign_out(host: &Host) -> Result<(), Failure> {
    let failed =
        |what: &str| Failure::internal(format!("{what}, so {} is still signed in", host.name));
    if settings::made(host) {
        let account = account::read(host);
        let ran = match (host.token.is_some(), account.login, &account.name) {
            (_, Login::None, _) => None,
            (true, ..) => Some(run("twg", &["logout"], 30)),
            (false, _, Some(name)) => {
                let args = ["auth", "logout", "--hostname", host.host, "--user", name];
                Some(run("gh", &args, 30))
            }
            (false, ..) => Some(run("gh", &["auth", "logout", "--hostname", host.host], 30)),
        };
        if ran.is_some_and(|ran| !ran.is_some_and(|ran| ran.ok)) {
            return Err(failed(&format!("{} did not sign out", host.tool)));
        }
    }
    token::forget(host).map_err(|why| failed(&why))?;
    settings::remove(host).ok_or_else(|| failed("git's settings could not be written"))
}
