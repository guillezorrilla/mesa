//! `mesa serve` (commands/serve.ts over serve.ts `serveCommands`): the Command server the app
//! starts (ADR-0030). Each stdin line `{"id","args","stdin"}` runs as one call in a process of
//! its own (serve/call.rs), and its reply `{"id","code","stdout","stderr"}` is one stdout line when
//! it ends, in any order. A call handed back is the caller's to run in its own process
//! (`{"here":true}`). While it serves, it answers `mesa` starts on the profile's Command socket too
//! (serve/socket.rs, ADR-0032). For a caller on a machine it does more: serve/open.rs and
//! serve/changes.rs (ADR-0048).

use std::io::{BufRead, BufReader, Read, Write};
use std::process::ExitCode;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::serve::call::{Asked, Input, Outcome};
use crate::serve::changes::watch;
use crate::serve::open::Open;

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
    let mut calls = Vec::new();
    let open = Open::default();
    let (give, given) = channel();
    let heard = Arc::new(Mutex::new(Instant::now()));
    let hears = heard.clone();
    std::thread::spawn(move || {
        let mut lines = Lines::new(Heard {
            input: std::io::stdin().lock(),
            last: hears,
        });
        while let Some(line) = lines.next_line() {
            if give.send(line).is_err() {
                return;
            }
        }
    });
    let mut quiet: Option<Duration> = None;
    let mut silent = false;
    loop {
        let line = match quiet {
            None => given.recv().ok(),
            Some(limit) => {
                let quiet_for = || heard.lock().map_or(Duration::ZERO, |last| last.elapsed());
                let wait = limit.saturating_sub(quiet_for()).max(LOOK);
                match given.recv_timeout(wait) {
                    Err(RecvTimeoutError::Timeout) => {
                        // A large line may still arrive over a slow network, and calls still run.
                        let runs = calls
                            .iter()
                            .any(|call: &JoinHandle<()>| !call.is_finished());
                        silent = quiet_for() >= if runs { limit + LAST } else { limit };
                        if !silent {
                            continue;
                        }
                        None
                    }
                    line => line.ok(),
                }
            }
        };
        let Some(line) = line else { break };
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
            quiet: limit,
        } = request;
        quiet = limit.or(quiet);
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
            continue;
        }
        let input = if wants == Wants::Ask {
            let (given, server, id) = (open.stdin(&id), server.clone(), id.clone());
            Input::Ask(Box::new(move || {
                server.write(&json!({"id": id, "stdin": true}).to_string());
                given.recv().map_or(Asked::Missing, Asked::Text)
            }))
        } else {
            Input::Given(stdin)
        };
        calls.push(std::thread::spawn(move || {
            let outcome = crate::serve::call::run(&args, None, input, |_| {});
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
        .filter(|call| !silent || call.is_finished())
    {
        let _ = call.join();
    }
    if let Some(listening) = listening {
        listening.close();
    }
    Some(ExitCode::SUCCESS)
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

struct Request {
    id: Value,
    args: Option<Vec<String>>,
    stdin: String,
    wants: Wants,
    /// How long without a line means that the caller is gone (serve/changes.rs).
    quiet: Option<Duration>,
}

/// What a caller with this stream alone asks for (serve/open.rs).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wants {
    Answer,
    Ask,
    Follow,
    Events,
}

/// serve.ts `parseRequest`: `args` is missing when the line is no request, `id` null when it has
/// none (a number, as JSON.stringify writes it back). `None` when JSON.parse could read it apart.
fn parse_request(line: &str) -> Option<Request> {
    let none = |id: Value| Request {
        id,
        args: None,
        stdin: String::new(),
        wants: Wants::Answer,
        quiet: None,
    };
    let Some(value) = crate::shared::formats::js_json::parse(line)? else {
        return Some(none(Value::Null));
    };
    let Value::Object(map) = value else {
        return Some(none(Value::Null));
    };
    let id = match map.get("id") {
        Some(id @ Value::Number(_)) => crate::shared::formats::js_json::number(
            crate::shared::formats::js_json::number_value(id),
        ),
        _ => return Some(none(Value::Null)),
    };
    let args = match map.get("args") {
        Some(Value::Array(items)) => items
            .iter()
            .map(|a| a.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>(),
        _ => None,
    };
    let stdin = match map.get("stdin") {
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    };
    let is = |key: &str| map.get(key) == Some(&Value::Bool(true));
    let wants = match () {
        () if is("events") => Wants::Events,
        () if is("follow") => Wants::Follow,
        () if is("ask") => Wants::Ask,
        () => Wants::Answer,
    };
    let quiet = map.get("quiet").and_then(Value::as_u64);
    let quiet = quiet.map(Duration::from_secs);
    if wants == Wants::Events {
        return Some(Request {
            wants,
            quiet,
            ..none(id)
        });
    }
    Some(match (args, stdin) {
        (Some(args), Some(stdin)) => Request {
            id,
            args: Some(args),
            stdin,
            wants,
            quiet,
        },
        _ => none(id),
    })
}

/// serve.ts `refused`: a usage failure as the envelope a `--json` call prints.
pub fn refused(message: &str) -> (u8, String) {
    let failed = json!({"ok": false, "error": {"code": "usage", "message": message}});
    (
        2,
        format!("{}\n", crate::shared::formats::js_json::compact(&failed)),
    )
}

/// Notes when `input` last gave something.
struct Heard<R> {
    input: R,
    last: Arc<Mutex<Instant>>,
}

impl<R: Read> Read for Heard<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.input.read(buf)?;
        if let Ok(mut last) = self.last.lock() {
            *last = Instant::now();
        }
        Ok(read)
    }
}

/// Lines as node's readline gives them (`crlfDelay: Infinity`): ended by `\n`, `\r\n` or a
/// lone `\r`, the last one without an end too, each decoded as UTF-8 with replacements.
pub struct Lines<R: Read> {
    input: BufReader<R>,
    /// Whether the last line ended in `\r`, so a `\n` next ends nothing.
    after_cr: bool,
    /// The bytes read so far.
    pub read: usize,
}

impl<R: Read> Lines<R> {
    pub fn new(input: R) -> Self {
        Lines {
            input: BufReader::new(input),
            after_cr: false,
            read: 0,
        }
    }

    pub fn next_line(&mut self) -> Option<String> {
        let mut line = Vec::new();
        loop {
            let buf = match self.input.fill_buf() {
                Ok(buf) => buf,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => &[],
            };
            if buf.is_empty() {
                return (!line.is_empty()).then(|| String::from_utf8_lossy(&line).into_owned());
            }
            let mut used = 0;
            let mut ended = false;
            for &b in buf {
                used += 1;
                if std::mem::take(&mut self.after_cr) && b == b'\n' {
                    continue;
                }
                match b {
                    b'\n' => {
                        ended = true;
                        break;
                    }
                    b'\r' => {
                        self.after_cr = true;
                        ended = true;
                        break;
                    }
                    b => line.push(b),
                }
            }
            self.input.consume(used);
            self.read += used;
            if ended {
                return Some(String::from_utf8_lossy(&line).into_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_end_as_readline_ends_them() {
        let mut lines = Lines::new(&b"a\r\nb\rc\n\nd\r\re"[..]);
        let all: Vec<String> = std::iter::from_fn(|| lines.next_line()).collect();
        assert_eq!(all, ["a", "b", "c", "", "d", "", "e"]);
    }

    #[test]
    fn requests_parse_as_serve_ts_reads_them() {
        let r = parse_request(r#"{"id":1.0,"args":["x"],"stdin":null}"#).unwrap();
        assert_eq!(crate::shared::formats::js_json::compact(&r.id), "1");
        assert_eq!(
            (r.args, r.stdin),
            (Some(vec!["x".to_owned()]), String::new())
        );
        let r = parse_request(r#"{"id":2,"args":[1]}"#).unwrap();
        assert_eq!((r.id, r.args), (json!(2), None));
        assert!(parse_request("[1]").unwrap().id.is_null());
        assert!(
            parse_request(r#"{"id":"1","args":[]}"#)
                .unwrap()
                .args
                .is_none()
        );
        let lone = ["{\"id\":1,\"args\":[\"\\", "ud800\"]}"].concat();
        assert!(parse_request(&lone).is_none());
    }
}
