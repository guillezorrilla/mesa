//! Map the final mock response to a branch. Only explicit approval can start a diagnosis.
use super::mock::{self, Attempt, Endpoint, Example, Exchange, Route};
use super::steps::{self, Step, Taken};
use super::{Gap, Monitor, Notice};
use crate::agents::ask::{self, Named};
use crate::cli::{dispatch::Call, output::Failure};
use crate::shared::state::new_uuid;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Map {
    Ok,
    Retried,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Branch {
    Pass,
    Fail,
    Verify,
    Steps,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Flow {
    endpoint: Endpoint,
    map: Map,
    on_true: Branch,
    on_false: Branch,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) steps: Vec<Step>,
}

impl Flow {
    /// Whether a branch leads to the calls and there are none.
    pub(super) fn dead_end(&self) -> bool {
        self.steps.is_empty() && [self.on_true, self.on_false].contains(&Branch::Steps)
    }
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            endpoint: Endpoint::Health,
            map: Map::Ok,
            on_true: Branch::Pass,
            on_false: Branch::Fail,
            steps: vec![],
        }
    }
}

/// An approved question with exactly what the agent read and said.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Diagnosis {
    agent: String,
    input: Value,
    pub(super) output: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Run {
    pub(super) id: Option<String>,
    at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gap: Option<Gap>,
    route: Route,
    example: Example,
    retries: u8,
    #[serde(default)]
    flow: Flow,
    attempts: Vec<Attempt>,
    mapped: Option<bool>,
    branch: Option<Branch>,
    verification: Option<Attempt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    steps: Vec<Taken>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) diagnosis: Option<Diagnosis>,
    #[serde(default)]
    cancelled: bool,
    passed: bool,
    transition: Option<Notice>,
    pub(super) notification: Option<Notice>,
}

impl Monitor {
    pub(super) fn restore_outcomes(&mut self) {
        // Older monitors only kept health in history, and treated every transition
        // as a notification without checking whether the Inbox recorded it.
        if self.last_completed_passed.is_none() {
            self.last_completed_passed =
                self.history.iter().find(|r| !r.cancelled).map(|r| r.passed);
        }
        for run in &mut self.history {
            if run.transition.is_none() {
                run.transition = run.notification.take();
            }
            if run.transition.is_some() {
                self.transition_at.get_or_insert(run.at);
            }
            for step in &mut run.steps {
                step.check_example_path();
            }
        }
    }

    pub(super) fn execute(
        &mut self,
        now: i64,
        running: Option<&Named>,
    ) -> Result<Option<Notice>, Failure> {
        let id = new_uuid()?;
        let stopped = || running.is_some_and(Named::cancelled);
        let mut attempts = Vec::new();
        for n in 0..=self.retries {
            if stopped() {
                break;
            }
            let check = Exchange::Check {
                route: self.route,
                endpoint: self.flow.endpoint,
                ok: self.example.ok && n >= self.example.fail_first,
            };
            let attempt = mock::send(check, running);
            let stop = attempt.passed || attempt.unmatched();
            attempts.push(attempt);
            if stop {
                break;
            }
        }
        // A missing response or unmatched request cannot take a passing branch.
        let mapped = attempts
            .last()
            .filter(|a| !a.unmatched())
            .and_then(|a| a.ok)
            .map(|ok| match self.flow.map {
                Map::Ok => ok,
                Map::Retried => attempts.len() > 1,
            });
        let branch = mapped.filter(|_| !stopped()).map(|value| {
            if value {
                self.flow.on_true
            } else {
                self.flow.on_false
            }
        });
        let verification = match (branch, mapped) {
            (Some(Branch::Verify), Some(value)) if !stopped() => {
                Some(mock::send(Exchange::Verify(value), running))
            }
            _ => None,
        };
        let (steps, reached) = match (branch, mapped) {
            (Some(Branch::Steps), Some(value)) => {
                steps::run(&self.flow.steps, &self.examples, value.to_string(), running)
            }
            _ => (vec![], false),
        };
        let cancelled = stopped();
        let passed = !cancelled
            && (reached
                || matches!(branch, Some(Branch::Pass))
                || verification.as_ref().is_some_and(|a| a.passed));
        self.requests = self
            .requests
            .saturating_add(attempts.len() as u64 + u64::from(verification.is_some()))
            .saturating_add(steps.iter().filter(|s| s.sent()).count() as u64);
        self.unmatched = self
            .unmatched
            .saturating_add(attempts.iter().filter(|a| a.unmatched()).count() as u64)
            .saturating_add(steps.iter().filter(|s| s.unmatched).count() as u64);
        let transition = if cancelled {
            None
        } else {
            let healthy = self.last_completed_passed.replace(passed).unwrap_or(true);
            match (healthy, passed) {
                (true, false) => Some(Notice::Failed),
                (false, true) => Some(Notice::Recovered),
                _ => None,
            }
        };
        if transition.is_some() {
            self.transition_at = Some(now);
        }
        self.history.insert(
            0,
            Run {
                id: Some(id),
                at: now,
                gap: self.gap.take(),
                route: self.route,
                example: self.example,
                retries: self.retries,
                flow: self.flow.clone(),
                attempts,
                mapped,
                branch,
                verification,
                steps,
                diagnosis: None,
                cancelled,
                passed,
                transition,
                notification: None,
            },
        );
        self.history.truncate(usize::from(self.keep_runs));
        Ok(transition)
    }

    pub(super) fn diagnose(
        &self,
        call: &Call,
        id: &str,
        approved: bool,
        agent: &str,
        running: &Named,
    ) -> Result<Diagnosis, Failure> {
        let run = self
            .history
            .iter()
            .find(|r| r.id.as_deref() == Some(id) && !r.cancelled && !r.passed)
            .filter(|_| approved)
            .ok_or_else(|| Failure::usage("Approve diagnosis of a retained failed run."))?;
        let mut input = json!({
            "statuses": run.attempts.iter().map(|a| a.status).collect::<Vec<_>>(),
            "mapped": run.mapped, "branch": run.branch,
            "verification":run.verification.as_ref().map(|a| a.status),
        });
        if !run.steps.is_empty() {
            input["steps"] = run
                .steps
                .iter()
                .map(|s| json!({"status": s.status, "unmatched": s.unmatched, "branch": s.branch}))
                .collect();
        }
        let prompt = format!(
            "This local mock flow failed. Choose the first thing to check. Reply with exactly one word: route, example, mapping, transport. {input}"
        );
        if !crate::agents::command::supports(agent, "headless") {
            return Err(Failure::usage("Choose a supported diagnosis agent."));
        }
        // Only typed statuses, booleans and branch enums enter this short question.
        let reply = ask::ask_cheap_until(call, agent, &prompt, 30, &|| running.cancelled());
        let output = match reply.as_deref().map(str::trim) {
            _ if running.cancelled() => "cancelled",
            Ok(word @ ("route" | "example" | "mapping" | "transport")) => word,
            _ => "unavailable",
        };
        Ok(Diagnosis {
            agent: agent.into(),
            input,
            output: output.into(),
        })
    }
}
