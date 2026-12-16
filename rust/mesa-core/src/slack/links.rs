//! The Socket Mode connection kept up (docs/spikes/slack-socket-mode.md): the next one is opened
//! before Slack closes the one it warns of, and a lost one is dialed again.

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use serde_json::{Value, json};

use crate::shared::state::now_ms;
use crate::shared::ws;
use crate::slack::api::{self, Refused};
use crate::slack::mark::Mark;

/// How long one wait for a word lasts.
const WAIT: Duration = Duration::from_millis(250);
/// A wait that ran this much longer than asked means the Mac slept.
const WOKE_MS: i64 = 30_000;
/// The least time between two dials, which keeps them under Slack's 50 a minute, and the first wait
/// after a miss.
const RETRY_MS: i64 = 2000;
/// The longest wait between two dials.
const BACKOFF_MS: i64 = 60_000;
/// How long a dial may take to say hello.
const HELLO_MS: i64 = 30_000;
/// How long a connection Slack is about to close is still heard once another is up.
const DRAIN_MS: i64 = 60_000;
/// How long a connection may be silent before it is pinged. Slack pings more often than this.
const QUIET: Duration = Duration::from_secs(30);

struct Link {
    id: u64,
    socket: ws::Socket,
    dialed: i64,
    /// Slack said hello on it.
    up: bool,
    /// When Slack said it will close it.
    leaving: Option<i64>,
}

enum Word {
    Url(Result<String, Refused>),
    Said(u64, ws::Event),
}

/// Why the listener ends.
pub(crate) enum End {
    /// Slack was disconnected or connected again here: this listener is no longer the one.
    LetGo,
    /// The person pressed Ctrl-C.
    Interrupted,
    /// Slack's code for what no retry mends.
    Stopped(String),
}

/// What an envelope was.
pub(crate) enum Took {
    New,
    Nothing,
    /// It could not be saved, so Slack must send it again.
    Failed,
}

/// Asks Slack for a connection's URL, off the loop, which must ack what it hears meanwhile.
fn ask(app: &str, words: &Sender<Word>) {
    let (app, words) = (app.to_owned(), words.clone());
    std::thread::spawn(move || {
        let url = api::call("apps.connections.open", &app, &[]).and_then(|answer| {
            let url = answer["url"].as_str().filter(|url| {
                url.starts_with("wss://")
                    || cfg!(debug_assertions) && url.starts_with("ws://127.0.0.1:")
            });
            url.map(str::to_owned).ok_or(Refused::new("no_url"))
        });
        let _ = words.send(Word::Url(url));
    });
}

fn say(what: &str) {
    eprintln!("{} {what}", crate::shared::state::now_iso());
}

/// Holds the connection until it must end. `take` gets each envelope and saves what it needs of it
/// before this acks it.
pub(crate) fn hold(app: &str, mark: &mut Mark, mut take: impl FnMut(&Value) -> Took) -> End {
    let (words, heard) = channel();
    let mut links: Vec<Link> = Vec::new();
    let (mut ids, mut misses, mut asking) = (0_u64, 0_u32, false);
    let (mut dial_at, mut turn) = (0_i64, now_ms());
    let mut was_up = false;
    let wait_for = |misses: u32| (RETRY_MS * 2_i64.pow(misses.min(16) - 1)).min(BACKOFF_MS);
    loop {
        let word = heard.recv_timeout(WAIT).ok();
        let at = now_ms();
        match word {
            Some(Word::Url(Ok(url))) => {
                (asking, ids) = (false, ids + 1);
                let (id, words) = (ids, words.clone());
                let socket = ws::connect_watched(&url, QUIET, move |event| {
                    let _ = words.send(Word::Said(id, event));
                });
                links.push(Link {
                    id,
                    socket,
                    dialed: at,
                    up: false,
                    leaving: None,
                });
            }
            Some(Word::Url(Err(refused))) => {
                asking = false;
                if refused.token() {
                    return stop(links, mark, at, refused.code);
                }
                misses += 1;
                let asked = refused.wait.unwrap_or(0).min(3600) as i64 * 1000;
                dial_at = at + wait_for(misses).max(asked);
            }
            Some(Word::Said(id, ws::Event::Close)) => {
                if links.iter().any(|l| l.id == id && !l.up) {
                    misses += 1;
                    dial_at = at + wait_for(misses);
                }
                links.retain(|l| l.id != id);
            }
            Some(Word::Said(id, ws::Event::Message(text))) => {
                let said = crate::shared::js_json::parse(&text).flatten();
                let said = said.unwrap_or_default();
                let link = links.iter_mut().find(|l| l.id == id);
                if let Some(envelope) = said["envelope_id"].as_str() {
                    let took = take(&said);
                    if matches!(took, Took::New) {
                        mark.event(at);
                    }
                    // A connection already let go cannot ack: Slack sends it again on the next.
                    if let (Some(link), Took::New | Took::Nothing) = (link, took) {
                        let ack = json!({"envelope_id": envelope});
                        link.socket.send(ack.to_string());
                    }
                } else if let Some(link) = link {
                    match said["type"].as_str() {
                        Some("hello") => {
                            (link.up, misses, was_up) = (true, 0, true);
                            mark.hello(at);
                            say("connected");
                        }
                        Some("disconnect") if said["reason"] == "link_disabled" => {
                            return stop(links, mark, at, "link_disabled".into());
                        }
                        Some("disconnect") => link.leaving = Some(at),
                        _ => {}
                    }
                }
            }
            Some(Word::Said(_, ws::Event::Open)) | None => {}
        }
        if at - turn > WOKE_MS {
            say("woke from sleep");
            for link in links.drain(..) {
                link.socket.close();
            }
            (misses, dial_at) = (0, at);
        }
        links.retain(|link| {
            let dead = !link.up && at - link.dialed > HELLO_MS;
            if dead {
                misses += 1;
                dial_at = at + wait_for(misses);
                link.socket.close();
            }
            !dead
        });
        let staying = links.iter().any(|l| l.up && l.leaving.is_none());
        links.retain(|link| {
            let done = staying && link.leaving.is_some_and(|since| at - since > DRAIN_MS);
            if done {
                link.socket.close();
            }
            !done
        });
        if was_up && !links.iter().any(|l| l.up) {
            was_up = false;
            // After a sleep the gap began at the last turn before it.
            mark.lost(if at - turn > WOKE_MS { turn } else { at });
            say("connection lost");
        }
        turn = at;
        if !mark.mine() {
            close(links);
            return End::LetGo;
        }
        if crate::shared::interrupt::pressed() {
            close(links);
            mark.let_go(at);
            return End::Interrupted;
        }
        mark.beat(at);
        if !asking && at >= dial_at && links.iter().all(|l| l.leaving.is_some()) {
            (asking, dial_at) = (true, at + RETRY_MS);
            ask(app, &words);
        }
    }
}

fn close(links: Vec<Link>) {
    for link in links {
        link.socket.close();
    }
}

fn stop(links: Vec<Link>, mark: &mut Mark, at: i64, reason: String) -> End {
    close(links);
    mark.lost(at);
    mark.stopped(at, &reason);
    say(&format!("stopped: {reason}"));
    End::Stopped(reason)
}
