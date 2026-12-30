//! Ordered exchanges share the same follow input and event limits.
use super::Emit;
use serde::Deserialize;
use serde_json::json;
use std::io::{BufRead, Read};
use std::sync::mpsc::{self, Receiver};

const INVALID: &str = "Send a JSON object with a message string up to 1 MiB.";

// The one-shot CLI exits with the socket. Bound both the pending line and the queue.
fn outgoing() -> Receiver<Result<String, &'static str>> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        message: String,
    }
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        loop {
            let mut line = String::new();
            match input.by_ref().take(8 << 20).read_line(&mut line) {
                Ok(0) => break,
                Ok(_) if line.ends_with('\n') => {}
                _ => {
                    let _ = tx.send(Err(INVALID));
                    break;
                }
            }
            let text = serde_json::from_str::<Text>(&line)
                .ok()
                .filter(|t| t.message.len() <= 1 << 20)
                .map(|t| t.message)
                .ok_or(INVALID);
            if tx.send(text).is_err() {
                break;
            }
        }
    });
    rx
}

pub(super) struct Messages<'a> {
    first: Option<String>,
    queue: Option<Receiver<Result<String, &'static str>>>,
    expected: &'a str,
    sequence: usize,
    bytes: usize,
}

impl<'a> Messages<'a> {
    pub fn new(body: String, expected: &'a str, follow: bool) -> Self {
        Self {
            first: (!body.is_empty()).then_some(body),
            queue: follow.then(outgoing),
            expected,
            sequence: 0,
            bytes: 0,
        }
    }

    pub fn next(&mut self) -> Result<Option<String>, String> {
        self.first
            .take()
            .map(Ok)
            .or_else(|| self.queue.as_ref()?.try_recv().ok())
            .transpose()
            .map_err(String::from)
    }

    pub fn check(&self, size: usize) -> Result<(), String> {
        if size > (4 << 20) - self.bytes || self.sequence >= 500 {
            return Err("Stopped at the limit of 500 messages or 4 MiB.".into());
        }
        Ok(())
    }

    pub fn record(
        &mut self,
        direction: &str,
        text: &str,
        emit: &mut Emit<'_>,
    ) -> Result<usize, String> {
        let mut event = self.event(direction, text.len())?;
        event["data"] = json!(text);
        event["matches"] = json!(direction == "Sent" || text.contains(self.expected));
        emit(event)?;
        Ok(self.sequence)
    }

    // Binary bytes can contain decoded credentials even when they form valid UTF-8.
    pub fn binary(
        &mut self,
        direction: &str,
        size: usize,
        emit: &mut Emit<'_>,
    ) -> Result<(), String> {
        let mut event = self.event(direction, size)?;
        event["binaryBytes"] = json!(size);
        event["data"] = json!("");
        event["matches"] = json!(direction == "Sent" || self.expected.is_empty());
        emit(event)
    }

    fn event(&mut self, direction: &str, size: usize) -> Result<serde_json::Value, String> {
        self.check(size)?;
        self.bytes += size;
        self.sequence += 1;
        Ok(
            json!({"type":"message","sequence":self.sequence,"receivedAt":crate::shared::state::now_ms(),"direction":direction}),
        )
    }
}
