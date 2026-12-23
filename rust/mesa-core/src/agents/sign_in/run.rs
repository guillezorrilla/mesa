//! One sign-in on this computer: the agent installed when it is not there, its own sign-in run in a hidden
//! terminal, the address found in what it prints, and the code typed into it.

use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use super::hidden_terminal::{HiddenTerminal, shown};
use super::talk::{Said, Talk, Why};
use super::ways::{Way, is_page_code};
use crate::agents::command::binary;

/// How long an installer may take: each downloads some hundred megabytes.
const INSTALL_S: u64 = 15 * 60;
/// For the address to show.
const PAGE: Duration = Duration::from_secs(60);
/// For the person, as long as an agent's own code is good for.
const PERSON: Duration = Duration::from_secs(15 * 60);
/// For the agent to end once it has the code.
const AGENT: Duration = Duration::from_secs(90);
const LOOK: Duration = Duration::from_millis(100);

pub fn sign_in(way: &Way, talk: &Talk) -> Result<(), Why> {
    let (program, install) = binary(way.agent).ok_or(Why::Install)?;
    let there = || crate::shared::programs::which::on_path(program);
    if !there() {
        talk.say(&Said::Installing);
        // Its words are not kept: an installer's say little that helps a person.
        crate::shared::process::shell(install, INSTALL_S, &[], b"")
            .filter(|ran| ran.ok && there())
            .ok_or(Why::Install)?;
    }
    let mut agent = HiddenTerminal::start(program, way.words).map_err(|_| Why::NoPage)?;
    let ended = talked(way, talk, &mut agent);
    drop(agent);
    ended?;
    talk.say(&Said::Checking);
    match super::accounts::signed_in(way.agent) {
        Some(false) => Err(Why::Refused),
        _ => Ok(()),
    }
}

/// The page and the code in `text`, once both are there and whole.
fn page(way: &Way, text: &str) -> Option<Said> {
    // What nothing follows yet may still grow.
    let whole = &text[..text.rfind(char::is_whitespace)?];
    let url = whole.split_whitespace().find_map(|word| way.page(word))?;
    let code = match way.asks {
        Some(asks) if text.contains(asks) => None,
        Some(_) => return None,
        None => Some(whole.split_whitespace().find(|word| is_page_code(word))?),
    };
    Some(Said::Page {
        url,
        code: code.map(str::to_owned),
    })
}

/// Until the agent ends by itself.
fn talked(way: &Way, talk: &Talk, agent: &mut HiddenTerminal) -> Result<(), Why> {
    let mut bytes = Vec::new();
    let mut page_said = false;
    // Where what it says after the last code starts.
    let mut answered_at = None;
    let mut until = Instant::now() + PAGE;
    loop {
        match agent.output.recv_timeout(LOOK) {
            Ok(more) => bytes.extend(more),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) if page_said => return Ok(()),
            Err(RecvTimeoutError::Disconnected) => return Err(Why::NoPage),
        }
        if Instant::now() > until {
            return Err(if page_said {
                Why::TimedOut
            } else {
                Why::NoPage
            });
        }
        if !page_said {
            let Some(page) = page(way, &shown(&bytes)) else {
                continue;
            };
            talk.say(&page);
            (page_said, until) = (true, Instant::now() + PERSON);
        }
        if let (Some(from), Some(asks)) = (answered_at, way.asks)
            && shown(&bytes[from..]).contains(asks)
        {
            talk.say(&Said::Again);
            (answered_at, until) = (None, Instant::now() + PERSON);
        }
        if way.asks.is_some()
            && answered_at.is_none()
            && let Ok(code) = talk.codes.try_recv()
        {
            answered_at = Some(bytes.len());
            agent.enter(&code).map_err(|_| Why::Refused)?;
            until = Instant::now() + AGENT;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ways::way;
    use super::*;

    #[test]
    fn a_page_is_said_once_it_is_whole() {
        let claude = way("claude").unwrap();
        let text = "Opening browser\r\nhttps://claude.ai/oauth/authorize?a=1\r\nPaste code here if prompted > ";
        assert!(page(claude, "visit:\r\nhttps://claude.ai/oauth/au").is_none());
        assert!(page(claude, "https://claude.ai/oauth/authorize?a=1\r\n").is_none());
        let url = "https://claude.ai/oauth/authorize?a=1".to_owned();
        assert_eq!(page(claude, text), Some(Said::Page { url, code: None }));
        let elsewhere = "https://example.com/oauth/authorize\r\nPaste code here > ";
        assert!(page(claude, elsewhere).is_none());
    }

    #[test]
    fn codexs_code_is_for_its_page() {
        let codex = way("codex").unwrap();
        let text = "1. Open this link\r\n   https://auth.openai.com/codex/device\r\n2. Enter this one-time code (expires)\r\n   IR6F-LMKZA\r\n";
        let Some(Said::Page { url, code }) = page(codex, text) else {
            panic!("no page");
        };
        assert_eq!(url, "https://auth.openai.com/codex/device");
        assert_eq!(code.as_deref(), Some("IR6F-LMKZA"));
    }
}
