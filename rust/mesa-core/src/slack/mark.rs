//! What the listener says of itself, in the profile's `slack-listener.json`: written by the one
//! listener that runs, read by `mesa slack status`.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::shared::state;

/// How often a listener with nothing new says it still runs.
pub(crate) const BEAT_MS: i64 = 60_000;

pub(crate) fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("slack-listener.json")
}

fn read(file: &Path) -> Map<String, Value> {
    let read = state::read_json(file).flatten();
    read.and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// The running listener's mark.
pub(crate) struct Mark {
    file: PathBuf,
    says: Map<String, Value>,
    beat: i64,
}

impl Mark {
    /// This process is the listener now: its gap began when the one before was last seen.
    pub fn start(file: PathBuf) -> Option<Mark> {
        let before = read(&file);
        let lost = before.get("lostAt").or(before.get("seenAt"));
        let mut says = Map::new();
        says.insert("pid".into(), json!(std::process::id()));
        says.insert(
            "version".into(),
            json!(crate::cli::table::table().version.as_str()),
        );
        says.insert("connected".into(), json!(false));
        for key in ["hello", "event", "gap"] {
            if let Some(value) = before.get(key) {
                says.insert(key.into(), value.clone());
            }
        }
        if let Some(lost) = lost {
            says.insert("lostAt".into(), lost.clone());
        }
        let mut mark = Mark {
            file,
            says,
            beat: 0,
        };
        mark.write(state::now_ms(), true)?;
        Some(mark)
    }

    /// Written under the file's lock, and only over this listener's own mark unless it `starts`: one
    /// told to end never takes the mark back.
    fn write(&mut self, at: i64, starts: bool) -> Option<()> {
        self.beat = at;
        self.says.insert("seenAt".into(), json!(state::iso(at)));
        let says = &self.says;
        state::change_object(&self.file, |kept| {
            (starts || kept.get("pid") == says.get("pid")).then(|| *kept = says.clone())
        })
    }

    fn set(&mut self, at: i64, key: &str, value: Value) {
        self.says.insert(key.into(), value);
        // A mark that cannot be written is only status's loss: the listener hears on.
        let _ = self.write(at, false);
    }

    /// Whether this listener still is the one to run: connecting again or disconnecting says no.
    pub fn mine(&self) -> bool {
        read(&self.file).get("pid") == self.says.get("pid")
    }

    /// Slack said hello on a connection.
    pub fn hello(&mut self, at: i64) {
        if let Some(lost) = self.says.shift_remove("lostAt") {
            let gap = json!({"from": lost, "to": state::iso(at)});
            self.says.insert("gap".into(), gap);
        }
        self.says.insert("connected".into(), json!(true));
        self.set(at, "hello", json!(state::iso(at)));
    }

    /// No connection is left since `at`.
    pub fn lost(&mut self, at: i64) {
        if self.says.insert("connected".into(), json!(false)) == Some(json!(true)) {
            self.set(at, "lostAt", json!(state::iso(at)));
        }
    }

    pub fn event(&mut self, at: i64) {
        self.set(at, "event", json!(state::iso(at)));
    }

    /// The listener ends for good, for `reason`.
    pub fn stopped(&mut self, at: i64, reason: &str) {
        let stopped = json!({"at": state::iso(at), "reason": reason});
        self.set(at, "stopped", stopped);
    }

    /// Says it still runs, once in BEAT_MS.
    pub fn beat(&mut self, at: i64) {
        if at - self.beat >= BEAT_MS {
            let _ = self.write(at, false);
        }
    }
}

/// The running listener told to end, what it heard kept.
pub(crate) fn retire(file: &Path) -> Option<()> {
    if !file.exists() {
        return Some(());
    }
    state::change_object(file, |says| {
        for key in ["pid", "version", "stopped"] {
            says.shift_remove(key);
        }
        says.insert("connected".into(), json!(false));
        Some(())
    })
}

/// The listener as `status` shows it.
pub(crate) fn shown(file: &Path) -> Map<String, Value> {
    let says = read(file);
    let runs = says
        .get("pid")
        .and_then(Value::as_f64)
        .is_some_and(crate::shared::process::alive);
    let seen = says.get("seenAt").and_then(Value::as_str);
    let fresh = seen
        .and_then(crate::shared::schema::iso_ms)
        .is_some_and(|at| state::now_ms() - at <= 3 * BEAT_MS);
    let connected = says.get("connected") == Some(&json!(true));
    let mut out = Map::new();
    out.insert("listening".into(), json!(runs && fresh && connected));
    for (key, name) in [
        ("hello", "lastHello"),
        ("event", "lastEvent"),
        ("gap", "lastGap"),
        ("stopped", "stopped"),
    ] {
        if let Some(value) = says.get(key) {
            out.insert(name.into(), value.clone());
        }
    }
    out
}
