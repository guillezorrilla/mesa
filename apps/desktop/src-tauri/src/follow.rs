//! A Structured session's live chat (ADR-0029): while its chat is open, one `mesa chat <id>
//! --follow` runs and each JSON line it prints reaches the renderer as a `follow://line/<id>`
//! event, so a reply shows as it is written with no CLI call per refresh. A follow that ends
//! without its `end` line (it crashed, mesa was updated) starts again after a back-off; closing the
//! chat or quitting the app kills it. A chat on a machine is followed over the connection the window
//! keeps to it (machines/connection.rs).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, State};

use crate::bridge;
use crate::gate::Gate;
use crate::machines::{Answer, Connection, Machines};

/// How many starts in a row may fail (mesa missing, say) before a follow gives up.
const MAX_FAILED_STARTS: u32 = 5;

/// The first wait before a follow that ended starts again, doubled each time up to MAX_BACKOFF,
/// and back to the first once a follow has run for STEADY.
const FIRST_BACKOFF: Duration = Duration::from_millis(500);
const MAX_BACKOFF: Duration = Duration::from_secs(10);
const STEADY: Duration = Duration::from_secs(30);

/// What runs a follow: a process here, or one on a machine by its id on the connection.
enum Running {
    Here(Child),
    There(Arc<Connection>, u64),
}

/// One open chat's follow: what runs it now, and whether the chat closed.
#[derive(Default)]
pub struct Follow {
    closed: AtomicBool,
    running: Mutex<Option<Running>>,
    /// Its lines, held until the renderer listens (gate.rs).
    gate: Mutex<Gate<String>>,
}

impl Follow {
    /// Writes `line` to its process's stdin: a request `mesa chat --follow` answers on its stdout.
    /// Refused while no process runs (starting again), so the caller can send another way.
    fn write(&self, line: &str) -> Result<(), String> {
        let mut slot = self.running.lock().unwrap();
        let stdin = match slot.as_mut() {
            Some(Running::There(connection, id)) => return connection.input(*id, line),
            Some(Running::Here(child)) => child.stdin.as_mut(),
            None => None,
        };
        let stdin = stdin.ok_or("the chat's follow is not running")?;
        stdin
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|()| stdin.flush())
            .map_err(|e| e.to_string())
    }

    /// Ends it for good: no restart, and its process killed and reaped.
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        let running = self.running.lock().unwrap().take();
        match running {
            Some(Running::Here(child)) => kill_all(child),
            Some(Running::There(connection, id)) => connection.forget(id),
            None => {}
        }
    }
}

/// Kills the process group `pid` leads. shortcut: `/bin/kill` rather than a libc dependency for one
/// call.
pub fn kill_group(pid: u32) {
    let _ = std::process::Command::new("/bin/kill")
        .args(["-KILL", &format!("-{pid}")])
        // One that has ended already is no news.
        .stderr(Stdio::null())
        .status();
}

/// Kills `child` with its group and reaps it: a mesa run through a wrapper leaves a child that would
/// hold stdout open.
fn kill_all(mut child: Child) {
    kill_group(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

/// Every open chat's follow, by id.
#[derive(Default)]
pub struct Follows {
    next: AtomicU32,
    open: Mutex<HashMap<String, Arc<Follow>>>,
}

impl Follows {
    /// Kills every follow: the app is quitting.
    pub fn close_all(&self) {
        for (_, follow) in self.open.lock().unwrap().drain() {
            follow.close();
        }
    }
}

/// Runs `argv` (after mesa's own command) until it ends, sending each line to `on_line`; whether
/// it printed its `end` line. Tauri-free, so `cargo test` drives it.
fn run_once(
    follow: &Follow,
    command: std::process::Command,
    on_line: &mut impl FnMut(String),
) -> Result<bool, String> {
    let mut command = command;
    // Its own process group, so a close kills whatever it started too (kill_group).
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command
        // Kept open: a follow ends when its stdin closes, which is the app going away.
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start mesa: {e}"))?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    {
        let mut slot = follow.running.lock().unwrap();
        if follow.closed.load(Ordering::SeqCst) {
            drop(slot);
            kill_all(child);
            return Ok(true);
        }
        *slot = Some(Running::Here(child));
    }
    let mut ended = false;
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        ended = is_end(&line);
        on_line(line);
    }
    // Not waited for under the lock, which a write takes on the main thread.
    let running = follow.running.lock().unwrap().take();
    if let Some(Running::Here(mut child)) = running {
        let _ = child.wait();
    }
    Ok(ended)
}

/// Whether `line` is a follow's last.
fn is_end(line: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(line).is_ok_and(|v| v["type"] == "end")
}

/// `run_once` for a chat on a machine, over the connection the window keeps to it: waits for one,
/// however long the machine is away, so the chat goes on by itself after a reconnect.
fn run_there(
    follow: &Follow,
    connection: &Arc<Connection>,
    args: &[String],
    on_line: &mut impl FnMut(String),
) -> bool {
    while !connection.wait(Duration::from_millis(500)) {
        if follow.closed.load(Ordering::SeqCst) || connection.closed() {
            return true;
        }
    }
    let Some((id, answers)) = connection.follow(args) else {
        return false;
    };
    {
        let mut slot = follow.running.lock().unwrap();
        if follow.closed.load(Ordering::SeqCst) {
            connection.forget(id);
            return true;
        }
        *slot = Some(Running::There(connection.clone(), id));
    }
    let mut ended = false;
    while let Ok(Answer::Line(line)) = answers.recv() {
        if !line.trim().is_empty() {
            ended = is_end(&line);
            on_line(line);
        }
    }
    follow.running.lock().unwrap().take();
    ended
}

/// Follows `args` with `on_line` for every line, starting again with back-off until it prints
/// `end` or `follow` closes; `command` makes each process.
fn keep_following(
    follow: &Follow,
    command: impl Fn() -> Result<std::process::Command, String>,
    on_line: impl FnMut(String),
    sleep: impl Fn(Duration),
) {
    let once = |on_line: &mut _| command().and_then(|c| run_once(follow, c, on_line));
    keep_running(follow, once, on_line, sleep);
}

/// `keep_following` for any way to run it: `once` runs it until it stops, true when for good.
fn keep_running<L: FnMut(String)>(
    follow: &Follow,
    once: impl Fn(&mut L) -> Result<bool, String>,
    mut on_line: L,
    sleep: impl Fn(Duration),
) {
    let mut backoff = FIRST_BACKOFF;
    let mut failed = 0;
    while !follow.closed.load(Ordering::SeqCst) {
        let started = Instant::now();
        let ended = match once(&mut on_line) {
            Ok(ended) => {
                failed = 0;
                ended
            }
            // One that cannot start at all is given up after a few tries, not retried forever.
            Err(_) if failed + 1 >= MAX_FAILED_STARTS => return,
            Err(_) => {
                failed += 1;
                false
            }
        };
        if ended || follow.closed.load(Ordering::SeqCst) {
            return;
        }
        if started.elapsed() >= STEADY {
            backoff = FIRST_BACKOFF;
        }
        sleep(backoff);
        backoff = (backoff * 2).min(MAX_BACKOFF);
    }
}

/// Starts following `session_id`'s chat, its newest `count` replies first. Lines are held until
/// `follow_ready`, then come as `follow://line/<id>` events (each one JSON line of `mesa chat
/// --follow`); `follow://exit/<id>` when it ends for good.
#[tauri::command]
pub fn follow_open(
    app: AppHandle,
    follows: State<'_, Follows>,
    machines: State<'_, Machines>,
    session_id: String,
    count: u32,
    machine: Option<String>,
) -> Result<String, String> {
    let connection = match &machine {
        Some(machine) => Some(machines.of(machine).ok_or("the machine is not shown")?),
        None => None,
    };
    let id = format!("f{}", follows.next.fetch_add(1, Ordering::Relaxed) + 1);
    let follow = Arc::new(Follow::default());
    follows
        .open
        .lock()
        .unwrap()
        .insert(id.clone(), follow.clone());
    let (line_event, exit_event) = (format!("follow://line/{id}"), format!("follow://exit/{id}"));
    let gone = id.clone();
    std::thread::spawn(move || {
        let args = [
            "chat",
            "--follow",
            "--count",
            &count.to_string(),
            "--",
            &session_id,
        ]
        .map(String::from);
        let emitter = app.clone();
        let gated = follow.clone();
        let on_line = move |line| {
            let mut gate = gated.gate.lock().unwrap();
            gate.pass(line, |l| emitter.emit(&line_event, l).is_ok());
        };
        if let Some(connection) = connection {
            let once = |on_line: &mut _| Ok(run_there(&follow, &connection, &args, on_line));
            keep_running(&follow, once, on_line, std::thread::sleep);
        } else {
            let command = || {
                let mut cmd = bridge::mesa()?;
                cmd.args(&args);
                Ok(cmd)
            };
            keep_following(&follow, command, on_line, std::thread::sleep);
        }
        // Ended for good (its `end`, or it could not start): the renderer may open another.
        app.state::<Follows>().open.lock().unwrap().remove(&gone);
        let _ = app.emit(&exit_event, ());
    });
    Ok(id)
}

/// Starts an agent's sign-in on `machine` (`mesa machines sign-in`), whose lines, codes and end go as a
/// chat's follow does. It runs once: one that failed is the person's to start again.
#[tauri::command]
pub fn sign_in_open(
    app: AppHandle,
    follows: State<'_, Follows>,
    machine: String,
    agent: String,
) -> String {
    let id = format!("f{}", follows.next.fetch_add(1, Ordering::Relaxed) + 1);
    let follow = Arc::new(Follow::default());
    follows
        .open
        .lock()
        .unwrap()
        .insert(id.clone(), follow.clone());
    let gone = id.clone();
    std::thread::spawn(move || {
        let line_event = format!("follow://line/{gone}");
        let mut on_line = |line| {
            let mut gate = follow.gate.lock().unwrap();
            gate.pass(line, |l| app.emit(&line_event, l).is_ok());
        };
        let ended = bridge::mesa().and_then(|mut mesa| {
            mesa.args(["machines", "sign-in", "--json", "--", &machine, &agent]);
            run_once(&follow, mesa, &mut on_line)
        });
        if ended != Ok(true) {
            on_line(r#"{"type":"end","ok":false,"reason":"lost"}"#.to_owned());
        }
        // Kept until the renderer closes it: what it said may still be held for it.
    });
    id
}

/// The renderer listens now: the lines held so far go out, then the rest as they come.
#[tauri::command]
pub fn follow_ready(
    app: AppHandle,
    follows: State<'_, Follows>,
    follow_id: String,
) -> Result<(), String> {
    let follow = follows
        .open
        .lock()
        .unwrap()
        .get(&follow_id)
        .cloned()
        .ok_or("no such follow")?;
    for line in follow.gate.lock().unwrap().open() {
        let _ = app.emit(&format!("follow://line/{follow_id}"), line);
    }
    Ok(())
}

/// Sends one request line to a chat's follow (`mesa chat --follow` reads it on stdin and answers
/// with a `reply` line): an action on the session without a new mesa process.
#[tauri::command]
pub fn follow_write(
    follows: State<'_, Follows>,
    follow_id: String,
    line: String,
) -> Result<(), String> {
    let follow = follows
        .open
        .lock()
        .unwrap()
        .get(&follow_id)
        .cloned()
        .ok_or("no such follow")?;
    follow.write(&line)
}

/// Ends a chat's follow and kills its process, off the main thread.
#[tauri::command]
pub async fn follow_close(follows: State<'_, Follows>, follow_id: String) -> Result<(), String> {
    let Some(follow) = follows.open.lock().unwrap().remove(&follow_id) else {
        return Ok(());
    };
    tauri::async_runtime::spawn_blocking(move || follow.close())
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn sh(script: &str) -> Result<Command, String> {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", script]);
        Ok(cmd)
    }

    #[test]
    fn a_follow_passes_each_line_and_stops_at_its_end_line() {
        let follow = Follow::default();
        let mut lines = Vec::new();
        keep_following(
            &follow,
            || sh(r#"echo '{"type":"chat"}'; echo; echo '{"type":"end"}'"#),
            |line| lines.push(line),
            |_| panic!("a follow that ended is not started again"),
        );
        assert_eq!(lines, [r#"{"type":"chat"}"#, r#"{"type":"end"}"#]);
    }

    #[test]
    fn a_follow_that_dies_starts_again_with_a_growing_back_off() {
        let follow = Follow::default();
        let runs = AtomicU32::new(0);
        let waits = Mutex::new(Vec::new());
        keep_following(
            &follow,
            || {
                // The third run ends properly.
                let n = runs.fetch_add(1, Ordering::SeqCst);
                sh(if n < 2 {
                    "echo '{\"type\":\"chat\"}'"
                } else {
                    "echo '{\"type\":\"end\"}'"
                })
            },
            |_| {},
            |wait| waits.lock().unwrap().push(wait),
        );
        assert_eq!(runs.load(Ordering::SeqCst), 3);
        assert_eq!(*waits.lock().unwrap(), [FIRST_BACKOFF, FIRST_BACKOFF * 2]);
    }

    #[test]
    fn a_follow_that_cannot_start_gives_up_after_a_few_tries() {
        let follow = Follow::default();
        let tries = AtomicU32::new(0);
        keep_following(
            &follow,
            || {
                tries.fetch_add(1, Ordering::SeqCst);
                Err("cannot start mesa".to_string())
            },
            |_| {},
            |_| {},
        );
        assert_eq!(tries.load(Ordering::SeqCst), MAX_FAILED_STARTS);
    }

    #[test]
    fn a_line_written_reaches_the_follow_and_its_answer_comes_back() {
        let follow = Arc::new(Follow::default());
        let running = follow.clone();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let thread = std::thread::spawn(move || {
            keep_following(
                &running,
                || sh(r#"read l; echo "$l"; echo '{"type":"end"}'"#),
                move |line| {
                    let _ = tx.send(line);
                },
                |_| {},
            );
        });
        assert!(Follow::default().write("nobody").is_err(), "no process yet");
        while follow.write(r#"{"type":"run"}"#).is_err() {
            std::thread::sleep(Duration::from_millis(10));
        }
        thread.join().unwrap();
        assert_eq!(rx.recv().unwrap(), r#"{"type":"run"}"#);
    }

    #[test]
    fn closing_a_follow_kills_its_process_and_starts_no_other() {
        let follow = Arc::new(Follow::default());
        let running = follow.clone();
        let started = Instant::now();
        let thread = std::thread::spawn(move || {
            keep_following(
                &running,
                || sh("echo '{\"type\":\"chat\"}'; sleep 30"),
                |_| {},
                |_| {},
            );
        });
        while follow.running.lock().unwrap().is_none() {
            std::thread::sleep(Duration::from_millis(10));
        }
        follow.close();
        thread.join().unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the sleep was killed"
        );
    }

    #[test]
    #[ignore = "live: MESA_FOLLOW_SESSION names a running Structured session of MESA_PROFILE"]
    fn twenty_chats_opened_and_closed_leave_no_follow_running() {
        let session = std::env::var("MESA_FOLLOW_SESSION").expect("MESA_FOLLOW_SESSION");
        for _ in 0..20 {
            let follow = Arc::new(Follow::default());
            let running = follow.clone();
            let id = session.clone();
            let (tx, rx) = std::sync::mpsc::channel::<String>();
            let thread = std::thread::spawn(move || {
                keep_following(
                    &running,
                    || {
                        let mut cmd = bridge::mesa_command(None)?;
                        cmd.args(["chat", "--follow", "--", &id]);
                        Ok(cmd)
                    },
                    move |line| {
                        let _ = tx.send(line);
                    },
                    std::thread::sleep,
                );
            });
            let first = rx
                .recv_timeout(Duration::from_secs(20))
                .expect("the chat line");
            assert!(first.contains(r#""type":"chat""#), "first line: {first}");
            follow.close();
            thread.join().unwrap();
        }
        std::thread::sleep(Duration::from_millis(500));
        let left = Command::new("pgrep")
            .args(["-f", &format!("chat --follow -- {session}")])
            .output()
            .expect("pgrep");
        assert!(
            left.stdout.is_empty(),
            "left running: {}",
            String::from_utf8_lossy(&left.stdout)
        );
    }
}
