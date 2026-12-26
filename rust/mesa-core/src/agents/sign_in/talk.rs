//! What a sign-in says and hears, one line each: JSON for a program, words for a person. The same on the
//! machine and on the Mac, which passes it on.
//!   says:  {"type":"installing"}, {"type":"page","url","code"}, {"type":"token","url","scopes","uses"},
//!          {"type":"choose","names"}, {"type":"again","lacks"}, {"type":"checking"}, {"type":"end","ok","reason"}
//!   hears: {"code":"..."}, which is the email and the token, or the name, where one of those was asked

use std::io::{BufRead, IsTerminal, Write};
use std::sync::mpsc::{Receiver, channel};

use serde_json::{Value, json};

/// What a token lacks that was made without scopes, in `Said::Again`.
pub const NO_SCOPES: &str = "scopes";

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// The agent was not there.
    Installing,
    /// The address to open, and the code its page asks for; with none the page gives one to paste.
    Page {
        url: String,
        code: Option<String>,
    },
    /// The page where the person makes a token to paste after their email, what it must allow, and what each
    /// of those is for.
    Token {
        url: String,
        scopes: Vec<String>,
        uses: Vec<String>,
    },
    /// One of these is to be chosen.
    Choose(Vec<String>),
    /// The code is not taken, and another is asked for: with what a token was not allowed to do, when it is that.
    Again(Option<String>),
    Checking,
    /// Signed in, or why not.
    End(Result<(), Why>),
}

/// Why a sign-in did not come to its end. The agent's own words are not among them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    Install,
    NoPage,
    Refused,
    TimedOut,
    Lost,
    /// A download that is not what its maker published.
    Checksum,
    /// It asks something Mesa has no answer for.
    Asks,
    /// Its maker's terms are not agreed to.
    Terms,
    /// A file of settings cannot be written.
    Settings,
    /// The account is one that was signed in already.
    Same,
    /// Its program is too old for more than one account.
    Old,
}

const WHYS: [(Why, &str); 11] = [
    (Why::Install, "install"),
    (Why::NoPage, "no-page"),
    (Why::Refused, "refused"),
    (Why::TimedOut, "timed-out"),
    (Why::Lost, "lost"),
    (Why::Checksum, "checksum"),
    (Why::Asks, "asks"),
    (Why::Terms, "terms"),
    (Why::Settings, "settings"),
    (Why::Same, "same"),
    (Why::Old, "old"),
];

impl Why {
    fn code(self) -> &'static str {
        WHYS.iter().find(|w| w.0 == self).map_or("", |w| w.1)
    }

    fn words(self) -> &'static str {
        match self {
            Why::Install => "What it needs could not be installed.",
            Why::NoPage => "It gave no sign-in page that Mesa knows.",
            Why::Refused => "The sign-in was not accepted.",
            Why::TimedOut => "The sign-in took too long.",
            Why::Lost => "The connection ended before the sign-in did.",
            Why::Checksum => {
                "The download is not what its maker published, so it was not installed."
            }
            Why::Asks => "It asks something that Mesa cannot answer.",
            Why::Terms => "Its maker's terms come first: read them, then run this with --agree.",
            Why::Settings => "The machine's settings could not be written.",
            Why::Same => {
                "That account was signed in already. Sign in to the other one in your browser first, then try again."
            }
            Why::Old => "The gh there is too old for two accounts. Update it, then try again.",
        }
    }
}

/// A list of short lines, with nothing in them that a terminal obeys.
fn texts(list: &Value) -> Option<Vec<String>> {
    let plain = |text: &&str| text.len() <= 200 && !text.chars().any(char::is_control);
    let list = list.as_array().filter(|list| list.len() <= 100)?;
    let texts = list.iter().map(|one| one.as_str().filter(plain));
    texts.map(|one| one.map(str::to_owned)).collect()
}

impl Said {
    fn json(&self) -> Value {
        match self {
            Said::Installing => json!({"type": "installing"}),
            Said::Page { url, code } => json!({"type": "page", "url": url, "code": code}),
            Said::Token { url, scopes, uses } => {
                json!({"type": "token", "url": url, "scopes": scopes, "uses": uses})
            }
            Said::Choose(names) => json!({"type": "choose", "names": names}),
            Said::Again(lacks) => json!({"type": "again", "lacks": lacks}),
            Said::Checking => json!({"type": "checking"}),
            Said::End(end) => {
                json!({"type": "end", "ok": end.is_ok(), "reason": end.err().map(Why::code)})
            }
        }
    }

    /// A line of the machine's. Only what is known is read of it.
    pub fn read(line: &str) -> Option<Said> {
        let line: Value = serde_json::from_str(line).ok()?;
        Some(match line["type"].as_str()? {
            "installing" => Said::Installing,
            "page" => Said::Page {
                url: line["url"].as_str()?.to_owned(),
                code: line["code"].as_str().map(str::to_owned),
            },
            "token" => Said::Token {
                url: line["url"].as_str()?.to_owned(),
                scopes: texts(&line["scopes"])?,
                uses: texts(&line["uses"]).unwrap_or_default(),
            },
            "choose" => Said::Choose(texts(&line["names"])?),
            "again" => Said::Again(line["lacks"].as_str().map(str::to_owned)),
            "checking" => Said::Checking,
            "end" if line["ok"] == true => Said::End(Ok(())),
            "end" => {
                let why = WHYS.iter().find(|w| line["reason"] == w.1);
                Said::End(Err(why.map_or(Why::Refused, |w| w.0)))
            }
            _ => return None,
        })
    }

    fn words(&self) -> String {
        match self {
            Said::Installing => "Installing what it needs.".to_owned(),
            Said::Page { url, code: None } => {
                format!(
                    "Sign in at {url}\nPaste the code it gives you (it is not shown), then Enter:"
                )
            }
            Said::Page {
                url,
                code: Some(code),
            } => format!("Sign in at {url}\nType this code there: {code}"),
            Said::Token { url, scopes, uses } => {
                let uses = uses.iter().map(String::as_str).chain(std::iter::repeat(""));
                let each = scopes.iter().zip(uses);
                let each: String = each
                    .map(|(scope, what)| format!("\n  {scope} {what}"))
                    .collect();
                format!(
                    "Make a token at {url}\nPress \"Create API token with scopes\" and choose Bitbucket. It may:{each}\nType your Atlassian email, a space, and paste the token (it is not shown), then Enter:"
                )
            }
            Said::Choose(names) => format!(
                "Choose one: {}\nType it (it is not shown), then Enter:",
                names.join(", ")
            ),
            Said::Again(None) => {
                "That was not accepted. Copy all of it and paste it again:".to_owned()
            }
            Said::Again(Some(lacks)) if lacks == NO_SCOPES => {
                "That token was made without scopes. Make one with \"Create API token with scopes\", and paste it:".to_owned()
            }
            Said::Again(Some(lacks)) => {
                format!("That token may not {lacks}. Make another that may, and paste it:")
            }
            Said::Checking => "Checking.".to_owned(),
            Said::End(Ok(())) => "Signed in.".to_owned(),
            Said::End(Err(why)) => why.words().to_owned(),
        }
    }
}

/// Where a sign-in is said and its code heard.
pub struct Talk {
    json: bool,
    /// The codes, as they are given; it ends when nobody listens any more.
    pub codes: Receiver<String>,
    _hidden: Option<NoEcho>,
}

impl Talk {
    pub fn new(json: bool) -> Talk {
        let hidden = std::io::stdin().is_terminal().then(NoEcho::new).flatten();
        let (give, codes) = channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let code = match json {
                    true => serde_json::from_str::<Value>(&line)
                        .ok()
                        .and_then(|line| line["code"].as_str().map(str::to_owned)),
                    false => Some(line),
                };
                let code = code.map(|code| code.trim().to_owned());
                if let Some(code) = code.filter(|code| is_code(code))
                    && give.send(code).is_err()
                {
                    return;
                }
            }
        });
        Talk {
            json,
            codes,
            _hidden: hidden,
        }
    }

    pub fn say(&self, said: &Said) {
        let line = match self.json {
            true => said.json().to_string(),
            false => said.words(),
        };
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{line}").and_then(|()| out.flush());
    }
}

/// One line of plain characters, so it types nothing but itself.
fn is_code(code: &str) -> bool {
    (1..=4000).contains(&code.len()) && !code.chars().any(char::is_control)
}

/// The terminal shows nothing of what is typed until this drops.
struct NoEcho(libc::termios);

impl NoEcho {
    fn new() -> Option<NoEcho> {
        // SAFETY: a zeroed termios is a valid one to read into, and 0 is this process's stdin.
        let mut now: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(0, &mut now) } != 0 {
            return None;
        }
        let before = now;
        now.c_lflag &= !libc::ECHO;
        // SAFETY: as above.
        (unsafe { libc::tcsetattr(0, libc::TCSANOW, &now) } == 0).then_some(NoEcho(before))
    }
}

impl Drop for NoEcho {
    fn drop(&mut self) {
        // SAFETY: the settings read in `new`, given back.
        unsafe { libc::tcsetattr(0, libc::TCSANOW, &self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_reads_back_and_nothing_else_does() {
        for said in [
            Said::Installing,
            Said::Page {
                url: "https://claude.ai/x".into(),
                code: Some("AB12-CD34".into()),
            },
            Said::Token {
                url: "https://id.atlassian.com/x".into(),
                scopes: vec!["read".into()],
                uses: vec!["to read".into()],
            },
            Said::Choose(vec!["tide".into(), "kelp".into()]),
            Said::Again(None),
            Said::Again(Some("read".into())),
            Said::Checking,
            Said::End(Ok(())),
            Said::End(Err(Why::TimedOut)),
        ] {
            assert_eq!(Said::read(&said.json().to_string()), Some(said));
        }
        assert_eq!(Said::read("Welcome to tide"), None);
        let obeyed = json!({"type": "choose", "names": ["a\x1b[2J"]});
        assert_eq!(Said::read(&obeyed.to_string()), None);
        assert_eq!(Said::read(r#"{"type":"code","code":"x"}"#), None);
    }

    #[test]
    fn a_code_is_one_line_of_plain_characters() {
        assert!(is_code("4/0Ab_c#d-e"));
        for other in ["", "a\rb", "a\x1b[A", "a\nb"] {
            assert!(!is_code(other), "{other:?}");
        }
    }
}
