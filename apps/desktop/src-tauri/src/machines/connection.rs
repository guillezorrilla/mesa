//! The connection to one machine (ADR-0048): a single `mesa serve` there, over the SSH core starts
//! (`mesa --machine <name> serve`), kept while the window shows the machine. Every call, the
//! chats' follows and the news of its sessions go over it. A call is sent there or fails with a
//! code: nothing here can run it on the Mac.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use super::network;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The first try since it was opened: calls wait for its end.
    Connecting,
    Connected,
    /// A later try. Calls fail at once, here and while away.
    Reconnecting,
    /// Waiting for the next try.
    Away,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    pub state: Phase,
    /// The Mesa there, once it has answered.
    pub version: Option<String>,
}

/// What the owner of a connection is told.
pub enum Told {
    Status(Status),
    /// A session there changed.
    Sessions,
    /// Its vault did.
    Vault,
}

/// How long each wait is; tests make them short.
#[derive(Clone, Copy)]
pub struct Timing {
    /// Before the next try, the last one again and again.
    pub retries: [Duration; 4],
    /// How often the clock and the network are looked at.
    pub look: Duration,
    /// How often a line is written, so that Mesa there knows the Mac is still here.
    pub beat: Duration,
    /// For an answer after a wake or on another network.
    pub ping: Duration,
    /// For the whole of one try: SSH gives up on the network after 20 s.
    pub try_for: Duration,
    /// For the new connection a call handed back is sent on.
    pub resend: Duration,
}

pub const TIMING: Timing = Timing {
    retries: [
        Duration::from_secs(1),
        Duration::from_secs(2),
        Duration::from_secs(5),
        Duration::from_secs(15),
    ],
    look: Duration::from_secs(2),
    beat: Duration::from_secs(15),
    ping: Duration::from_secs(3),
    try_for: Duration::from_secs(60),
    resend: Duration::from_secs(15),
};

/// Mesa there ends after this many seconds without a byte (rust/mesa-core/src/serve/changes.rs). Far more
/// than a beat: macOS can hold a hidden app's threads back, and a Mac may sleep for a while.
const QUIET: u64 = 30 * 60;

/// What comes back for a request; the channel closed without an answer is a request that was sent
/// and lost.
pub enum Answer {
    Reply(Value),
    Line(String),
    /// Never run there: handed back, or never written.
    Unrun,
}

struct Wait {
    answers: Sender<Answer>,
    written: bool,
}

/// The running `ssh`.
struct Link {
    pid: u32,
    since: Instant,
    /// To its stdin, by a thread of its own: a stuck network never holds a caller. None once Mesa
    /// there was replaced, which ends it after the calls it still runs.
    lines: Option<Sender<(u64, String)>>,
    waiting: HashMap<u64, Wait>,
}

struct State {
    status: Status,
    link: Option<Link>,
    /// Try now rather than after the wait.
    now: bool,
    closed: bool,
}

type Start = Box<dyn Fn() -> Result<Command, String> + Send + Sync>;
type Tell = Box<dyn Fn(Told) + Send + Sync>;

pub struct Connection {
    start: Start,
    tell: Tell,
    timing: Timing,
    next_id: AtomicU64,
    state: Mutex<State>,
    turned: Condvar,
}

impl Connection {
    /// Connects, and stays connected until `close`.
    pub fn open(start: Start, tell: Tell, timing: Timing) -> Arc<Connection> {
        let connection = Arc::new(Connection {
            start,
            tell,
            timing,
            next_id: AtomicU64::new(1),
            state: Mutex::new(State {
                status: Status {
                    state: Phase::Connecting,
                    version: None,
                },
                link: None,
                now: false,
                closed: false,
            }),
            turned: Condvar::new(),
        });
        let (kept, watched) = (connection.clone(), connection.clone());
        std::thread::spawn(move || kept.keep());
        std::thread::spawn(move || watched.watch());
        connection
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> Status {
        self.state().status.clone()
    }

    pub fn close(&self) {
        let mut state = self.state();
        state.closed = true;
        end(&mut state);
        self.turned.notify_all();
    }

    pub fn closed(&self) -> bool {
        self.state().closed
    }

    /// The person asks: the next try starts now.
    pub fn connect(&self) {
        let mut state = self.state();
        state.now = state.status.state == Phase::Away;
        self.turned.notify_all();
    }

    /// One call: its reply as a spawn of the CLI gives it, or an envelope that says it did not run
    /// (`machine_away`) or may have (`machine_lost`).
    pub fn call(
        &self,
        args: &[String],
        stdin: Option<&str>,
        limit_ms: Option<u64>,
    ) -> Result<Value, String> {
        let mut request = json!({"args": args, "stdin": stdin, "limitMs": limit_ms});
        for sent_before in [false, true] {
            let Some((id, answers)) = self.send(&mut request, sent_before) else {
                break;
            };
            match answers.recv() {
                Ok(Answer::Reply(reply)) => {
                    let text = |key: &str| reply[key].as_str().unwrap_or_default().to_owned();
                    return crate::bridge::interpret(
                        reply["code"].as_i64().map(|code| code as i32),
                        text("stdout").as_bytes(),
                        text("stderr").as_bytes(),
                    );
                }
                Ok(Answer::Unrun) => continue,
                // No call is followed by lines.
                Ok(Answer::Line(_)) => self.forget(id),
                Err(_) => {}
            }
            return Ok(failure(
                "machine_lost",
                "The connection ended before the machine answered, so this may have been done there. Look before you try again.",
            ));
        }
        Ok(away())
    }

    /// Runs `args` there for as long as it goes, once connected; its id and what it prints. None
    /// while there is no connection.
    pub fn follow(&self, args: &[String]) -> Option<(u64, Receiver<Answer>)> {
        self.send(&mut json!({"args": args, "follow": true}), false)
    }

    /// Writes a line to what is followed.
    pub fn input(&self, id: u64, line: &str) -> Result<(), String> {
        let state = self.state();
        let link = state.link.as_ref().filter(|l| l.waiting.contains_key(&id));
        let lines = link.and_then(|l| l.lines.as_ref());
        lines
            .ok_or("the chat's follow is not running")?
            .send((id, json!({"id": id, "input": line}).to_string()))
            .map_err(|e| e.to_string())
    }

    /// Ends what is followed.
    pub fn forget(&self, id: u64) {
        if let Some(link) = self.state().link.as_mut() {
            link.waiting.remove(&id);
            if let Some(lines) = &link.lines {
                let _ = lines.send((id, json!({"id": id, "end": true}).to_string()));
            }
        }
    }

    /// Waits until there is a connection, for at most `limit`.
    pub fn wait(&self, limit: Duration) -> bool {
        let state = self.state();
        let waits = |s: &mut State| !s.closed && s.status.state != Phase::Connected;
        let waited = self.turned.wait_timeout_while(state, limit, waits);
        let (state, _) = waited.unwrap_or_else(|e| e.into_inner());
        !state.closed && state.status.state == Phase::Connected
    }

    /// Queues `request` under a new id. None when there is no connection to send it on.
    fn send(&self, request: &mut Value, again: bool) -> Option<(u64, Receiver<Answer>)> {
        let mut state = if again {
            self.wait(self.timing.resend);
            self.state()
        } else {
            let first = |s: &mut State| !s.closed && s.status.state == Phase::Connecting;
            let waited = self.turned.wait_while(self.state(), first);
            waited.unwrap_or_else(|e| e.into_inner())
        };
        if state.closed || state.status.state != Phase::Connected {
            return None;
        }
        self.queue(&mut state, request)
    }

    fn queue(&self, state: &mut State, request: &mut Value) -> Option<(u64, Receiver<Answer>)> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        request["id"] = json!(id);
        let link = state.link.as_mut()?;
        let (answers, answer) = channel();
        let wait = Wait {
            answers,
            written: false,
        };
        link.waiting.insert(id, wait);
        // Its thread is gone when the connection is: what waits is then handed back.
        let _ = link.lines.as_ref()?.send((id, request.to_string()));
        Some((id, answer))
    }

    /// One `ssh` after another, with a wait between them.
    fn keep(self: Arc<Self>) {
        let mut tries = 0;
        loop {
            let held = self.hold();
            if held {
                tries = 0;
            }
            let wait = self.timing.retries[tries.min(3)];
            tries += 1;
            self.turn(|s| s.status.state = Phase::Away);
            let waits = |s: &mut State| !s.closed && !s.now;
            let waited = self.turned.wait_timeout_while(self.state(), wait, waits);
            let (mut state, _) = waited.unwrap_or_else(|e| e.into_inner());
            if state.closed {
                return;
            }
            state.now = false;
            drop(state);
            self.turn(|s| s.status.state = Phase::Reconnecting);
        }
    }

    /// Changes the state and tells it.
    fn turn(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.state();
        change(&mut state);
        let (status, closed) = (state.status.clone(), state.closed);
        self.turned.notify_all();
        drop(state);
        if !closed {
            (self.tell)(Told::Status(status));
        }
    }

    /// One `ssh` from its start to its end; whether Mesa there answered.
    fn hold(self: &Arc<Self>) -> bool {
        let Ok(mut command) = (self.start)() else {
            return false;
        };
        // A group of its own, so its end takes a gateway's helper with it.
        let spawned = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn();
        let Ok(mut child) = spawned else { return false };
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return false;
        };
        let (lines, queued) = channel::<(u64, String)>();
        let writer = self.clone();
        std::thread::spawn(move || {
            for (id, line) in queued {
                writer.written(id, true);
                // One write, so what is cut is cut inside the JSON, and nothing ran.
                if stdin.write_all(format!("{line}\n").as_bytes()).is_err() {
                    writer.written(id, false);
                }
            }
        });
        let hello = {
            let mut state = self.state();
            state.link = Some(Link {
                pid: child.id(),
                since: Instant::now(),
                lines: Some(lines),
                waiting: HashMap::new(),
            });
            if state.closed {
                end(&mut state);
            }
            self.queue(&mut state, &mut json!({"args": ["--json", "--version"]}))
        };
        let mut answered = false;
        // Bytes, not lines of text: one line that is not UTF-8 is skipped, not the end.
        for line in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
            let Ok(said) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            if said["event"] == "vault" {
                (self.tell)(Told::Vault);
                continue;
            }
            if said["event"] == "sessions" {
                (self.tell)(Told::Sessions);
                continue;
            }
            let Some(id) = said["id"].as_u64() else {
                continue;
            };
            if !answered && hello.as_ref().is_some_and(|(hello, _)| *hello == id) {
                let Some(version) = version(&said) else { break };
                answered = true;
                self.turn(|s| {
                    s.status = Status {
                        state: Phase::Connected,
                        version: Some(version),
                    };
                    self.queue(s, &mut json!({"events": true, "quiet": QUIET}));
                });
            }
            self.answer(id, said);
        }
        // Forgotten before it is reaped, so its pid is never another program's.
        let link = {
            let mut state = self.state();
            end(&mut state);
            if state.status.state == Phase::Connected {
                state.status.state = Phase::Away;
            }
            state.link.take()
        };
        for wait in link.into_iter().flat_map(|l| l.waiting.into_values()) {
            if !wait.written {
                let _ = wait.answers.send(Answer::Unrun);
            }
        }
        let _ = child.wait();
        answered
    }

    fn answer(&self, id: u64, said: Value) {
        let mut state = self.state();
        let Some(link) = state.link.as_mut() else {
            return;
        };
        if let Some(line) = said["line"].as_str() {
            if let Some(wait) = link.waiting.get(&id) {
                let _ = wait.answers.send(Answer::Line(line.to_owned()));
            }
            return;
        }
        let here = said["here"] == true;
        let first = here && link.lines.is_some();
        if let Some(wait) = link.waiting.remove(&id) {
            let _ = wait.answers.send(match here {
                true => Answer::Unrun,
                false => Answer::Reply(said),
            });
        }
        if here {
            // Mesa there was replaced: this server ends once what it still runs has answered, which
            // it has `try_for` for.
            link.lines = None;
        }
        if first {
            link.since = Instant::now();
            drop(state);
            self.turn(|s| s.status.state = Phase::Reconnecting);
        }
    }

    fn written(&self, id: u64, written: bool) {
        let mut state = self.state();
        let waiting = state.link.as_mut().map(|l| &mut l.waiting);
        if let Some(wait) = waiting.and_then(|w| w.get_mut(&id)) {
            wait.written = written;
        }
    }

    /// Looks at the clock and the network: after a wake, or on another network, what was connected
    /// may be dead for a while without a sign, and what waits need not wait on.
    fn watch(&self) {
        let mut seen = network::Seen::now();
        let mut beat = Instant::now();
        loop {
            std::thread::sleep(self.timing.look);
            {
                let mut state = self.state();
                if state.closed {
                    return;
                }
                let connected = state.status.state == Phase::Connected;
                let since = state.link.as_ref().map(|l| l.since.elapsed());
                if !connected && since.is_some_and(|since| since > self.timing.try_for) {
                    end(&mut state);
                }
                if connected && beat.elapsed() >= self.timing.beat {
                    beat = Instant::now();
                    if let Some(lines) = state.link.as_ref().and_then(|l| l.lines.as_ref()) {
                        let _ = lines.send((0, String::new()));
                    }
                }
            }
            if seen.changed() {
                self.look();
            }
        }
    }

    /// Asks a connection for an answer and ends it without one; with none, tries now.
    fn look(&self) {
        let asked = {
            let mut state = self.state();
            match state.status.state {
                Phase::Connected => {
                    self.queue(&mut state, &mut json!({"args": ["--json", "--version"]}))
                }
                _ => None,
            }
        };
        if asked.is_some_and(|(_, answer)| answer.recv_timeout(self.timing.ping).is_ok()) {
            return;
        }
        let mut state = self.state();
        state.now = true;
        end(&mut state);
        self.turned.notify_all();
    }
}

/// Ends the running `ssh`, whose reader then sees its end.
fn end(state: &mut State) {
    if let Some(link) = &state.link {
        crate::follow::kill_group(link.pid);
    }
}

fn version(said: &Value) -> Option<String> {
    let envelope: Value = serde_json::from_str(said["stdout"].as_str()?).ok()?;
    envelope["data"].as_str().map(str::to_owned)
}

pub fn failure(code: &str, message: &str) -> Value {
    json!({"ok": false, "error": {"code": code, "message": message}})
}

/// A call that was not sent.
pub fn away() -> Value {
    failure(
        "machine_away",
        "The machine is not connected, so nothing was done.",
    )
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;
