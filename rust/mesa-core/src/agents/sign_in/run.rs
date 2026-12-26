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
pub const PERSON: Duration = Duration::from_secs(15 * 60);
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

/// A question with a list of names, as the program draws it: `◆` before what it asks, `●` before the name it
/// stands on, `○` before the others, and `└` below them.
struct Choice {
    names: Vec<String>,
    at: usize,
}

impl Choice {
    /// The last one asked in `text`, once all of it is there. One Mesa cannot read has no names.
    fn read(text: &str) -> Option<Choice> {
        let asked = &text[text.rfind('◆')?..];
        let asked = &asked[..asked.find('└')?];
        let mut read = Choice {
            names: Vec::new(),
            at: 0,
        };
        for line in asked.lines().skip(1) {
            let line = line.trim_start_matches('│').trim();
            if let Some(name) = line.strip_prefix('●') {
                read.at = read.names.len();
                read.names.push(name.trim().to_owned());
            } else if let Some(name) = line.strip_prefix('○') {
                read.names.push(name.trim().to_owned());
            } else if !line.is_empty() {
                // A list longer than it draws.
                read.names.clear();
                break;
            }
        }
        Some(read)
    }

    /// What is typed to take `name`.
    fn keys(&self, name: &str) -> Option<String> {
        let to = self.names.iter().position(|one| one == name)?;
        let step = if to < self.at { "\x1b[A" } else { "\x1b[B" };
        Some(step.repeat(to.abs_diff(self.at)) + "\r")
    }
}

/// Until the agent ends by itself.
pub fn talked(way: &Way, talk: &Talk, agent: &mut HiddenTerminal) -> Result<(), Why> {
    let mut bytes = Vec::new();
    let mut page_said = false;
    // Where what it says after the last code starts.
    let mut answered_at = None;
    // Where what it says after its page starts, and what it still asks there.
    let mut paged_at = 0;
    let mut keys = way.keys.iter();
    let mut key = keys.next();
    // A choice it waits for: its names, and the one it stands on.
    let mut choice: Option<Choice> = None;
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
        if let Some((asks, answer)) = key
            && shown(&bytes[paged_at..]).contains(asks)
        {
            agent.press(answer).map_err(|_| Why::Refused)?;
            (paged_at, key) = (bytes.len(), keys.next());
        }
        if key.is_none()
            && !way.keys.is_empty()
            && choice.is_none()
            && let Some(asked) = Choice::read(&shown(&bytes[paged_at..]))
        {
            if asked.names.len() < 2 {
                return Err(Why::Asks);
            }
            talk.say(&Said::Choose(asked.names.clone()));
            (choice, until) = (Some(asked), Instant::now() + PERSON);
        }
        if let Some(asked) = &choice
            && let Ok(name) = talk.codes.try_recv()
        {
            let Some(keys) = asked.keys(&name) else {
                talk.say(&Said::Again(None));
                continue;
            };
            agent.press(&keys).map_err(|_| Why::Refused)?;
            (paged_at, choice, until) = (bytes.len(), None, Instant::now() + AGENT);
        }
        if let (Some(from), Some(asks)) = (answered_at, way.asks)
            && shown(&bytes[from..]).contains(asks)
        {
            talk.say(&Said::Again(None));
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
    fn a_choice_is_read_once_it_is_whole() {
        let text = "◆  Choose a site\r\n│  ○ kelp.example\r\n│  ● tide.example (last)\r\n│  ○ dune.example\r\n";
        assert!(Choice::read(text).is_none());
        let choice = Choice::read(&format!("{text}└\r\n")).unwrap();
        assert_eq!(choice.names.len(), 3);
        assert_eq!(choice.keys("dune.example").unwrap(), "\x1b[B\r");
        assert_eq!(choice.keys("kelp.example").unwrap(), "\x1b[A\r");
        assert_eq!(choice.keys("other"), None);
        let other = Choice::read("◆  Your site\r\n│  _\r\n└").unwrap();
        assert!(other.names.is_empty());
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
