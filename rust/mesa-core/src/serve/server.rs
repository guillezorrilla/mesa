//! `mesa serve` (commands/serve.ts over serve.ts `serveCommands`): the Command server the app
//! starts (ADR-0030). Each stdin line `{"id","args","stdin"}` runs as one call in a process of
//! its own (serve/call.rs), stopped when it still runs after the line's `limitMs`, and its reply `{"id","code","stdout","stderr"}` is one stdout line when
//! it ends, in any order. A call handed back is the caller's to run in its own process
//! (`{"here":true}`). While it serves, it answers `mesa` starts on the profile's Command socket too
//! (serve/socket.rs, ADR-0032). For a caller on a machine it does more: serve/open.rs and
//! serve/changes.rs (ADR-0048).

use std::io::Write;
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::serve::call::{Asked, Input, Outcome};
use crate::serve::changes::watch;
use crate::serve::lines::{Heard, Lines};
use crate::serve::open::Open;
use crate::serve::request::{Request, Wants, parse_request, refused};

/// How long the calls of a caller that fell silent get to end.
const LAST: Duration = Duration::from_secs(10 * 60);
/// How often it is looked at whether they did.
const LOOK: Duration = Duration::from_millis(100);

pub fn answer(call: &Call) -> Option<ExitCode> {
    let socket = crate::profile::context::path(call, "commandSocket")?;
    // No Node `mesa` start forwards here: its build is never empty, as this one is.
    let identity = (crate::cli::table::table().version.clone(), String::new());
    let loaded = binary();
    let stale = move || binary() != loaded;
    let server = Arc::new(Server {
        out: Mutex::new(()),
    });
    let listening = match crate::serve::socket::listen(&socket, identity) {
        Ok(listening) => Some(listening),
        Err(message) => {
            // Calls still come on stdio; a `mesa` start then runs in its own process.
            eprintln!("mesa serve: no Command socket: {message}");
            None
        }
    };
    crate::serve::upkeep::start(call);
    if crate::shared::system::linux() {
        // What an earlier Mesa set for the machine's code hosts gets what this one adds.
        std::thread::spawn(crate::code::settings::renew);
    }
    let mut calls: Vec<JoinHandle<()>> = Vec::new();
    let open = Open::default();
    let mut caller = Caller::listen();
    while let Some(line) = caller.next(|| calls.iter().any(|call| !call.is_finished())) {
        if crate::shared::formats::schema::js_trim(&line).is_empty() {
            continue;
        }
        if open.take(&line) {
            continue;
        }
        let Some(request) = parse_request(&line) else {
            // A line JSON.parse could read apart from serde_json (a lone surrogate).
            let (code, stdout) = refused("mesa serve: not a request line");
            server.reply(&Value::Null, code, &stdout, "");
            continue;
        };
        let Request {
            id,
            args,
            stdin,
            wants,
            quiet: silence,
            limit,
        } = request;
        caller.quiet = silence.or(caller.quiet);
        if wants == Wants::Events {
            let sessions = crate::profile::context::path_of(call, "sessions");
            let events = server.clone();
            watch(sessions.into(), move || {
                events.write(r#"{"event":"sessions"}"#)
            });
            let events = server.clone();
            crate::vault::history::watch(call, move || events.write(r#"{"event":"vault"}"#));
            server.reply(&id, 0, "", "");
            continue;
        }
        let Some(args) = args else {
            let (code, stdout) = refused("mesa serve: not a request line");
            server.reply(&id, code, &stdout, "");
            continue;
        };
        if stale() {
            server.here(&id);
            continue;
        }
        let (server, open) = (server.clone(), open.clone());
        if wants == Wants::Follow {
            follow(server, open, id, args);
            continue;
        }
        let peer = (wants == Wants::Ask { person: false }).then_some(0);
        let input = if matches!(wants, Wants::Ask { .. }) {
            let (given, server, id) = (open.stdin(&id), server.clone(), id.clone());
            Input::Ask(Box::new(move || {
                server.write(&json!({"id": id, "stdin": true}).to_string());
                given.recv().map_or(Asked::Missing, Asked::Text)
            }))
        } else {
            Input::Given(stdin)
        };
        // One that ended keeps its stack until its handle goes.
        calls.retain(|call| !call.is_finished());
        calls.push(std::thread::spawn(move || {
            let outcome = crate::serve::call::run(&args, None, peer, input, limit, |_| {});
            open.done(&id);
            match outcome {
                Some(Outcome::Reply {
                    code,
                    stdout,
                    stderr,
                    ..
                }) => server.reply(&id, code, &stdout, &stderr),
                Some(Outcome::Here) => server.here(&id),
                None => server.reply(&id, 1, "", "mesa serve: cannot run the call\n"),
            }
        }));
    }
    open.close();
    // What a silent caller does not read may hold a call's reply for good.
    for call in calls
        .into_iter()
        .filter(|call| !caller.silent || call.is_finished())
    {
        let _ = call.join();
    }
    if let Some(listening) = listening {
        listening.close();
    }
    Some(ExitCode::SUCCESS)
}

/// The caller on stdin: its lines, and whether it fell silent.
struct Caller {
    given: Receiver<String>,
    heard: Arc<Mutex<Instant>>,
    /// How long without a line means that it is gone.
    quiet: Option<Duration>,
    silent: bool,
}

impl Caller {
    fn listen() -> Caller {
        let (give, given) = channel();
        let heard = Arc::new(Mutex::new(Instant::now()));
        let last = heard.clone();
        std::thread::spawn(move || {
            let input = std::io::stdin().lock();
            let mut lines = Lines::new(Heard { input, last });
            while let Some(line) = lines.next_line() {
                if give.send(line).is_err() {
                    return;
                }
            }
        });
        Caller {
            given,
            heard,
            quiet: None,
            silent: false,
        }
    }

    /// Its next line; none once it is gone. `runs` says whether calls of it still run.
    fn next(&mut self, runs: impl Fn() -> bool) -> Option<String> {
        let Some(limit) = self.quiet else {
            return self.given.recv().ok();
        };
        let quiet_for = || {
            self.heard
                .lock()
                .map_or(Duration::ZERO, |last| last.elapsed())
        };
        loop {
            let wait = limit.saturating_sub(quiet_for()).max(LOOK);
            match self.given.recv_timeout(wait) {
                Err(RecvTimeoutError::Timeout) => {
                    // A large line may still arrive over a slow network, and calls still run.
                    let limit = if runs() { limit + LAST } else { limit };
                    self.silent = quiet_for() >= limit;
                    if self.silent {
                        return None;
                    }
                }
                line => return line.ok(),
            }
        }
    }
}

/// Runs `args` in a thread of its own, each line it prints a line to the caller.
fn follow(server: Arc<Server>, open: Open, id: Value, args: Vec<String>) {
    open.starting(&id);
    std::thread::spawn(move || {
        let line = |text: &str| {
            server.write(&json!({"id": id, "line": text}).to_string());
        };
        let ended = open.follow(&id, &args, line);
        open.done(&id);
        match ended {
            Ok(code) => server.reply(&id, code, "", ""),
            Err(why) => server.reply(&id, 2, "", &format!("mesa serve: {why}\n")),
        }
    });
}

/// This binary as it is on disk: a rebuild hands calls back (`{"here":true}`), so the app starts
/// a server of the new code, as the original's does when tsc rewrites it.
fn binary() -> Option<(u64, i64, i64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(crate::shared::self_path::exe()?).ok()?;
    Some((meta.ino(), meta.mtime(), meta.mtime_nsec()))
}

struct Server {
    /// One reply line at a time on stdout.
    out: Mutex<()>,
}

impl Server {
    /// Whether the caller still reads.
    fn write(&self, line: &str) -> bool {
        let _guard = self.out.lock();
        let mut out = std::io::stdout().lock();
        out.write_all(format!("{line}\n").as_bytes())
            .and_then(|()| out.flush())
            .is_ok()
    }

    fn reply(&self, id: &Value, code: u8, stdout: &str, stderr: &str) {
        let reply = json!({"id": id, "code": code, "stdout": stdout, "stderr": stderr});
        self.write(&crate::shared::formats::js_json::compact(&reply));
    }

    /// The call handed back: its caller runs it in its own process.
    fn here(&self, id: &Value) {
        let here = json!({"id": id, "here": true, "code": 0, "stdout": "", "stderr": ""});
        self.write(&crate::shared::formats::js_json::compact(&here));
    }
}
