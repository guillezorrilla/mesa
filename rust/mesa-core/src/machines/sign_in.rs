//! A sign-in that runs on a machine, an agent's or a code host's, with its pages opened here and the code
//! the person pastes passed on (ADR-0050). The machine is not trusted with this Mac's browser: only a
//! page of that very sign-in is opened, each once, and only what is known is said.

use std::process::ExitCode;

use super::link::{Link, Turn};
use super::store::{self, Machine};
use crate::agents::sign_in::command::named;
use crate::agents::sign_in::talk::{NO_SCOPES, Said, Talk, Why};
use crate::agents::sign_in::ways::{Way, is_page_code};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::interrupt;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Signing in")?;
    let machine = store::find(call.arg("name"))?;
    let way = named(call.arg("agent"))?;
    let end = followed(call, &machine, &["agents", "sign-in", way.agent], way, None)?;
    if end.is_err() && !call.json {
        by_hand(&machine, &way.command_there());
    }
    Ok(ExitCode::from(u8::from(end.is_err())))
}

/// `mesa machines welcome`: an agent's own first pages there, in this terminal. It takes no command: the app runs
/// it in a window after a press.
pub fn welcome(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Answering an agent's first questions")?;
    let machine = store::find(call.arg("name"))?;
    let way = named(call.arg("agent"))?;
    let words = ["mesa", "agents", "welcome", way.agent].map(str::to_owned);
    let line = super::ssh::terminal(&machine, &words);
    Ok(crate::shared::process::become_argv(&line))
}

/// Says how the person runs `command` in a terminal instead.
pub(super) fn by_hand(machine: &Machine, command: &str) {
    eprintln!(
        "Run it there yourself: {} '{command}'",
        machine.terminal_by_hand()
    );
}

/// `command` on `machine`, a sign-in in this `way`, followed to its end, which is said and given. `token` is
/// what this Mac says when the machine waits for one: which page, and what it is to allow, are not the
/// machine's to say.
pub(super) fn followed(
    call: &Call,
    machine: &Machine,
    command: &[&str],
    way: &Way,
    mut token: Option<Said>,
) -> Result<Result<(), Why>, Failure> {
    let mut link = Link::open(machine)?;
    let talk = Talk::new(call.json);
    interrupt::watch();
    let args = command.iter().chain(&["--json"]).map(|w| (*w).to_owned());
    let args: Vec<String> = args.collect();
    let mut end = Err(Why::Lost);
    // Codes go only to an agent that asked for one.
    let mut asked = false;
    let mut opened = false;
    // What the token is to allow, by this Mac's list.
    let mut allowed: Vec<String> = Vec::new();
    // One that does not open is still said, for the person to open.
    let open = |url: &str| {
        let _ = crate::sessions::input::browser_open::open_external(url);
    };
    link.follow(&args, |line| {
        if interrupt::pressed() {
            return Turn::Stop;
        }
        let Some(line) = line else {
            return match asked.then(|| talk.codes.try_recv().ok()).flatten() {
                Some(code) => Turn::Write(serde_json::json!({"code": code}).to_string()),
                None => Turn::Wait,
            };
        };
        match Said::read(line) {
            None => {}
            Some(Said::End(ended)) => {
                end = ended;
                return Turn::Stop;
            }
            Some(Said::Page { url, code }) => {
                let code_is_plain = code.as_deref().is_none_or(is_page_code);
                let url = way.page(&url).filter(|_| code_is_plain && !opened);
                let Some(url) = url else {
                    end = Err(Why::NoPage);
                    return Turn::Stop;
                };
                opened = true;
                open(&url);
                asked = code.is_none();
                talk.say(&Said::Page { url, code });
            }
            Some(Said::Token { .. }) => {
                let Some(said) = token.take() else {
                    end = Err(Why::NoPage);
                    return Turn::Stop;
                };
                if let Said::Token { url, scopes, .. } = &said {
                    open(url);
                    allowed.clone_from(scopes);
                }
                asked = true;
                talk.say(&said);
            }
            Some(Said::Choose(names)) => {
                asked = true;
                talk.say(&Said::Choose(names));
            }
            Some(Said::Again(lacks)) => {
                talk.say(&Said::Again(lacks.filter(|lacks| {
                    allowed.contains(lacks) || (asked && lacks == NO_SCOPES)
                })));
            }
            Some(said) => talk.say(&said),
        }
        Turn::Wait
    });
    talk.say(&Said::End(end));
    Ok(end)
}
