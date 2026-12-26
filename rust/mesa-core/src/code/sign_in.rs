//! This machine signed in to a host, and out again.

use super::account::{self, Login};
use super::bitbucket::token;
use super::github::{accounts, another};
use super::hosts::Host;
use super::notes::Notes;
use super::{projects, settings, tool};
use crate::agents::sign_in::hidden_terminal::HiddenTerminal;
use crate::agents::sign_in::run::talked;
use crate::agents::sign_in::talk::{Said, Talk, Why};
use crate::agents::sign_in::ways::Way;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::process::run;

/// Does what is still to do of it: a login that works is left as it is. `more` is the host's extra: another
/// account at GitHub, and the Atlassian login beside Bitbucket's token.
pub fn sign_in(call: &Call, host: &Host, agreed: bool, more: bool, talk: &Talk) -> Result<(), Why> {
    if !crate::shared::programs::which::on_path(host.tool) {
        if !agreed && !host.terms.is_empty() {
            return Err(Why::Terms);
        }
        talk.say(&Said::Installing);
        tool::install(host)?;
    }
    match &host.token {
        None if more => return another::add(host, talk),
        None => works(host, talk)?,
        Some((way, _)) => {
            let repo = projects::any_at(call, host);
            let repo = repo.as_deref();
            let git = settings::own_helper(host)
                || token::kept(host).is_some_and(|token| token::works(host, &token, repo));
            let before = account::read(host);
            let ask = before.token != Login::Works || !git;
            if ask {
                token::ask(host, repo, talk)?;
            }
            settings::turn_on(host).ok_or(Why::Settings)?;
            // Without the email a token is for, twg needs its login for pull requests too.
            if more || Notes::of(host).get("mesa.email").is_none() {
                works(host, talk)?;
            }
            if more && !give(host, way)? {
                return Err(Why::Refused);
            }
            if ask && !more && before.login == Login::Works {
                // The new one, for twg typed there. The page offers it again when that fails.
                let _ = give(host, way);
            }
        }
    }
    settings::turn_on(host).ok_or(Why::Settings)?;
    if host.token.is_none() {
        // gh may have had more than one before.
        accounts::look(host);
    }
    Ok(())
}

/// Gives twg the token as its own, for a person or an agent that types it: whether it has one that works.
fn give(host: &Host, way: &Way) -> Result<bool, Why> {
    let has = account::twg_has_its_own()
        || match token::kept(host) {
            Some(token) => token::given(way, &token)?,
            None => false,
        };
    if has {
        settings::change(host, |notes| notes.set("mesa.twg", Some("true"))).ok_or(Why::Settings)?;
    }
    Ok(has)
}

/// Has the program signed in, by its own login where it is not.
fn works(host: &Host, talk: &Talk) -> Result<(), Why> {
    if account::read(host).login == Login::Works {
        return Ok(());
    }
    login(host, talk)?;
    talk.say(&Said::Checking);
    let account = account::read(host);
    if account.login != Login::Works {
        return Err(Why::Refused);
    }
    // twg has one login alone, and an old gh does not say whose it is.
    let name = account.name.filter(|_| host.token.is_none());
    // Kept now, so that a sign-out finds it when the rest is left for later.
    settings::change(host, |notes| {
        notes.add("mesa.login", name.as_deref().unwrap_or("true"));
    })
    .ok_or(Why::Settings)
}

/// The program's own login. With a terminal to write to and none to read from, gh asks nothing.
pub fn login(host: &Host, talk: &Talk) -> Result<(), Why> {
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
    let notes = Notes::of(host);
    for made in notes.each("mesa.login") {
        let account = account::read(host);
        if made == "true" && account.all.len() > 1 {
            // Not known later either, when one of them is left.
            let _ = settings::change(host, |notes| notes.set("mesa.login", None));
            return Err(Failure::usage(format!(
                "an earlier Mesa did not write down which account it signed in, so all of them stay. Sign out there the ones you want gone, with gh auth logout --hostname {}, and run this again to take back Mesa's settings",
                host.host
            )));
        }
        let name = match made {
            "true" => account.name.as_deref(),
            name => Some(name),
        };
        let gone = match host.token.is_some() || account.all.is_empty() {
            true => account.login == Login::None,
            false => !account.all.iter().any(|one| Some(&*one.name) == name),
        };
        let out = gone
            || match (host.token.is_some(), name) {
                (true, _) => run("twg", &["logout"], 30).is_some_and(|ran| ran.ok),
                (false, name) => out_of(host, name),
            };
        if !out {
            return Err(failed(&format!("{} did not sign out", host.tool)));
        }
    }
    token::forget(host).map_err(|why| failed(&why))?;
    settings::remove(host).ok_or_else(|| failed("git's settings could not be written"))
}

fn out_of(host: &Host, account: Option<&str>) -> bool {
    let user = account.iter().flat_map(|name| ["--user", name]);
    let args = ["auth", "logout", "--hostname", host.host].into_iter();
    let args: Vec<&str> = args.chain(user).collect();
    run("gh", &args, 30).is_some_and(|ran| ran.ok)
}

/// The same of one of several accounts, with the repositories that use it.
pub fn sign_out_of(host: &Host, account: &str) -> Result<(), Failure> {
    let all = accounts::look(host).unwrap_or_default();
    let Some(one) = all.iter().find(|one| one.name == account) else {
        return Err(Failure::usage(format!(
            "no {} account {account} on this machine",
            host.name
        )));
    };
    if all.len() == 1 {
        return sign_out(host);
    }
    if !Notes::of(host)
        .each("mesa.login")
        .any(|made| made == one.name)
    {
        return Err(Failure::usage(format!(
            "Mesa did not sign {account} in, so it stays. To sign it out, run there: gh auth logout --hostname {} --user {account}",
            host.host
        )));
    }
    if !out_of(host, Some(account)) {
        return Err(Failure::internal(format!(
            "gh did not sign out, so {account} is still signed in"
        )));
    }
    settings::change(host, |notes| {
        notes.drop_account(account);
        notes.count(all.len() - 1);
    })
    .ok_or_else(|| Failure::internal("git's settings could not be written"))
}
