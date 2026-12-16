//! What a bot's wakes cost: the tokens the usage ledger has for the turn a run of its rules
//! started, and what that comes to in a week.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::automations::cron;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::schema::iso_ms;

const WEEK_MS: i64 = 7 * 86_400_000;

/// The usage ledger's rows and the automation runs, read once.
pub(crate) struct Costs {
    rows: Vec<Value>,
    runs: Vec<Value>,
    events: PathBuf,
}

fn at(value: &Value) -> Option<i64> {
    iso_ms(value.as_str()?)
}

impl Costs {
    pub fn load(call: &Call) -> Result<Costs, Failure> {
        // Another reader of the ledger may have written it meanwhile: read once more then.
        let listed = crate::usage::service::list(call, None)
            .or_else(|| crate::usage::service::list(call, None))
            .ok_or_else(|| Failure::internal("the usage ledger does not read"))?;
        let file = crate::profile::context::path_of(call, "automationState");
        let ledger = crate::automations::scheduler::ledger(std::path::Path::new(&file))?;
        Ok(Costs {
            rows: listed.rows,
            runs: ledger["runs"].as_array().cloned().unwrap_or_default(),
            events: crate::profile::context::path_of(call, "events").into(),
        })
    }

    /// The usage rows of `sessions` from `since` on.
    pub fn rows_of(&self, sessions: &[&str], since: i64) -> Vec<&Value> {
        let own = |r: &&Value| {
            r["session"]
                .as_str()
                .is_some_and(|id| sessions.contains(&id))
        };
        let rows = self.rows.iter().filter(own);
        rows.filter(|r| at(&r["at"]).is_some_and(|at| at >= since))
            .collect()
    }

    /// When each prompt reached session `id`, oldest first.
    pub fn prompts(&self, id: &str) -> Vec<i64> {
        let events = crate::hooks::events::read(&self.events, id).unwrap_or_default();
        events
            .iter()
            .filter(|e| e["event"] == "UserPromptSubmit" && crate::hooks::events::parent(e))
            .filter_map(|e| at(&e["at"]))
            .collect()
    }

    /// The usage rows of the turn `run` started in its bot's Home: to the next prompt after its own.
    fn wake(&self, run: &Value) -> Vec<&Value> {
        let (Some(session), Some(from)) =
            (run["result"]["session"].as_str(), at(&run["startedAt"]))
        else {
            return Vec::new();
        };
        let until = self
            .prompts(session)
            .into_iter()
            .filter(|p| *p >= from)
            .nth(1);
        let within = |at: i64| at >= from && until.is_none_or(|until| at < until);
        let rows = self.rows.iter().filter(|r| r["session"] == session);
        rows.filter(|r| at(&r["at"]).is_some_and(within)).collect()
    }

    /// What `rule` of a bot comes to in a week, from its last wake, or its bot's when it had none:
    /// null while neither has one with known usage.
    pub fn a_week(&self, rule: &Value) -> Value {
        let done = |r: &&Value| r["status"] == "done" && r["rule"]["bot"] == rule["bot"];
        let newest = || self.runs.iter().rev().filter(done);
        let own = newest().filter(|r| r["rule"]["name"] == rule["name"]);
        let wakes = own.chain(newest()).map(|run| self.wake(run));
        let Some(wake) = wakes.into_iter().find(|rows| !rows.is_empty()) else {
            return Value::Null;
        };
        let times = match rule["cron"].as_str() {
            Some(expression) => cron::a_week(expression).unwrap_or_default(),
            // An event rule: as often as it ran in the last 7 days.
            None => {
                let since = crate::shared::state::now_ms() - WEEK_MS;
                let recent = |r: &&Value| at(&r["startedAt"]).is_some_and(|at| at >= since);
                let own = newest().filter(|r| r["rule"]["name"] == rule["name"]);
                own.filter(recent).count() as f64
            }
        };
        let totals = crate::usage::service::totals(&wake, &[]);
        let tokens = ["input", "output", "cacheRead", "cacheWrite"]
            .iter()
            .filter_map(|key| totals[key].as_f64())
            .sum::<f64>();
        let cost = totals["estimatedCostUsd"].as_f64().map(|usd| usd * times);
        json!({
            "wakes": crate::shared::js_json::number((times * 100.0).round() / 100.0),
            "tokens": (tokens * times).round() as i64,
            "estimatedCostUsd": cost.map(crate::shared::js_json::number),
        })
    }
}

/// A week's cost in words.
pub(crate) fn words(week: &Value) -> String {
    let Some(tokens) = week["tokens"].as_i64() else {
        return "what it costs is unknown until it has run once".to_owned();
    };
    let wakes = crate::shared::js_json::number_text(week["wakes"].as_f64().unwrap_or_default());
    let usd = match week["estimatedCostUsd"].as_f64() {
        Some(usd) if usd > 0.0 && usd < 0.01 => "under $0.01 a week".to_owned(),
        Some(usd) => format!("about {} a week", crate::shared::js_json::usd(usd, Some(2))),
        None => "its price is unknown".to_owned(),
    };
    format!("{usd}: {tokens} tokens over {wakes} wakes, going by the last one")
}
