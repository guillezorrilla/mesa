//! The person's own program answers a mock's calls: one JSON line for a call, one for its answer.
use super::http::Asked;
use crate::api::model::token;
use crate::api::program::{self, Program, Silent};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(10);

pub(super) struct Handler {
    words: Vec<String>,
    program: Mutex<Option<Running>>,
}

struct Running {
    program: Program,
    /// Until its first answer it may still print what it prints on starting.
    answered: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reply {
    #[serde(default = "fine")]
    pub status: u16,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// Text as it is, anything else as JSON.
    #[serde(default)]
    pub body: Value,
}

fn fine() -> u16 {
    200
}

impl Reply {
    fn valid(&self) -> bool {
        (200..=599).contains(&self.status)
            && self
                .headers
                .iter()
                .all(|(key, value)| token(key) && !value.chars().any(char::is_control))
    }

    pub fn text(&self) -> String {
        match &self.body {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        }
    }
}

fn start(words: &[String]) -> Result<Running, String> {
    let program = Program::start(words, std::iter::empty())?
        .ok_or("Could not start the handler. Check the command.")?;
    Ok(Running {
        program,
        answered: false,
    })
}

impl Running {
    fn ask(&mut self, call: &Value) -> Result<String, Silent> {
        self.program.hush();
        self.program.write(call)?;
        let deadline = Instant::now() + PATIENCE;
        loop {
            let line = self.program.read(deadline)?;
            let answer = line.trim_start();
            if self.answered || answer.starts_with('{') || answer.trim_end() == "null" {
                self.answered = true;
                return Ok(line);
            }
        }
    }
}

impl Handler {
    pub fn new(line: &str) -> Result<Self, String> {
        let words = program::words(line).ok_or(
            "Enter the command that answers, such as node handler.mjs, without variables.",
        )?;
        let program = Mutex::new(Some(start(&words)?));
        Ok(Self { words, program })
    }

    /// Stop it, so its own state starts again with the next call.
    pub fn reset(&self) {
        if let Ok(mut program) = self.program.lock() {
            *program = None;
        }
    }

    /// Its answer, or None when it leaves the call to the saved examples. Calls wait their turn.
    pub fn answer(&self, asked: &Asked) -> Result<Option<Reply>, (u16, &'static str)> {
        let (path, rows) = super::mock::route(&asked.target);
        // A key given twice has all its values.
        let mut query = serde_json::Map::new();
        for (key, value) in rows {
            match query.get_mut(&key) {
                Some(Value::Array(all)) => all.push(json!(value)),
                Some(one) => *one = json!([one.take(), value]),
                None => {
                    query.insert(key, json!(value));
                }
            }
        }
        let headers: BTreeMap<&str, &str> = asked
            .headers
            .iter()
            .map(|h| (h.key.as_str(), h.value.as_str()))
            .collect();
        let call = json!({"method":asked.method,"path":path,"query":query,"headers":headers,
            "body":String::from_utf8_lossy(&asked.body)});
        let mut held = self
            .program
            .lock()
            .map_err(|_| (502, "The handler stopped."))?;
        if held.is_none() {
            *held = start(&self.words).ok();
        }
        let running = held
            .as_mut()
            .ok_or((502, "The handler could not start again."))?;
        let line = match running.ask(&call) {
            Ok(line) => line,
            Err(silent) => {
                // A late answer would go to the next call.
                *held = None;
                return Err(match silent {
                    Silent::Late => (504, "The handler took longer than 10 seconds."),
                    Silent::Ended => (502, "The handler ended before it answered."),
                });
            }
        };
        let reply = serde_json::from_str::<Option<Reply>>(&line)
            .ok()
            .filter(|reply| reply.as_ref().is_none_or(Reply::valid));
        if reply.is_none() {
            // Its real answer may still follow, and would go to the next call.
            *held = None;
        }
        reply.ok_or((502, "The handler printed something other than one answer."))
    }
}
