//! `mesa serve` (commands/serve.ts over serve.ts `serveCommands`): the Command server the app
//! starts (ADR-0030). Each stdin line `{"id","args","stdin"}` runs as one call in a process of
//! its own (serve_call.rs), and its reply `{"id","code","stdout","stderr"}` is one stdout line when
//! it ends, in any order. A call this port leaves to the original goes, as its own line, to one
//! original `mesa serve` started when the first such call comes, whose reply line is passed on.
//! While it serves, it answers `mesa` starts on the profile's Command socket too
//! (command_socket.rs, ADR-0032).

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ExitCode, Stdio};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::serve_call::{Input, Outcome};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let socket = crate::profile::path(call, "commandSocket")?;
    let own_args = crate::dispatch::argv()?;
    let identity = crate::original::identity();
    let loaded = (binary(), identity.clone());
    let stale = move || binary() != loaded.0 || crate::original::identity() != loaded.1;
    let server = Arc::new(Server {
        out: Mutex::new(()),
        original: Mutex::new(None),
        args: own_args,
    });
    let listening = match crate::command_socket::listen(&socket, identity) {
        Ok(listening) => Some(listening),
        Err(message) => {
            // Calls still come on stdio; a `mesa` start then runs in its own process.
            eprintln!("mesa serve: no Command socket: {message}");
            None
        }
    };
    let mut calls = Vec::new();
    let mut lines = Lines::new(std::io::stdin().lock());
    while let Some(line) = lines.next_line() {
        if crate::schema::js_trim(&line).is_empty() {
            continue;
        }
        let Some(request) = parse_request(&line) else {
            // A line JSON.parse could read apart from serde_json: the original's to answer.
            server.to_original(&line, Value::Null);
            continue;
        };
        let Request { id, args, stdin } = request;
        let Some(args) = args else {
            let (code, stdout) = refused("mesa serve: not a request line");
            server.reply(&id, code, &stdout, "");
            continue;
        };
        if stale() {
            let here = json!({"id": id, "here": true, "code": 0, "stdout": "", "stderr": ""});
            server.write(&crate::js_json::compact(&here));
            continue;
        }
        let server = server.clone();
        calls.push(std::thread::spawn(move || {
            match crate::serve_call::run(&args, None, Input::Given(stdin), |_| {}) {
                Some(Outcome::Reply {
                    code,
                    stdout,
                    stderr,
                    ..
                }) => server.reply(&id, code, &stdout, &stderr),
                // Handed back, or no process to run it in: the original's.
                Some(Outcome::Here) | None => server.to_original(&line, id),
            }
        }));
    }
    for call in calls {
        let _ = call.join();
    }
    server.finish();
    if let Some(listening) = listening {
        listening.close();
    }
    Some(ExitCode::SUCCESS)
}

/// This binary as it is on disk: a rebuild hands calls back (`{"here":true}`), so the app starts
/// a server of the new code, as the original's does when tsc rewrites it.
fn binary() -> Option<(u64, i64, i64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(std::env::current_exe().ok()?).ok()?;
    Some((meta.ino(), meta.mtime(), meta.mtime_nsec()))
}

struct Server {
    /// One reply line at a time on stdout.
    out: Mutex<()>,
    original: Mutex<Option<Original>>,
    args: Vec<String>,
}

/// The original `mesa serve`, for the calls this port leaves to it.
struct Original {
    stdin: ChildStdin,
    child: Child,
    relay: std::thread::JoinHandle<()>,
}

impl Server {
    fn write(&self, line: &str) {
        let _guard = self.out.lock();
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(format!("{line}\n").as_bytes());
        let _ = out.flush();
    }

    fn reply(&self, id: &Value, code: u8, stdout: &str, stderr: &str) {
        let reply = json!({"id": id, "code": code, "stdout": stdout, "stderr": stderr});
        self.write(&crate::js_json::compact(&reply));
    }

    /// `line` sent to the original server, which answers it under its own id; one that cannot
    /// start fails the call as the front door fails a fallback.
    fn to_original(self: &Arc<Self>, line: &str, id: Value) {
        let Ok(mut original) = self.original.lock() else {
            return;
        };
        if original.is_none() {
            match self.start_original() {
                Ok(started) => *original = Some(started),
                Err(e) => {
                    drop(original);
                    let message = format!(
                        "front door: cannot run the original `node packages/cli/dist/mesa.js`: {e}\n"
                    );
                    return self.reply(&id, 127, "", &message);
                }
            }
        }
        if let Some(o) = original.as_mut() {
            let _ = o.stdin.write_all(format!("{line}\n").as_bytes());
            let _ = o.stdin.flush();
        }
    }

    fn start_original(self: &Arc<Self>) -> std::io::Result<Original> {
        let mut command = crate::original::command(&self.args)
            .ok_or_else(|| std::io::Error::other("no original"))?;
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let missing = || std::io::Error::other("no pipe");
        let stdin = child.stdin.take().ok_or_else(missing)?;
        let stdout = child.stdout.take().ok_or_else(missing)?;
        let stderr = child.stderr.take().ok_or_else(missing)?;
        // Its own socket is this server's: it says so once, which is no news here.
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
                let line = String::from_utf8_lossy(&line);
                if !line.starts_with("mesa serve: no Command socket: ") {
                    eprintln!("{line}");
                }
            }
        });
        let server = self.clone();
        let relay = std::thread::spawn(move || {
            for line in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
                server.write(&String::from_utf8_lossy(&line));
            }
        });
        Ok(Original {
            stdin,
            child,
            relay,
        })
    }

    /// Every call the original took answered: its stdin ends, so it ends once they are.
    fn finish(&self) {
        let original = self.original.lock().ok().and_then(|mut o| o.take());
        if let Some(Original {
            stdin,
            mut child,
            relay,
        }) = original
        {
            drop(stdin);
            let _ = relay.join();
            let _ = child.wait();
        }
    }
}

struct Request {
    id: Value,
    args: Option<Vec<String>>,
    stdin: String,
}

/// serve.ts `parseRequest`: `args` is missing when the line is no request, `id` null when it has
/// none (a number, as JSON.stringify writes it back). `None` when JSON.parse could read it apart.
fn parse_request(line: &str) -> Option<Request> {
    let none = |id: Value| Request {
        id,
        args: None,
        stdin: String::new(),
    };
    let Some(value) = crate::js_json::parse(line)? else {
        return Some(none(Value::Null));
    };
    let Value::Object(map) = value else {
        return Some(none(Value::Null));
    };
    let id = match map.get("id") {
        Some(id @ Value::Number(_)) => crate::js_json::number(crate::js_json::number_value(id)),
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
    Some(match (args, stdin) {
        (Some(args), Some(stdin)) => Request {
            id,
            args: Some(args),
            stdin,
        },
        _ => none(id),
    })
}

/// serve.ts `refused`: a usage failure as the envelope a `--json` call prints.
pub fn refused(message: &str) -> (u8, String) {
    let failed = json!({"ok": false, "error": {"code": "usage", "message": message}});
    (2, format!("{}\n", crate::js_json::compact(&failed)))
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
        assert_eq!(crate::js_json::compact(&r.id), "1");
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
