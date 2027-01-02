//! The Command socket (command-socket.ts `listenCommands`, ADR-0032): while `mesa serve` serves,
//! it answers `mesa` starts on the profile's `run/serve.sock`, in a folder only its owner can
//! enter. One call a connection, one JSON line each way:
//!   client: {"version","build","argv","cwd","env","startedAt"}
//!   server: {"ready":true}, or {"here":true}: the client runs it itself
//!   client: {"go":true}, only while it still waits
//!   server: {"stdin":true} when the command reads it; client: {"stdin":"..."} or {"tooLarge":true}
//!   server: {"code","stdout","stderr","exec"?}, or {"here":true}, then it ends the connection.
//! Each call runs in its caller's environment and folder (serve/call.rs); one this port leaves to
//! the original goes back to its caller, which is the original.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use crate::serve::call::{Asked, Caller, Input, Outcome};
use crate::serve::lines::Lines;

/// `MAX_MESSAGE_BYTES`: the most a call may send, its stdin with it, and its reply.
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

/// A listening socket, until `close`.
pub struct Listening {
    path: String,
    ino: u64,
    closed: Arc<AtomicBool>,
    /// The connections still answered, each until its answer: one kept longer is an open file more.
    open: Arc<Mutex<HashMap<u64, UnixStream>>>,
    running: Arc<Mutex<HashSet<u32>>>,
}

/// Makes `dir` this user's private folder (`claimFolder`), or says why not.
fn claim_folder(dir: &Path) -> Result<(), String> {
    let shown = dir.display();
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(|e| crate::shared::state::node_error(&e, "mkdir", &shown.to_string()))?;
    let meta = std::fs::symlink_metadata(dir)
        .map_err(|e| crate::shared::state::node_error(&e, "lstat", &shown.to_string()))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(format!("{shown} is not a folder"));
    }
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| crate::shared::state::node_error(&e, "chmod", &shown.to_string()))
}

/// `listenCommands`: answers forwarded calls on `path` until closed. A socket a dead server left
/// is replaced, one a live server answers on is kept (the first server of a profile answers).
pub fn listen(path: &str, identity: (String, String)) -> Result<Listening, String> {
    // fitsUnixSocket: sun_path's 104 bytes, its NUL among them.
    if path.len() > 103 {
        return Err(format!("its path is too long for a unix socket: {path}"));
    }
    let dir = Path::new(path).parent().unwrap_or(Path::new("/"));
    claim_folder(dir)?;
    if UnixStream::connect(path).is_ok() {
        return Err("another mesa serve answers on it".to_owned());
    }
    match std::fs::symlink_metadata(path) {
        Ok(meta) if !meta.file_type().is_socket() => return Err(format!("{path} is not a socket")),
        Ok(_) => {
            let _ = std::fs::remove_file(path);
        }
        Err(_) => {}
    }
    let listener = UnixListener::bind(path).map_err(|e| format!("listen {e} {path}"))?;
    // Until the socket is 0600, no call is taken: nothing accepts before this.
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| crate::shared::state::node_error(&e, "chmod", path))?;
    let ino = std::fs::symlink_metadata(path)
        .map_err(|e| e.to_string())?
        .ino();
    let listening = Listening {
        path: path.to_owned(),
        ino,
        closed: Arc::new(AtomicBool::new(false)),
        open: Arc::new(Mutex::new(HashMap::new())),
        running: Arc::new(Mutex::new(HashSet::new())),
    };
    let (closed, open, running) = (
        listening.closed.clone(),
        listening.open.clone(),
        listening.running.clone(),
    );
    let identity = Arc::new(identity);
    std::thread::spawn(move || {
        for (id, stream) in (0..).zip(listener.incoming()) {
            if closed.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            if let (Ok(clone), Ok(mut open)) = (stream.try_clone(), open.lock()) {
                open.insert(id, clone);
            }
            let (identity, running, open) = (identity.clone(), running.clone(), open.clone());
            std::thread::spawn(move || {
                answer(&stream, &identity, &running);
                // A caller gone mid-call has no one to answer.
                let _ = stream.shutdown(std::net::Shutdown::Both);
                if let Ok(mut open) = open.lock() {
                    open.remove(&id);
                }
            });
        }
    });
    Ok(listening)
}

impl Listening {
    /// Closing cuts the calls still open, so a long one never holds up the app's quit; the
    /// socket goes only while it is still this server's.
    pub fn close(self) {
        self.closed.store(true, Ordering::SeqCst);
        // Wakes the accept loop, which then sees it is closed.
        let _ = UnixStream::connect(&self.path);
        if let Ok(open) = self.open.lock() {
            for stream in open.values() {
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        }
        if let Ok(running) = self.running.lock() {
            for pid in running.iter() {
                crate::shared::process::terminate(*pid);
            }
        }
        if std::fs::symlink_metadata(&self.path).is_ok_and(|m| m.ino() == self.ino) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// The process that connected, which it cannot say itself.
fn peer(stream: &UnixStream) -> Option<u32> {
    use std::os::fd::AsRawFd;
    #[cfg(target_os = "macos")]
    let (level, name, mut found) = (libc::SOL_LOCAL, libc::LOCAL_PEERPID, 0 as libc::pid_t);
    #[cfg(not(target_os = "macos"))]
    let (level, name, mut found) = (
        libc::SOL_SOCKET,
        libc::SO_PEERCRED,
        libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        },
    );
    let mut size = std::mem::size_of_val(&found) as libc::socklen_t;
    // SAFETY: the option writes at most `size` bytes into `found`, which lives past the call.
    let got = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            level,
            name,
            (&raw mut found).cast(),
            &mut size,
        )
    };
    #[cfg(target_os = "macos")]
    let pid = found;
    #[cfg(not(target_os = "macos"))]
    let pid = found.pid;
    (got == 0)
        .then(|| u32::try_from(pid).ok())
        .flatten()
        .filter(|pid| *pid > 0)
}

fn send(mut stream: &UnixStream, message: &Value) {
    let _ = stream
        .write_all(format!("{}\n", crate::shared::formats::js_json::compact(message)).as_bytes());
}

/// command-socket.ts `parse`: a line's JSON object, or an empty one; `None` when JSON.parse
/// could read it apart.
fn parse(text: &str) -> Option<Map<String, Value>> {
    Some(match crate::shared::formats::js_json::parse(text)? {
        Some(Value::Object(map)) => map,
        Some(Value::Array(items)) => items
            .into_iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        _ => Map::new(),
    })
}

/// One connection's call, from its header to its reply (command-socket.ts `answer`).
fn answer(stream: &UnixStream, identity: &(String, String), running: &Mutex<HashSet<u32>>) {
    let Ok(reader) = stream.try_clone() else {
        return;
    };
    let mut lines = Lines::new(reader);
    let Some(first) = lines.next_line() else {
        return;
    };
    let here = json!({"here": true});
    let Some(header) = parse(&first) else {
        // Read apart from JSON.parse: its caller runs it.
        return send(stream, &here);
    };
    let Some(call) = forwarded(&header) else {
        let (code, stdout) = crate::serve::request::refused("mesa serve: not a forwarded call");
        return send(
            stream,
            &json!({"code": code, "stdout": stdout, "stderr": ""}),
        );
    };
    if call.0 != identity.0 || call.1 != identity.1 {
        return send(stream, &here);
    }
    let (argv, caller) = (call.2, call.3);
    let peer = peer(stream).unwrap_or(0);
    // What a process of its own cannot be given (a NUL), or a home not this server's (whose
    // profile core would read here): its caller runs it, as it would with no server.
    let nul = |s: &str| s.contains('\0');
    let home = std::env::var("HOME").ok();
    let caller_home = caller
        .env
        .iter()
        .find(|(k, _)| k == "HOME")
        .map(|(_, v)| v.clone());
    if argv.iter().any(|a| nul(a))
        || caller
            .env
            .iter()
            .any(|(k, v)| nul(k) || nul(v) || k.is_empty() || k.contains('='))
        || nul(&caller.cwd)
        || !Path::new(&caller.cwd).is_dir()
        || caller_home != home
    {
        return send(stream, &here);
    }
    send(stream, &json!({"ready": true}));
    // A caller that gave up waiting closed instead, and runs the call itself.
    let go = lines.next_line().and_then(|line| parse(&line));
    if go.is_none_or(|m| m.get("go") != Some(&Value::Bool(true))) {
        return;
    }
    let Ok(writer) = stream.try_clone() else {
        return;
    };
    let ask = move || {
        send(&writer, &json!({"stdin": true}));
        let message = lines.next_line().and_then(|line| parse(&line));
        if lines.read > MAX_MESSAGE_BYTES + 1024 {
            return Asked::Missing;
        }
        match message {
            Some(m) if m.get("tooLarge") == Some(&Value::Bool(true)) => Asked::TooLarge,
            Some(m) => match m.get("stdin") {
                Some(Value::String(text)) => Asked::Text(text.clone()),
                _ => Asked::Missing,
            },
            None => Asked::Missing,
        }
    };
    let started = std::cell::Cell::new(None);
    let track = |pid: u32| {
        started.set(Some(pid));
        if let Ok(mut r) = running.lock() {
            r.insert(pid);
        }
    };
    let outcome = crate::serve::call::run(
        &argv,
        Some(&caller),
        Some(peer),
        Input::Ask(Box::new(ask)),
        None,
        track,
    );
    // Ended: its number may be another process's by the time this server closes.
    if let (Some(pid), Ok(mut r)) = (started.get(), running.lock()) {
        r.remove(&pid);
    }
    let reply = match outcome {
        None | Some(Outcome::Here) => here,
        Some(Outcome::Reply {
            code,
            stdout,
            stderr,
            exec,
        }) => {
            let mut reply = json!({"code": code, "stdout": stdout, "stderr": stderr});
            if let Some(exec) = exec {
                reply["exec"] = json!(exec);
            }
            reply
        }
    };
    let line = crate::shared::formats::js_json::compact(&reply);
    if line.len() < MAX_MESSAGE_BYTES {
        send(stream, &reply);
    } else {
        let mib = MAX_MESSAGE_BYTES / 1024 / 1024;
        let stderr = format!(
            "mesa: the call ran, but its output passed {mib} MiB, the most the Command socket carries\n"
        );
        send(stream, &json!({"code": 1, "stdout": "", "stderr": stderr}));
    }
}

/// command-socket.ts `parseForwarded`: the header's version, build, argv and caller; `None` when
/// the line is none.
fn forwarded(v: &Map<String, Value>) -> Option<(String, String, Vec<String>, Caller)> {
    let text = |k: &str| v.get(k)?.as_str().map(str::to_owned);
    let argv = v
        .get("argv")?
        .as_array()?
        .iter()
        .map(|a| a.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()?;
    // typeof env === 'object' (an array is one too), every value a string.
    let env: Vec<(String, String)> = match v.get("env")? {
        Value::Object(map) => map
            .iter()
            .map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
            .collect::<Option<_>>()?,
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| Some((i.to_string(), v.as_str()?.to_owned())))
            .collect::<Option<_>>()?,
        _ => return None,
    };
    let started_at = crate::shared::formats::js_json::number_value(
        v.get("startedAt").filter(|n| n.is_number())?,
    );
    Some((
        text("version")?,
        text("build")?,
        argv,
        Caller {
            env,
            cwd: text("cwd")?,
            started_at,
        },
    ))
}
