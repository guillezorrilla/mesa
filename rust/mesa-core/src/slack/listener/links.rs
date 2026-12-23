//! The Socket Mode connection kept up (docs/spikes/slack-socket-mode.md): the next one is opened
//! before Slack closes the one it warns of, and a lost one is dialed again.

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use serde_json::{Value, json};

use crate::profile::managed::rules;
use crate::shared::net::ws;
use crate::shared::state::now_ms;
use crate::slack::api::{self, Refused};
use crate::slack::listener::mark::Mark;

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

fn say(what: &str) {
    eprintln!("{} {what}", crate::shared::state::now_iso());
}

/// How long to wait after `misses` dials in a row that gave no connection.
fn wait_for(misses: u32) -> i64 {
    (RETRY_MS * 2_i64.pow(misses.min(16) - 1)).min(BACKOFF_MS)
}

/// The connections held, and when the next one is dialed.
struct Links<'a> {
    app: &'a str,
    /// Where the connections and the dials say what they hear.
    words: Sender<Word>,
    held: Vec<Link>,
    /// The id of the last one dialed.
    last: u64,
    /// Dials in a row that gave no connection.
    misses: u32,
    /// Slack is being asked for the next one's URL.
    asking: bool,
    dial_at: i64,
}

impl Links<'_> {
    fn new(app: &str, words: Sender<Word>) -> Links<'_> {
        Links {
            app,
            words,
            held: Vec::new(),
            last: 0,
            misses: 0,
            asking: false,
            dial_at: 0,
        }
    }

    /// Asks Slack for the next connection's URL once none is asked for and Slack is closing every
    /// one held. Off the loop, which must ack what it hears meanwhile.
    fn ask(&mut self, at: i64) {
        if self.asking || at < self.dial_at || self.held.iter().any(|l| l.leaving.is_none()) {
            return;
        }
        (self.asking, self.dial_at) = (true, at + RETRY_MS);
        let (app, words) = (self.app.to_owned(), self.words.clone());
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

    fn dial(&mut self, url: &str, at: i64) {
        self.asking = false;
        self.last += 1;
        let (id, words) = (self.last, self.words.clone());
        let socket = ws::connect_watched(url, "slack.enabled", QUIET, move |event| {
            let _ = words.send(Word::Said(id, event));
        });
        self.held.push(Link {
            id,
            socket,
            dialed: at,
            up: false,
            leaving: None,
        });
    }

    /// Slack gave no URL, and asks for a wait of `seconds`.
    fn refused(&mut self, seconds: Option<u64>, at: i64) {
        self.asking = false;
        self.missed(at);
        let asked = seconds.unwrap_or(0).min(3600) as i64 * 1000;
        self.dial_at = self.dial_at.max(at + asked);
    }

    /// A dial gave no connection: the next waits longer.
    fn missed(&mut self, at: i64) {
        self.misses += 1;
        self.dial_at = at + wait_for(self.misses);
    }

    /// The connection `id` closed.
    fn closed(&mut self, id: u64, at: i64) {
        if self.held.iter().any(|l| l.id == id && !l.up) {
            self.missed(at);
        }
        self.held.retain(|l| l.id != id);
    }

    /// Closes each connection that is `done`: how many.
    fn close(&mut self, done: impl Fn(&Link) -> bool) -> usize {
        let before = self.held.len();
        self.held.retain(|link| {
            let done = done(link);
            if done {
                link.socket.close();
            }
            !done
        });
        before - self.held.len()
    }

    /// After a sleep no connection can be trusted: all are closed, and the next is dialed at once.
    fn woke(&mut self, at: i64) {
        self.close(|_| true);
        (self.misses, self.dial_at) = (0, at);
    }

    /// Lets go of each that said no hello in time, and of each Slack is closing once another is up.
    fn sweep(&mut self, at: i64) {
        for _ in 0..self.close(|l| !l.up && at - l.dialed > HELLO_MS) {
            self.missed(at);
        }
        if self.held.iter().any(|l| l.up && l.leaving.is_none()) {
            self.close(|l| l.leaving.is_some_and(|since| at - since > DRAIN_MS));
        }
    }
}

/// Holds the connection until it must end. `take` gets each envelope and saves what it needs of it
/// before this acks it.
pub(crate) fn hold(app: &str, mark: &mut Mark, mut take: impl FnMut(&Value) -> Took) -> End {
    let (words, heard) = channel();
    let mut links = Links::new(app, words);
    let (mut turn, mut was_up) = (now_ms(), false);
    loop {
        let word = heard.recv_timeout(WAIT).ok();
        let at = now_ms();
        if rules::ends(rules::on("slack.enabled")).is_some() {
            return stop(links, mark, at, api::TURNED_OFF.into());
        }
        match word {
            Some(Word::Url(Ok(url))) => links.dial(&url, at),
            Some(Word::Url(Err(refused))) => {
                if refused.token() {
                    return stop(links, mark, at, refused.code);
                }
                links.refused(refused.wait, at);
            }
            Some(Word::Said(id, ws::Event::Close)) => links.closed(id, at),
            Some(Word::Said(id, ws::Event::Message(text))) => {
                let said = crate::shared::formats::js_json::parse(&text).flatten();
                let said = said.unwrap_or_default();
                let link = links.held.iter_mut().find(|l| l.id == id);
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
                            (link.up, links.misses, was_up) = (true, 0, true);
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
        let slept = at - turn > WOKE_MS;
        if slept {
            say("woke from sleep");
            links.woke(at);
        }
        links.sweep(at);
        if was_up && !links.held.iter().any(|l| l.up) {
            was_up = false;
            // After a sleep the gap began at the last turn before it.
            mark.lost(if slept { turn } else { at });
            say("connection lost");
        }
        turn = at;
        if !mark.mine() {
            links.close(|_| true);
            return End::LetGo;
        }
        if crate::shared::interrupt::pressed() {
            links.close(|_| true);
            mark.let_go(at);
            return End::Interrupted;
        }
        mark.beat(at);
        links.ask(at);
    }
}

fn stop(mut links: Links, mark: &mut Mark, at: i64, reason: String) -> End {
    links.close(|_| true);
    mark.lost(at);
    mark.stopped(at, &reason);
    say(&format!("stopped: {reason}"));
    End::Stopped(reason)
}
