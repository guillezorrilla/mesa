//! A sign-in that runs on a machine, an agent's or a code host's, with its pages opened here and the code
//! the person pastes passed on (ADR-0050). The machine is not trusted with this Mac's browser: only a
//! page of that very sign-in is opened, each once, and only what is known is said.

use std::process::ExitCode;

use super::link::{Link, Turn};
use super::store::{self, Machine};
use crate::agents::sign_in::command::named;
use crate::agents::sign_in::talk::{Said, Talk, Why};
use crate::agents::sign_in::ways::{Way, is_page_code};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::interrupt;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Signing in")?;
    let machine = store::find(call.arg("name"))?;
    let way = named(call.arg("agent"))?;
    let end = followed(call, &machine, &["agents", "sign-in", way.agent], &[way])?;
    if end.is_err() && !call.json {
        by_hand(&machine, way);
    }
    Ok(ExitCode::from(u8::from(end.is_err())))
}

/// Says how the person does `way` in a terminal instead.
pub(super) fn by_hand(machine: &Machine, way: &Way) {
    eprintln!(
        "Run it there yourself: {} '{}'",
        machine.terminal_by_hand(),
        way.command_there()
    );
}

/// `command` on `machine`, a sign-in in these `ways`, followed to its end, which is said and given.
pub(super) fn followed(
    call: &Call,
    machine: &Machine,
    command: &[&str],
    ways: &[&Way],
) -> Result<Result<(), Why>, Failure> {
    let mut link = Link::open(machine)?;
    let talk = Talk::new(call.json);
    interrupt::watch();
    let args = command.iter().chain(&["--json"]).map(|w| (*w).to_owned());
    let args: Vec<String> = args.collect();
    let mut end = Err(Why::Lost);
    // Codes go only to an agent that asked for one.
    let mut asked = false;
    // The ways whose page was not opened yet.
    let mut ways = ways.to_vec();
    let mut open = |url: &str| {
        let at = ways.iter().position(|way| way.page(url).is_some())?;
        let url = ways.remove(at).page(url)?;
        // One that does not open is still said, for the person to open.
        let _ = crate::sessions::input::browser_open::open_external(&url);
        Some(url)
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
                let Some(url) = code_is_plain.then(|| open(&url)).flatten() else {
                    end = Err(Why::NoPage);
                    return Turn::Stop;
                };
                asked = code.is_none();
                talk.say(&Said::Page { url, code });
            }
            Some(Said::Token { url, scopes }) => {
                let Some(url) = open(&url) else {
                    end = Err(Why::NoPage);
                    return Turn::Stop;
                };
                asked = true;
                talk.say(&Said::Token { url, scopes });
            }
            Some(Said::Choose(names)) => {
                asked = true;
                talk.say(&Said::Choose(names));
            }
            Some(said) => talk.say(&said),
        }
        Turn::Wait
    });
    talk.say(&Said::End(end));
    Ok(end)
}
