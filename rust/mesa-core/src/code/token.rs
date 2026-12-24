//! The token git at a host signs in with where the host's program has none to give: asked of the person
//! once, tried before it is kept, and given to git alone, for that host over https alone.

use std::io::Read;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use super::account::{self, Login};
use super::hosts::{Host, of};
use super::projects::{Tried, tried};
use super::settings;
use crate::agents::sign_in::hidden_terminal::{HiddenTerminal, shown};
use crate::agents::sign_in::run::PERSON;
use crate::agents::sign_in::talk::{Said, Talk, Why};
use crate::agents::sign_in::ways::Way;
use crate::shared::keychain;

const SERVICE: &str = "mesa-code";
/// Whose name Bitbucket takes a token under.
const USER: &str = "x-bitbucket-api-token-auth";
/// How long the program may take with it.
const PROGRAM: Duration = Duration::from_secs(60);

pub fn kept(host: &Host) -> Option<String> {
    keychain::get(SERVICE, host.host)?.ok()?
}

pub fn forget(host: &Host) -> Result<(), String> {
    keychain::answered(keychain::delete(SERVICE, host.host)).map(|_| ())
}

/// Whether git gets on with `token` at `project`, a folder whose code is at `host`.
pub fn works(host: &Host, token: &str, project: Option<&str>) -> bool {
    let Some(project) = project else {
        return true;
    };
    let say = format!("!printf 'username={USER}\\npassword=%s\\n' \"$MESA_CODE_TOKEN\" #");
    let rules = settings::helped(host, &say)
        .into_iter()
        .chain(settings::to_https(host));
    let rules: Vec<String> = rules.map(|(key, value)| format!("{key}={value}")).collect();
    let with: Vec<&str> = rules
        .iter()
        .flat_map(|rule| ["-c", rule.as_str()])
        .collect();
    let got = tried(project, &with, &[("MESA_CODE_TOKEN", token)]);
    !matches!(got, Tried::Refused | Tried::Unsigned)
}

/// The page that makes one, and what it is to allow: said by the machine, and by a Mac in its own words.
pub fn page(host: &Host) -> Option<Said> {
    let (way, scopes) = host.token.as_ref()?;
    let (at, path) = way.pages[0];
    Some(Said::Token {
        url: format!("https://{at}{path}"),
        scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
    })
}

/// Asks for one until it is taken, and keeps it. The program gets it too, unless it `has` one that works.
pub fn ask(
    host: &Host,
    way: &Way,
    has: bool,
    project: Option<&str>,
    talk: &Talk,
) -> Result<(), Why> {
    if let Some(page) = page(host) {
        talk.say(&page);
    }
    let until = Instant::now() + PERSON;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        let token = match talk.codes.recv_timeout(left) {
            Ok(token) => token,
            Err(RecvTimeoutError::Timeout) => return Err(Why::TimedOut),
            Err(RecvTimeoutError::Disconnected) => return Err(Why::Lost),
        };
        talk.say(&Said::Checking);
        let plain = token.bytes().all(|b| b.is_ascii_graphic());
        if plain && works(host, &token, project) && (has || given(host, way, &token)?) {
            return match keychain::set(SERVICE, host.host, &token) {
                Some(Ok(())) => Ok(()),
                _ => Err(Why::Settings),
            };
        }
        talk.say(&Said::Again);
    }
}

/// Gives `token` to the program's own setup, which tries it: whether it works there now.
fn given(host: &Host, way: &Way, token: &str) -> Result<bool, Why> {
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
    Ok(next.is_none() && account::read(host).token == Login::Works)
}

/// `mesa code credential get`, as git asks it: what it wants on stdin, and the answer on stdout. For another
/// host, or without TLS, it says nothing.
pub fn credential(operation: &str) {
    let mut asked = String::new();
    let _ = std::io::stdin().take(1 << 16).read_to_string(&mut asked);
    let said = |key: &str| {
        let mut lines = asked.lines().filter_map(|line| line.split_once('='));
        lines.find(|(name, _)| *name == key).map(|(_, value)| value)
    };
    if operation != "get" || said("protocol") != Some("https") {
        return;
    }
    let host = said("host")
        .and_then(of)
        .filter(|host| host.token.is_some());
    if let Some(token) = host.and_then(kept) {
        println!("username={USER}\npassword={token}");
    }
}
