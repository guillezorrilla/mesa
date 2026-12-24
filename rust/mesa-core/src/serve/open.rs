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

    /// Runs `args`, a chat's follow or an agent's sign-in and nothing else, giving each line it prints; its exit code.
    pub fn follow(&self, id: &Value, args: &[String], line: impl Fn(&str)) -> Result<u8, String> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let flags = words.iter().take_while(|w| **w != "--");
        let chat = words.first() == Some(&"chat") && flags.clone().any(|w| *w == "--follow");
        if !chat && !words.starts_with(&["agents", "sign-in"]) {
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
                Some(waits) => *waits = Waits::Follow(stdin, child.id()),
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
    fn only_a_chat_or_a_sign_in_is_followed() {
        let open = Open::default();
        for args in [
            &["serve"][..],
            &["chat", "ab12cd34"],
            &["chat", "--", "--follow"],
            &["agents", "accounts"],
        ] {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
            assert!(open.follow(&serde_json::json!(1), &args, |_| {}).is_err());
        }
    }
}
