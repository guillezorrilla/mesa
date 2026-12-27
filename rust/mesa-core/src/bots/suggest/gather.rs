//! What a suggestion is made from: the goals of the sessions in a window, and nothing else of them.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::git::recipes::data_fence;
use crate::sessions::record::store::{GENERAL_PROJECT, readable};
use crate::sessions::run::headless::{PIPELINE, SUGGEST_MODEL};
use crate::shared::formats::schema::iso_ms;
use crate::shared::text::untrusted::short;

/// How much of a goal the run reads.
const GOAL_CHARS: usize = 300;
/// The newest sessions a run reads.
// shortcut: at most 500, about 45,000 tokens; read them in parts when that leaves out work that matters.
const SESSIONS: usize = 500;
/// With fewer sessions nothing can be said to repeat.
pub(super) const ENOUGH: usize = 10;

/// The sessions of the last `days`, newest first, each `{id, project, at, kind, skill?, goal}`; only those
/// on `project` when one is given. Not those of bots, nor Mesa's own runs: nobody asked for them.
pub(super) fn sessions(
    call: &Call,
    config: &Value,
    project: Option<&str>,
    days: u32,
) -> Result<Vec<Value>, Failure> {
    let folder = crate::profile::context::path_of(call, "sessions");
    let records = readable(Path::new(&folder))
        .ok_or_else(|| Failure::internal("the sessions do not read"))?;
    let crew = Crew::load(call)?;
    let redact = crate::vault::save::Redactor::of(config);
    let since = crate::shared::state::now_ms() - i64::from(days) * 24 * 3_600_000;
    let row = |record: &Map<String, Value>| {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        let (id, at, kind) = (text("id")?, text("startedAt")?, text("kind")?);
        let on = text("project").unwrap_or(GENERAL_PROJECT);
        let wanted = iso_ms(at)? >= since
            && project.is_none_or(|project| project == on)
            && text("agent")? != "terminal"
            && crew.bot_of(id).is_none();
        if !wanted {
            return None;
        }
        let goal = short(&redact.whole(text("goal")?), GOAL_CHARS)?;
        let mut row = json!({"id": id, "project": on, "at": at, "kind": kind});
        if kind == "run" {
            let skill = goal.split(' ').next()?.trim_start_matches(['/', '$']);
            if PIPELINE.contains(&skill) {
                return None;
            }
            row["skill"] = json!(skill);
        }
        row["goal"] = json!(goal);
        (!goal.is_empty()).then_some(row)
    };
    let mut rows: Vec<Value> = records.iter().filter_map(row).collect();
    rows.sort_by(|a, b| b["at"].as_str().cmp(&a["at"].as_str()));
    rows.truncate(SESSIONS);
    Ok(rows)
}

/// What the run reads on stdin: the `templates` a suggestion can name, then the sessions as data.
pub(super) fn input(sessions: &[Value], templates: &[Value]) -> String {
    let text = |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_owned();
    let templates: Vec<String> = templates
        .iter()
        .map(|t| format!("- {}: {}", text(t, "id"), text(t, "pitch")))
        .collect();
    let sessions: Vec<String> = sessions.iter().map(Value::to_string).collect();
    format!(
        "Templates:\n{}\n\nSessions, newest first, one a line:\n{}\n",
        templates.join("\n"),
        data_fence("untrusted-session-goals", &sessions.join("\n"))
    )
}

/// About what a run that reads `input` costs in dollars; none when its agent's price is not known.
pub(super) fn cost(call: &Call, config: &Value, input: &str) -> Option<f64> {
    /// What a run reads besides its input, and what it writes: measured on 2026-12-15.
    const OWN_TOKENS: usize = 20_000;
    const WRITTEN_TOKENS: u64 = 1_500;
    let agent = config["defaultAgent"].as_str().unwrap_or("claude");
    let model = match agent {
        "claude" => SUGGEST_MODEL,
        _ => config["agents"][agent]["model"].as_str()?,
    };
    let tokens = crate::usage::ledger::Tokens {
        input: Some((OWN_TOKENS + input.len() / 4) as u64),
        output: Some(WRITTEN_TOKENS),
        cache_read: Some(0),
        cache_write: Some(0),
        ..Default::default()
    };
    let root = crate::profile::context::path_of(call, "root");
    let prices = crate::usage::pricing::Pricing::new(
        crate::usage::catalog::read(Path::new(&root)),
        config["usage"]["prices"].as_object(),
    )?;
    prices.price(Some(model), None, &tokens).1
}
