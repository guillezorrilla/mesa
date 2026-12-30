//! One local monitor per profile. Desktop and scheduler ticks share a deadline and a lock.
mod mock;

use crate::automations::scheduler;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::context;
use crate::shared::state::{Change, change_json, read_json, scheduler_now};
use mock::{Attempt, Example, Route};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
enum Action {
    Inspect,
    Configure {
        seconds: u32,
        retries: u8,
        route: Route,
        example: Example,
    },
    Resume,
    Pause,
    Tick,
    Run,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Monitor {
    seconds: u32,
    retries: u8,
    route: Route,
    example: Example,
    next_at: Option<i64>,
    missed: u64,
    requests: u64,
    unmatched: u64,
    history: Vec<Run>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Run {
    at: i64,
    route: Route,
    example: Example,
    retries: u8,
    attempts: Vec<Attempt>,
    passed: bool,
    notification: Option<Notice>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Notice {
    Failed,
    Recovered,
}

impl Monitor {
    fn decode(value: Option<&Value>) -> Result<Self, Failure> {
        let Some(value) = value else {
            return Ok(Self {
                seconds: 60,
                retries: 1,
                route: Route::Health,
                example: Example {
                    ok: true,
                    fail_first: 0,
                },
                next_at: None,
                missed: 0,
                requests: 0,
                unmatched: 0,
                history: vec![],
            });
        };
        let state = Self::deserialize(value)
            .map_err(|_| Failure::new("invalid_config", "Cannot read the local monitor."))?;
        state.validate()?;
        Ok(state)
    }

    fn validate(&self) -> Result<(), Failure> {
        if !(30..=86400).contains(&self.seconds) || self.retries > 2 || self.example.fail_first > 2
        {
            return Err(Failure::usage(
                "Use 30 to 86400 seconds, 0 to 2 retries and failFirst from 0 to 2.",
            ));
        }
        Ok(())
    }

    fn interval(&self) -> i64 {
        i64::from(self.seconds) * 1000
    }

    fn apply(&mut self, action: Action, now: i64) -> Result<Option<Notice>, Failure> {
        match action {
            Action::Configure {
                seconds,
                retries,
                route,
                example,
            } => {
                if self.next_at.is_some() && self.seconds != seconds {
                    self.next_at = Some(now + i64::from(seconds) * 1000);
                }
                self.seconds = seconds;
                self.retries = retries;
                self.route = route;
                self.example = example;
                self.validate()?;
                return Ok(None);
            }
            Action::Pause => {
                self.next_at = None;
                return Ok(None);
            }
            Action::Resume if self.next_at.is_none() => self.next_at = Some(now),
            Action::Resume | Action::Inspect => return Ok(None),
            Action::Run | Action::Tick => {}
        }
        let Some(due) = self.next_at else {
            return Ok(None);
        };
        if due <= now {
            // Consume only the latest due slot after sleep. Never replay the backlog.
            let late = now.saturating_sub(due);
            self.missed = self.missed.saturating_add((late / self.interval()) as u64);
            self.next_at = Some(now + self.interval() - late % self.interval());
        } else if !matches!(action, Action::Run) {
            return Ok(None);
        }
        let attempts = mock::run(self.route, self.example, self.retries);
        let passed = attempts.last().is_some_and(|a| a.passed);
        self.requests = self.requests.saturating_add(attempts.len() as u64);
        self.unmatched = self
            .unmatched
            .saturating_add(attempts.iter().filter(|a| a.unmatched()).count() as u64);
        let notification = match (self.history.first().is_none_or(|r| r.passed), passed) {
            (true, false) => Some(Notice::Failed),
            (false, true) => Some(Notice::Recovered),
            _ => None,
        };
        self.history.insert(
            0,
            Run {
                at: now,
                route: self.route,
                example: self.example,
                retries: self.retries,
                attempts,
                passed,
                notification,
            },
        );
        self.history.truncate(50);
        Ok(notification)
    }
}

fn file(call: &Call) -> PathBuf {
    PathBuf::from(context::path_of(call, "root")).join("api-monitor.json")
}

fn update(path: &Path, action: Action) -> Result<(Monitor, Option<Notice>), Failure> {
    let failed = || Failure::internal("Cannot access the local monitor. Try again.");
    if matches!(action, Action::Inspect) {
        let value = read_json(path).ok_or_else(failed)?;
        return Ok((Monitor::decode(value.as_ref())?, None));
    }
    change_json(path, |current| {
        let mut state = match Monitor::decode(current) {
            Ok(value) => value,
            Err(error) => return Change::Fail(error),
        };
        match state.apply(action, scheduler_now()) {
            Ok(notice) => Change::Next(json!(state), (state, notice)),
            Err(error) => Change::Fail(error),
        }
    })
    .ok_or_else(failed)?
}

// A failed monitor must not prevent unrelated automation rules running.
pub(crate) fn scheduled(call: &Call) {
    let path = file(call);
    if path.is_file()
        && crate::signin::may_work().is_ok()
        && let Err(error) = update(&path, Action::Tick)
    {
        eprintln!("API Studio: {}", error.message);
    }
}

pub(super) fn command(call: &Call, input: &str) -> Result<(Value, String), Failure> {
    let action = serde_json::from_str(input).map_err(|_| Failure::usage(
        "Pipe an action as JSON. Configure needs seconds, retries, route (/health or /missing) and example with boolean ok."
    ))?;
    // A damaged scheduler ledger must never prevent a person from pausing this monitor.
    let installed = scheduler::installed(call).ok();
    let (monitor, notice) = update(&file(call), action)?;
    let status = if monitor.next_at.is_some() {
        "active"
    } else {
        "paused"
    };
    let text = format!(
        "Local monitor {status}. {} requests, {} missed runs.",
        monitor.requests, monitor.missed
    );
    Ok((
        json!({"monitor":monitor,"notification":notice,"installed":installed}),
        text,
    ))
}
