//! What `mesa serve` keeps for a caller on a machine (ADR-0048), who has only this stream: a call's
//! stdin asked for when the command reads it, and a chat followed as it is written.
//!   caller: {"id","args","ask":true}     server: {"id","stdin":true}; caller: {"id","stdin":"..."}
//!   caller: {"id","args","follow":true}  server: {"id","line":"..."} for each line it prints;
//!           caller: {"id","input":"..."} to write to it, {"id","end":true} to end it

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use serde_json::Value;

/// A line for a call already open, by its id.
enum Waits {
    Stdin(Sender<String>),
    /// A follow whose process has not started: an end that comes now is kept by its absence.
    Starting,
    /// What its process reads (`feed`), and the process.
    Follow(Sender<String>, u32),
}

/// Writes each line given to `stdin`, in a thread of its own: a process that does not read holds up
/// neither the caller's other lines nor the lock on them.
fn feed(mut stdin: ChildStdin) -> Sender<String> {
    let (give, given) = channel::<String>();
    std::thread::spawn(move || {
        for line in given {
            if writeln!(stdin, "{line}")
                .and_then(|()| stdin.flush())
                .is_err()
            {
                break;
            }
        }
    });
    give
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
            if let Some(Waits::Follow(give, _)) = open.get(&id) {
                let _ = give.send(text.to_owned());
            }
            return true;
        }
        if line["end"] == true {
            if let Some(Waits::Follow(_, pid)) = open.remove(&id) {
                crate::shared::process::terminate(pid);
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
                crate::shared::process::terminate(pid);
            }
        }
    }

    /// Call `id` is a follow, said before anything else is read of the caller.
    pub fn starting(&self, id: &Value) {
        self.keep(id, Waits::Starting);
    }

    /// Runs `args`, a chat's follow or a sign-in and nothing else, giving each line it prints; its exit code.
    pub fn follow(&self, id: &Value, args: &[String], line: impl Fn(&str)) -> Result<u8, String> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let flags = words.iter().take_while(|w| **w != "--");
        let chat = words.first() == Some(&"chat") && flags.clone().any(|w| *w == "--follow");
        if !chat
            && !words.starts_with(&["agents", "sign-in"])
            && !words.starts_with(&["code", "sign-in"])
        {
            return Err("only a chat or a sign-in is followed".to_owned());
        }
        let exe = crate::shared::self_path::exe().ok_or("cannot find mesa")?;
        let mut child: Child = Command::new(exe)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        // Ended meanwhile, it is stopped, and its output ends below.
        if let (Some(stdin), Ok(mut open)) = (child.stdin.take(), self.0.lock()) {
            match open.get_mut(&id.to_string()) {
                Some(waits) => *waits = Waits::Follow(feed(stdin), child.id()),
                None => crate::shared::process::terminate(child.id()),
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_follow_that_does_not_read_holds_no_line_up() {
        let open = Open::default();
        let mut deaf = Command::new("/bin/sleep")
            .arg("20")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = deaf.stdin.take().unwrap();
        open.keep(&serde_json::json!(1), Waits::Follow(feed(stdin), deaf.id()));
        let started = std::time::Instant::now();
        // More than a pipe holds.
        let input = serde_json::json!({"id": 1, "input": "x".repeat(1 << 20)}).to_string();
        assert!(open.take(&input) && open.take(&input));
        assert!(open.take(r#"{"id":1,"end":true}"#));
        assert!(!deaf.wait().unwrap().success());
        assert!(started.elapsed().as_secs() < 10);
    }

    #[test]
    fn only_a_chat_or_a_sign_in_is_followed() {
        let open = Open::default();
        for args in [
            &["serve"][..],
            &["chat", "ab12cd34"],
            &["chat", "--", "--follow"],
            &["agents", "accounts"],
            &["code"],
        ] {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
            assert!(open.follow(&serde_json::json!(1), &args, |_| {}).is_err());
        }
    }
}
