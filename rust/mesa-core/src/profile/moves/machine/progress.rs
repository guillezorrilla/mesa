//! How far a copy to a machine is, for a window that shows it.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::plan::Plan;
use crate::profile::moves::journal::{self, Journal};
use crate::profile::moves::side::Side;

/// How far a copy is, in a file beside its journal, for a window that was closed meanwhile.
pub(super) struct Progress {
    /// The kind of thing, or the project, that is on its way.
    at: String,
    file: PathBuf,
    done: u64,
    all: u64,
}

fn progress_file(from: &Side, id: &str) -> PathBuf {
    journal::folder(from).join(format!("{id}.progress"))
}

impl Progress {
    pub fn new(plan: &Plan, journal: &Journal) -> Progress {
        let progress = Progress {
            at: "vault".to_owned(),
            file: progress_file(&plan.from, &journal.id),
            done: 0,
            all: plan.bytes(),
        };
        progress.write();
        progress
    }

    pub fn at(&mut self, at: &str) {
        if self.at != at {
            at.clone_into(&mut self.at);
            self.write();
        }
    }

    pub fn add(&mut self, bytes: u64) {
        self.done += bytes;
        self.write();
    }

    fn write(&self) {
        let said =
            json!({"pid": std::process::id(), "at": self.at, "done": self.done, "all": self.all});
        let _ = crate::shared::state::write_atomic(&self.file, said.to_string().as_bytes(), 0o600);
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// `{at, done, all}`, the last two in bytes, while a process copies the move `id`; null when none does.
pub(super) fn progress(from: &Side, id: &str) -> Value {
    let read = crate::shared::state::read_json(&progress_file(from, id)).flatten();
    let live = read.filter(|p| p["pid"].as_f64().is_some_and(crate::shared::process::alive));
    live.map_or(
        Value::Null,
        |p| json!({"at": p["at"], "done": p["done"], "all": p["all"]}),
    )
}
