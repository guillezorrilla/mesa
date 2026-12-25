//! How far a copy to a machine is, for a window that shows it: each of its steps, and the bytes.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::plan::Plan;
use crate::profile::moves::journal::{self, Journal, State};
use crate::profile::moves::side::Side;

/// The last step: all that was sent is read there again.
pub(super) const COMPARE: &str = "compare";

/// How far a copy is, in a file beside its journal, for a window that was closed meanwhile. One that was
/// cut off leaves where it stopped.
pub(super) struct Progress {
    /// The kind of thing, or the project, that is on its way.
    at: String,
    file: PathBuf,
    done: u64,
    all: u64,
    over: bool,
}

fn progress_file(from: &Side, id: &str) -> PathBuf {
    journal::folder(from).join(format!("{id}.progress"))
}

/// The step that what is seen as `at` belongs to: all projects are one.
pub(super) fn step_of(at: &str) -> &str {
    at.split(':').next().unwrap_or(at)
}

impl Progress {
    /// Starts at the first step of `journal`.
    pub fn new(plan: &Plan, journal: &Journal) -> Progress {
        let own = journal.machine.as_ref();
        let first = own.and_then(|own| own.steps.first());
        let progress = Progress {
            at: first.map_or(COMPARE, String::as_str).to_owned(),
            file: progress_file(&plan.from, &journal.id),
            done: 0,
            all: plan.bytes(),
            over: false,
        };
        progress.write(true);
        progress
    }

    pub fn at(&mut self, at: &str) {
        if self.at != at {
            at.clone_into(&mut self.at);
            self.write(true);
        }
    }

    pub fn add(&mut self, bytes: u64) {
        self.done += bytes;
        self.write(true);
    }

    /// All of it arrived.
    pub fn over(mut self) {
        self.over = true;
    }

    fn write(&self, runs: bool) {
        let pid = runs.then(std::process::id);
        let said = json!({"pid": pid, "at": self.at, "done": self.done, "all": self.all});
        let _ = crate::shared::state::write_atomic(&self.file, said.to_string().as_bytes(), 0o600);
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        match self.over {
            true => _ = std::fs::remove_file(&self.file),
            false => self.write(false),
        }
    }
}

/// Puts into `row` how far `journal`'s copy is. `progress` is `{at, done, all}`, the last two in bytes, while
/// a process copies it, else null. `steps` are all of its steps in order, each `{step, state}`.
pub(super) fn into(row: &mut Value, from: &Side, journal: &Journal) {
    let read = crate::shared::state::read_json(&progress_file(from, &journal.id)).flatten();
    let runs = |p: &Value| p["pid"].as_f64().is_some_and(crate::shared::process::alive);
    let live = read.as_ref().is_some_and(runs);
    let own = journal.machine.as_ref();
    let steps = own.map(|own| own.steps.as_slice()).unwrap_or_default();
    let at = read.as_ref().and_then(|p| p["at"].as_str()).map(step_of);
    let at = at.and_then(|at| steps.iter().position(|step| step == at));
    let state = |index: usize| match at {
        _ if journal.state != State::Copying => "done",
        Some(at) if index < at => "done",
        Some(at) if index == at && live => "now",
        Some(at) if index == at => "stopped",
        _ => "todo",
    };
    let steps = steps.iter().enumerate();
    let steps: Value = steps
        .map(|(index, step)| json!({"step": step, "state": state(index)}))
        .collect();
    row["steps"] = steps;
    row["progress"] = read.filter(runs).map_or(
        Value::Null,
        |p| json!({"at": p["at"], "done": p["done"], "all": p["all"]}),
    );
}
