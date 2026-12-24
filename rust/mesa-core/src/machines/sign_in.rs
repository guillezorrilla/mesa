//! `mesa machines sign-in`: an agent's sign-in that runs on a machine, with its page opened here and the
//! code the person pastes passed on (ADR-0050). The machine is not trusted with this Mac's browser: only
//! a page of that agent's own sign-in is opened, and only what is known is said.

use std::process::ExitCode;

use super::link::{Link, Turn};
use super::store;
use crate::agents::sign_in::command::named;
use crate::agents::sign_in::talk::{Said, Talk, Why};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::interrupt;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Signing in")?;
    let machine = store::find(call.arg("name"))?;
    let way = named(call.arg("agent"))?;
    let mut link = Link::open(&machine)?;
    let talk = Talk::new(call.json);
    interrupt::watch();
    let args = ["agents", "sign-in", way.agent, "--json"].map(str::to_owned);
    let mut end = Err(Why::Lost);
    // Codes go only to an agent that asked for one.
    let mut asked = false;
    // One page a sign-in.
    let mut paged = false;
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
                let code_is_plain = code
                    .as_deref()
                    .is_none_or(crate::agents::sign_in::ways::is_page_code);
                let first = !std::mem::replace(&mut paged, true);
                let Some(url) = way.page(&url).filter(|_| code_is_plain && first) else {
                    end = Err(Why::NoPage);
                    return Turn::Stop;
                };
                asked = code.is_none();
                // One that does not open is still said, for the person to open.
                let _ = crate::sessions::input::browser_open::open_external(&url);
                talk.say(&Said::Page { url, code });
            }
            Some(said) => talk.say(&said),
        }
        Turn::Wait
    });
    talk.say(&Said::End(end));
    if end.is_err() && !call.json {
        eprintln!(
            "Run it there yourself: ssh -t {} '{}'",
            machine.way.by_hand(),
            way.command_there()
        );
    }
    Ok(ExitCode::from(u8::from(end.is_err())))
}
