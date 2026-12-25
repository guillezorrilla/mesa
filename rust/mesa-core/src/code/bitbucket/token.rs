//! The token git at a host signs in with where the host's program has none to give: asked of the person
//! once with the email it is for, tried before it is kept, and given to git, for that host over https alone, and
//! to twg.

use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use super::trial::{self, Wrong};
use crate::agents::sign_in::hidden_terminal::{HiddenTerminal, shown};
use crate::agents::sign_in::run::PERSON;
use crate::agents::sign_in::talk::{NO_SCOPES, Said, Talk, Why};
use crate::agents::sign_in::ways::Way;
use crate::code::hosts::Host;
use crate::code::projects::{READ, Tried, reads};
use crate::code::{account, settings};
use crate::shared::keychain;

const SERVICE: &str = "mesa-code";
/// Whose name Bitbucket takes a token under.
pub const USER: &str = "x-bitbucket-api-token-auth";
/// How long the program may take with it.
const PROGRAM: Duration = Duration::from_secs(60);

pub fn kept(host: &Host) -> Option<String> {
    keychain::get(SERVICE, host.host)?.ok()?
}

pub fn forget(host: &Host) -> Result<(), String> {
    keychain::answered(keychain::delete(SERVICE, host.host)).map(|_| ())
}

/// Whether git gets on with `token` at `repo`.
pub fn works(host: &Host, token: &str, repo: Option<&str>) -> bool {
    repo.is_none_or(|repo| {
        let got = reads(host, repo, USER, token, READ);
        !matches!(got, Tried::Refused | Tried::Unsigned)
    })
}

/// The page that makes one, and what it is to allow: said by the machine, and by a Mac in its own words.
pub fn page(host: &Host) -> Option<Said> {
    let (way, scopes) = host.token.as_ref()?;
    let (at, path) = way.pages[0];
    Some(Said::Token {
        url: format!("https://{at}{path}"),
        scopes: scopes.iter().map(|(name, _)| (*name).to_owned()).collect(),
        uses: scopes.iter().map(|(_, what)| (*what).to_owned()).collect(),
    })
}

/// `page` for this Mac's browser, with the program and what the token is to allow chosen there already. Atlassian does
/// not write these words of its address down, so the page works without them too.
pub fn page_here(host: &Host) -> Option<Said> {
    let Said::Token { url, scopes, uses } = page(host)? else {
        return None;
    };
    let mut to = url::Url::parse(&url).ok()?;
    to.query_pairs_mut()
        .append_pair("autofillToken", "Mesa")
        .append_pair("appId", host.id)
        .append_pair("selectedScopes", &serde_json::json!(scopes).to_string());
    Some(Said::Token {
        url: to.into(),
        scopes,
        uses,
    })
}

/// Asks for an email and a token until they are taken, and keeps them.
pub fn ask(host: &Host, repo: Option<&str>, talk: &Talk) -> Result<(), Why> {
    if let Some(page) = page(host) {
        talk.say(&page);
    }
    let until = Instant::now() + PERSON;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        let given = match talk.codes.recv_timeout(left) {
            Ok(given) => given,
            Err(RecvTimeoutError::Timeout) => return Err(Why::TimedOut),
            Err(RecvTimeoutError::Disconnected) => return Err(Why::Lost),
        };
        talk.say(&Said::Checking);
        let tried = match pair(&given) {
            Some((email, token)) => {
                trial::tried(host, email, token, repo).map(|me| (email, token, me))
            }
            None => Err(Wrong::Refused),
        };
        match tried {
            Ok((email, token, me)) => {
                let Some(Ok(())) = keychain::set(SERVICE, host.host, token) else {
                    return Err(Why::Settings);
                };
                return settings::change(host, |notes| {
                    notes.set("mesa.email", Some(email));
                    notes.set("mesa.me", me.as_deref());
                    // twg has the one from before.
                    notes.set("mesa.twg", None);
                })
                .ok_or(Why::Settings);
            }
            Err(Wrong::Refused) => talk.say(&Said::Again(None)),
            Err(Wrong::NoScopes) => talk.say(&Said::Again(Some(NO_SCOPES.to_owned()))),
            Err(Wrong::Lacks(scope)) => talk.say(&Said::Again(Some(scope.to_owned()))),
        }
    }
}

/// The email and the token of one line, in either order.
fn pair(given: &str) -> Option<(&str, &str)> {
    let mut words = given.split_whitespace();
    let (one, two) = (words.next()?, words.next()?);
    let pair = if one.contains('@') {
        (one, two)
    } else {
        (two, one)
    };
    let plain = given.bytes().all(|b| b == b' ' || b.is_ascii_graphic());
    (plain && words.next().is_none() && pair.0.contains('@')).then_some(pair)
}

/// Gives `token` to the program's own setup, which tries it: whether it works there now.
pub fn given(way: &Way, token: &str) -> Result<bool, Why> {
    let mut program = HiddenTerminal::start(way.agent, way.words).map_err(|_| Why::Asks)?;
    let line = format!("{token}\r");
    let mut answers = way
        .keys
        .iter()
        .copied()
        .chain([("Paste Bitbucket token", line.as_str())]);
    let mut next = answers.next();
    let (mut bytes, mut from) = (Vec::new(), 0);
    let until = Instant::now() + PROGRAM;
    loop {
        match program.output.recv_timeout(Duration::from_millis(100)) {
            Ok(more) => bytes.extend(more),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if Instant::now() > until {
            return Err(Why::Asks);
        }
        if let Some((asks, answer)) = next
            && shown(&bytes[from..]).contains(asks)
        {
            program.press(answer).map_err(|_| Why::Asks)?;
            (from, next) = (bytes.len(), answers.next());
        }
    }
    // Its words for a token it does not take are many, and its own check says it plainly.
    Ok(next.is_none() && account::twg_has_its_own())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_email_and_a_token_are_read_in_either_order() {
        let both = Some(("ada@example.com", "ATx=1"));
        assert_eq!(pair("ada@example.com ATx=1"), both);
        assert_eq!(pair("ATx=1  ada@example.com"), both);
        for other in ["ATx=1", "ada@example.com", "a b", "ada@example.com a b", ""] {
            assert_eq!(pair(other), None, "{other:?}");
        }
    }
}
