//! What `mesa serve` keeps for a caller on a machine (ADR-0048), who has only this stream: a call's
//! stdin asked for when the command reads it, a chat followed as it is written, and a line when
//! the sessions change.
//!   caller: {"id","args","ask":true}     server: {"id","stdin":true}; caller: {"id","stdin":"..."}
//!   caller: {"id","args","follow":true}  server: {"id","line":"..."} for each line it prints;
//!           caller: {"id","input":"..."} to write to it, {"id","end":true} to end it
//!   caller: {"id","events":true}         server: {"event":"sessions"} after each change

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

/// A line for a call already open, by its id.
enum Waits {
    Stdin(Sender<String>),
    Follow(ChildStdin, u32),
}

#[derive(Clone, Default)]
pub struct Open(Arc<Mutex<HashMap<String, Waits>>>);

impl Open {
    /// Takes `line` when it is for a call already open.
    pub fn take(&self, line: &str) -> bool {
        let Ok(line) = serde_json::from_str::<Value>(line) else {
            return false;
        };
        if !line["id"].is_number() || line.get("args").is_some() {
            return false;
        }
        let id = line["id"].to_string();
        let Ok(mut open) = self.0.lock() else {
            return false;
        };
        if let Some(text) = line["stdin"].as_str() {
            if let Some(Waits::Stdin(give)) = open.remove(&id) {
                let _ = give.send(text.to_owned());
            }
            return true;
        }
        if let Some(text) = line["input"].as_str() {
            if let Some(Waits::Follow(stdin, _)) = open.get_mut(&id) {
                let _ = writeln!(stdin, "{text}").and_then(|()| stdin.flush());
            }
            return true;
        }
        if line["end"] == true {
            if let Some(Waits::Follow(_, pid)) = open.remove(&id) {
                crate::serve::call::stop(pid);
            }
            return true;
        }
        false
    }

    /// Where the stdin of call `id` arrives.
    pub fn stdin(&self, id: &Value) -> Receiver<String> {
        let (give, given) = channel();
        self.keep(id, Waits::Stdin(give));
        given
    }

    fn keep(&self, id: &Value, waits: Waits) {
        if let Ok(mut open) = self.0.lock() {
            open.insert(id.to_string(), waits);
        }
    }

    /// Call `id` ended: a stdin nobody asked for is not waited for.
    pub fn done(&self, id: &Value) {
        if let Ok(mut open) = self.0.lock() {
            open.remove(&id.to_string());
        }
    }

    /// The caller is gone: nothing gets another line, and what is followed ends.
    pub fn close(&self) {
        let Ok(mut open) = self.0.lock() else { return };
        for (_, waits) in open.drain() {
            if let Waits::Follow(_, pid) = waits {
                crate::serve::call::stop(pid);
            }
        }
    }

    /// Runs `args`, a chat's follow and nothing else, giving each line it prints; its exit code.
    pub fn follow(&self, id: &Value, args: &[String], line: impl Fn(&str)) -> Result<u8, String> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let flags = words.iter().take_while(|w| **w != "--");
        if words.first() != Some(&"chat") || !flags.clone().any(|w| *w == "--follow") {
            return Err("only a chat is followed".to_owned());
        }
        let exe = crate::shared::self_path::exe().ok_or("cannot find mesa")?;
        let mut child: Child = Command::new(exe)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(stdin) = child.stdin.take() {
            self.keep(id, Waits::Follow(stdin, child.id()));
        }
        if let Some(stdout) = child.stdout.take() {
            for text in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
                line(&String::from_utf8_lossy(&text));
            }
        }
        // Forgotten before it is waited for, so its pid is never another process's.
        self.done(id);
        let code = child.wait().ok().and_then(|status| status.code());
        Ok(code.unwrap_or(1) as u8)
    }
}

/// How often the folders are looked at.
const LOOK: Duration = Duration::from_millis(700);

/// Calls `changed` when a hook wrote an event or a session came or went, until it says to stop.
/// shortcut: a look at each file's size and time, not the system's own watch, which would be a new
/// dependency here; worth it once a profile keeps thousands of event files.
pub fn watch(sessions: &Path, changed: impl Fn() -> bool) {
    let mut last = seen(sessions);
    loop {
        std::thread::sleep(LOOK);
        let now = seen(sessions);
        if now != last {
            last = now;
            if !changed() {
                return;
            }
        }
    }
}

/// The event files with their sizes and times, and the names of the session records: a record's
/// own changes are left out, as reading the sessions writes some.
fn seen(sessions: &Path) -> Vec<(std::ffi::OsString, u64, Option<std::time::SystemTime>)> {
    let entries = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut all: Vec<_> = entries(&sessions.join("events"))
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            Some((entry.file_name(), meta.len(), meta.modified().ok()))
        })
        .chain(
            entries(sessions)
                .filter(|entry| entry.path().extension().is_some_and(|e| e == "json"))
                .map(|entry| (entry.file_name(), 0, None)),
        )
        .collect();
    all.sort();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hooks_line_and_a_new_session_are_changes_and_a_look_is_none() {
        let dir = std::env::temp_dir().join(format!("mesa-open-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("events")).unwrap();
        std::fs::write(dir.join("a.json"), "{}").unwrap();
        let first = seen(&dir);
        std::fs::write(dir.join("a.json"), "{\"looked\":1}").unwrap();
        assert_eq!(seen(&dir), first);
        std::fs::write(dir.join("events/a.jsonl"), "{}\n").unwrap();
        let second = seen(&dir);
        assert_ne!(second, first);
        std::fs::write(dir.join("b.json"), "{}").unwrap();
        assert_ne!(seen(&dir), second);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_a_chat_is_followed() {
        let open = Open::default();
        for args in [
            &["serve"][..],
            &["chat", "ab12cd34"],
            &["chat", "--", "--follow"],
        ] {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
            assert!(open.follow(&serde_json::json!(1), &args, |_| {}).is_err());
        }
    }
}
