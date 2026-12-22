//! The form of a line, version 1 (docs/audit-log.md). A reader leaves out a field it does not know, so
//! a new optional field keeps the version; a field that changes its meaning or goes raises it.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::audit::who::Who;
use crate::cli::dispatch::Call;
use crate::sessions::share::clean::Cleaner;

pub const VERSION: u64 = 1;

/// The longest text in a line, in characters: nothing that belongs there is longer.
const LONGEST: usize = 400;

/// What a line says, before its place in a log is known.
#[derive(Clone)]
pub struct Entry {
    /// The same for the same thing each time it is read, so it is written once.
    pub id: String,
    /// `receipt`, `session`, `usage` or `event`.
    pub kind: &'static str,
    /// When it happened, ISO in UTC.
    pub at: String,
    pub project: Option<String>,
    pub action: String,
    pub target: Option<String>,
    /// `ok`, `refused` or `failed`.
    pub result: &'static str,
    /// The managed key or the code of why; never a sentence.
    pub reason: Option<String>,
    pub data: Map<String, Value>,
}

/// What all the lines of one run share.
pub struct Writer {
    profile: String,
    who: Who,
    mac: String,
    cleaner: Cleaner,
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Writer {
    pub fn new(call: &Call, config: &Value) -> Writer {
        Writer {
            profile: crate::profile::context::current(call),
            who: crate::audit::who::now(),
            mac: crate::audit::who::mac(),
            cleaner: Cleaner::new(
                crate::profile::context::home(),
                crate::profile::config::secrets(config),
            ),
        }
    }

    /// `entry` as line `seq` of `log`, after the line whose hash is `prev`; no newline.
    pub fn line(&self, entry: &Entry, log: &str, seq: u64, prev: &str) -> String {
        let mut out = Map::new();
        let mut put = |key: &str, value: Value| {
            if !value.is_null() {
                out.insert(key.to_owned(), value);
            }
        };
        put("v", json!(VERSION));
        put("log", json!(log));
        put("seq", json!(seq));
        put("prev", json!(prev));
        put("id", json!(entry.id));
        put("kind", json!(entry.kind));
        put("at", json!(entry.at));
        put("logged", json!(crate::shared::state::now_iso()));
        put("profile", json!(self.profile));
        put("project", self.clean(json!(entry.project)));
        put("org", json!(self.who.org));
        put("person", json!(self.who.person));
        put("mac", json!(self.mac));
        put("app", json!(crate::cli::table::table().version));
        put("action", self.clean(json!(entry.action)));
        put("target", self.clean(json!(entry.target)));
        put("result", json!(entry.result));
        put("reason", self.clean(json!(entry.reason)));
        put("data", self.clean(Value::Object(entry.data.clone())));
        crate::shared::js_json::compact(&Value::Object(out))
    }

    /// Every text in `value`, its keys too, without a key, a share link or the home folder.
    fn clean(&self, value: Value) -> Value {
        let short =
            |text: &str| -> String { self.cleaner.text(text).chars().take(LONGEST).collect() };
        match value {
            Value::String(text) => json!(short(&text)),
            Value::Array(items) => items.into_iter().map(|v| self.clean(v)).collect(),
            Value::Object(fields) => fields
                .into_iter()
                .map(|(key, v)| (short(&key), self.clean(v)))
                .collect::<Map<_, _>>()
                .into(),
            other => other,
        }
    }
}
