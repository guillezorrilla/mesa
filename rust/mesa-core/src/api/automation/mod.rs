//! One local monitor per profile. Desktop and scheduler ticks share a deadline and a lock.
mod flow;
mod mock;
mod steps;
mod webhook;
mod wire;

use crate::agents::ask::Named;
use crate::automations::scheduler;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::context;
use crate::shared::state::{Change, Lock, change_json, read_json, scheduler_now};
use flow::{Flow, Run};
use mock::{Example, Route};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use steps::Reply;

/// The most runs kept, and what a monitor saved before the setting keeps.
fn most() -> u8 {
    50
}

fn day() -> u16 {
    24
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Action {
    Monitor(Control),
    Manual(Manual),
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Manual {
    Capture {
        run_id: String,
        #[serde(default = "day")]
        keep_hours: u16,
    },
    Replay {
        id: String,
    },
    Clear {
        id: String,
    },
    Diagnose {
        id: String,
        approved: bool,
        agent: String,
        run_id: String,
    },
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Control {
    Inspect,
    Configure {
        seconds: u32,
        retries: u8,
        route: Route,
        example: Example,
        #[serde(default)]
        flow: Flow,
        #[serde(default)]
        examples: Vec<Reply>,
        #[serde(default = "most")]
        keep_runs: u8,
    },
    Forget,
    Resume {
        run_id: Option<String>,
    },
    Pause,
    Tick {
        run_id: Option<String>,
    },
    Run {
        run_id: Option<String>,
    },
}

/// The checks sleep or a stopped runner passed over, and when the first was due.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Gap {
    runs: u64,
    from: i64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Monitor {
    seconds: u32,
    retries: u8,
    route: Route,
    example: Example,
    #[serde(default)]
    flow: Flow,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    examples: Vec<Reply>,
    #[serde(default = "most")]
    keep_runs: u8,
    next_at: Option<i64>,
    missed: u64,
    /// What no run has reported yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gap: Option<Gap>,
    requests: u64,
    unmatched: u64,
    last_completed_passed: Option<bool>,
    transition_at: Option<i64>,
    history: Vec<Run>,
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
                flow: Flow::default(),
                examples: vec![],
                keep_runs: most(),
                next_at: None,
                missed: 0,
                gap: None,
                requests: 0,
                unmatched: 0,
                last_completed_passed: None,
                transition_at: None,
                history: vec![],
            });
        };
        let mut state = Self::deserialize(value)
            .map_err(|_| Failure::new("invalid_config", "Cannot read the local monitor."))?;
        state.validate()?;
        state.restore_outcomes();
        Ok(state)
    }

    fn validate(&self) -> Result<(), Failure> {
        if !(30..=86400).contains(&self.seconds) || self.retries > 2 || self.example.fail_first > 2
        {
            return Err(Failure::usage(
                "Use 30 to 86400 seconds, 0 to 2 retries and failFirst from 0 to 2.",
            ));
        }
        if !(1..=most()).contains(&self.keep_runs) {
            return Err(Failure::usage("Keep from 1 to 50 runs."));
        }
        if self.flow.dead_end() {
            return Err(Failure::usage(
                "Add a flow call before branching to the calls.",
            ));
        }
        steps::validate(&self.examples, &self.flow.steps)
    }

    fn interval(&self) -> i64 {
        i64::from(self.seconds) * 1000
    }

    /// Count deadlines strictly before a schedule change or the slot being executed.
    fn count_missed(&mut self, before: i64) {
        let Some(due) = self.next_at else { return };
        let runs = (before.saturating_sub(due).max(0) as u64).div_ceil(self.interval() as u64);
        if runs == 0 {
            return;
        }
        self.missed = self.missed.saturating_add(runs);
        let gap = self.gap.get_or_insert(Gap { runs: 0, from: due });
        gap.runs = gap.runs.saturating_add(runs);
    }

    fn apply(
        &mut self,
        action: Control,
        now: i64,
        running: Option<&Named>,
    ) -> Result<Option<Notice>, Failure> {
        match action {
            Control::Configure {
                seconds,
                retries,
                route,
                example,
                flow,
                mut examples,
                keep_runs,
            } => {
                for example in &mut examples {
                    example.sanitize();
                }
                if self.next_at.is_some() && self.seconds != seconds {
                    self.count_missed(now);
                    self.next_at = Some(now + i64::from(seconds) * 1000);
                }
                self.seconds = seconds;
                self.retries = retries;
                self.route = route;
                self.example = example;
                self.flow = flow;
                self.examples = examples;
                self.keep_runs = keep_runs;
                self.validate()?;
                self.history.truncate(usize::from(keep_runs));
                return Ok(None);
            }
            Control::Pause => {
                self.count_missed(now);
                self.next_at = None;
                return Ok(None);
            }
            // The counters and the last known health stay, so forgetting never repeats a notice.
            Control::Forget => {
                self.history.clear();
                return Ok(None);
            }
            Control::Resume { .. } if self.next_at.is_none() => self.next_at = Some(now),
            Control::Resume { .. } | Control::Inspect => return Ok(None),
            Control::Run { .. } | Control::Tick { .. } => {}
        }
        let Some(due) = self.next_at else {
            return Ok(None);
        };
        if due <= now {
            // Consume only the latest due slot after sleep. Never replay the backlog.
            let slot = now - now.saturating_sub(due) % self.interval();
            self.count_missed(slot);
            self.next_at = Some(slot + self.interval());
        } else if !matches!(action, Control::Run { .. }) {
            return Ok(None);
        }
        self.execute(now, running)
    }
}

fn file(call: &Call) -> PathBuf {
    PathBuf::from(context::path_of(call, "root")).join("api-monitor.json")
}

fn hook(call: &Call) -> PathBuf {
    file(call).with_file_name("api-webhook.json")
}

fn update(
    call: &Call,
    path: &Path,
    action: Control,
    running: Option<&Named>,
) -> Result<(Monitor, Option<Notice>), Failure> {
    let failed = || Failure::internal("Cannot access the local monitor. Try again.");
    if matches!(action, Control::Inspect) {
        let value = read_json(path).ok_or_else(failed)?;
        return Ok((Monitor::decode(value.as_ref())?, None));
    }
    let (mut state, transition) = change_json(path, |current| {
        let mut state = match Monitor::decode(current) {
            Ok(value) => value,
            Err(error) => return Change::Fail(error),
        };
        match state.apply(action, scheduler_now(), running) {
            Ok(transition) => Change::Next(json!(state), (state, transition)),
            Err(error) => Change::Fail(error),
        }
    })
    .ok_or_else(failed)??;
    // Persist the run first. An unavailable Inbox must not cause a retry of the check.
    let notice =
        transition.and_then(|notice| record_notice(call, path, state.history.first_mut()?, notice));
    Ok((state, notice))
}

fn record_notice(call: &Call, path: &Path, run: &mut Run, notice: Notice) -> Option<Notice> {
    let id = run.id.clone()?;
    let title = match notice {
        Notice::Failed => "Local API monitor failed",
        Notice::Recovered => "Local API monitor recovered",
    };
    // Deliver under the lock Pause takes. Once it has paused, nothing more is sent.
    amend(path, &id, |latest, at| {
        latest.next_at?;
        crate::notifications::inbox::monitor_notice(call, &id, title)?;
        latest.history[at].notification = Some(notice);
        Some(())
    })?
    .then_some(())?;
    run.notification = Some(notice);
    Some(notice)
}

/// Change one kept run, found again under the lock as a tick may have moved it.
fn amend(
    path: &Path,
    id: &str,
    change: impl FnOnce(&mut Monitor, usize) -> Option<()>,
) -> Option<bool> {
    change_json(path, |current| {
        let Ok(mut latest) = Monitor::decode(current) else {
            return Change::Fail(());
        };
        let found = latest
            .history
            .iter()
            .position(|r| r.id.as_deref() == Some(id));
        let Some(at) = found else {
            return Change::Next(json!(latest), false);
        };
        match change(&mut latest, at) {
            Some(()) => Change::Next(json!(latest), true),
            None => Change::Fail(()),
        }
    })?
    .ok()
}

// A failed monitor must not prevent unrelated automation rules running.
pub(crate) fn scheduled(call: &Call) {
    webhook::prune(&hook(call));
    let path = file(call);
    if path.is_file()
        && crate::signin::may_work().is_ok()
        && let Err(error) = update(call, &path, Control::Tick { run_id: None }, None)
    {
        eprintln!("API Studio: {}", error.message);
    }
}

pub(super) fn command(call: &Call, input: &str) -> Result<(Value, String), Failure> {
    let action: Action = serde_json::from_str(input).map_err(|_| Failure::usage(
        "Pipe a valid local automation action as JSON. Use a loopback mock route and boolean ok."
    ))?;
    // A damaged scheduler ledger must never prevent a person from pausing this monitor.
    let installed = scheduler::installed(call).ok();
    let path = file(call);
    let hook = hook(call);
    webhook::prune(&hook);
    let begin = |id: &str| super::runner::begin(call, id);
    let mut result = json!({});
    let (monitor, notice) = match action {
        Action::Monitor(control) => {
            let running = match &control {
                Control::Resume { run_id } | Control::Run { run_id } | Control::Tick { run_id } => {
                    run_id.as_deref().map(begin).transpose()?
                }
                _ => None,
            };
            if matches!(control, Control::Pause) {
                // A scheduled run holds the file until it ends. Wait it out, for up to 30 seconds.
                drop(Lock::wait_file(&path, 6000));
            }
            update(call, &path, control, running.as_ref())?
        }
        Action::Manual(other) => {
            let (monitor, _) = update(call, &path, Control::Inspect, None)?;
            match other {
                Manual::Capture { run_id, keep_hours } => {
                    result["capture"] =
                        json!(webhook::capture(&hook, &begin(&run_id)?, keep_hours)?)
                }
                Manual::Replay { id } => {
                    result["replay"] = json!(webhook::consume(&hook, &id, true)?)
                }
                Manual::Clear { id } => {
                    webhook::consume(&hook, &id, false)?;
                }
                Manual::Diagnose {
                    id,
                    approved,
                    agent,
                    run_id,
                } => {
                    let said = monitor.diagnose(call, &id, approved, &agent, &begin(&run_id)?)?;
                    result["diagnosis"] = json!(said);
                    result["diagnosis"]["id"] = json!(id);
                    if !matches!(said.output.as_str(), "cancelled" | "unavailable") {
                        let retained = amend(&path, &id, |latest, at| {
                            latest.history[at].diagnosis = Some(said);
                            Some(())
                        })
                        .ok_or_else(|| {
                            Failure::internal("Cannot save the diagnosis. Try again.")
                        })?;
                        result["diagnosis"]["retained"] = json!(retained);
                    }
                }
            }
            update(call, &path, Control::Inspect, None)?
        }
    };
    let status = if monitor.next_at.is_some() {
        "active"
    } else {
        "paused"
    };
    let text = format!(
        "Local monitor {status}. {} requests, {} missed runs.",
        monitor.requests, monitor.missed
    );
    result["monitor"] = json!(monitor);
    result["notification"] = json!(notice);
    result["installed"] = json!(installed);
    result["webhook"] = webhook::inspect(&hook).unwrap_or_else(|_| json!({"state":"unavailable"}));
    Ok((result, text))
}
