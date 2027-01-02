//! The notices the Inbox reads out of other state each time (notifications/inbox-items.ts): Doctor's
//! findings, releases, automation runs, what bots and Slack ask, and open gates.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::notifications::hook_notice::hash20;
use crate::notifications::muted::{FAILED, NEEDS_YOU};
use crate::shared::state::read_json;

/// The notice `item` as one of the bot named `bot` that `tells` one of muted.rs's kinds, which reads
/// both; none for a rule of no bot.
pub(crate) fn of_bot(mut item: Value, bot: &Value, tells: &str) -> Value {
    if bot.is_string() {
        item["bot"] = bot.clone();
        item["tells"] = json!(tells);
    }
    item
}

/// A notice of an automation or a bot, on no session, which opens `opens`: the Inbox or Automations.
pub(crate) fn automation_item(
    at: &Value,
    title: String,
    detail: Value,
    fingerprint: String,
    opens: &str,
) -> Value {
    json!({
        "session": "",
        "at": at,
        "kind": "automation",
        "title": title,
        "detail": detail,
        "fingerprint": fingerprint,
        "target": {"kind": opens},
    })
}

/// As much of `text` as a notice's title shows.
pub(crate) fn title(text: &str) -> String {
    text.chars().take(200).collect()
}

/// `doctorItem` in inbox-items.ts.
pub(super) fn doctor_item(f: &Value) -> Option<Value> {
    let (name, status) = (f["name"].as_str()?, f["status"].as_str()?);
    let fix = f["fix"].as_str().filter(|s| !s.is_empty());
    let mut item = json!({
        "session": "",
        "at": f["at"],
        "kind": "doctor",
        "title": if fix.is_some() { name.to_owned() } else { format!("Doctor: {name}") },
    });
    if let Some(detail) = f["detail"].as_str().filter(|s| !s.is_empty()) {
        item["detail"] = json!(detail);
    }
    if let Some(fix) = fix {
        item["fix"] = json!(fix);
    }
    item["fingerprint"] = match f["fingerprint"].as_str() {
        Some(fingerprint) => json!(fingerprint),
        None => json!(hash20(&format!("{name}:{status}"))),
    };
    item["target"] = json!({"kind": "doctor"});
    Some(item)
}

/// `releaseItem`: a version's What's new notice.
pub(super) fn release_item(r: &Value) -> Option<Value> {
    let version = r["version"].as_str()?;
    Some(json!({
        "session": "",
        "at": r["at"],
        "kind": "release",
        "title": format!("What's new in v{version}"),
        "fingerprint": format!("release:{version}"),
        "target": {"kind": "release", "version": version},
    }))
}

/// `failureItems` in inbox-items.ts: one notice per failed run among the latest 500 failures.
fn failure_items(runs: &[Value]) -> Option<Vec<Value>> {
    let failed: Vec<&Value> = runs.iter().filter(|r| r["status"] == "failed").collect();
    failed[failed.len().saturating_sub(500)..]
        .iter()
        .map(|run| {
            let at = match run.get("endedAt") {
                Some(at) => at.clone(),
                None => run["trigger"]["at"].clone(),
            };
            let detail = run
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("Review the failed run in Automations.");
            let item = automation_item(
                &at,
                format!("Automation failed: {}", run["rule"]["name"].as_str()?),
                detail.into(),
                format!("automation:{}", run["id"].as_str()?),
                "automations",
            );
            Some(of_bot(item, &run["rule"]["bot"], FAILED))
        })
        .collect()
}

/// One notice per run of a bot's rule that waits for the person's yes, for as long as it waits.
fn approval_items(runs: &[Value]) -> Vec<Value> {
    // A held ask has the notice of its ticket or pull request (bots/asks/brake.rs).
    let asks = |r: &&Value| {
        r["status"] == "pending" && r["rule"]["run"] == "ask" && !crate::bots::asks::brake::waits(r)
    };
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    runs.iter()
        .filter(asks)
        .map(|run| {
            let rule = &run["rule"];
            let item = automation_item(
                &run["trigger"]["at"],
                format!(
                    "{} asks before it runs {}",
                    text(&rule["bot"]),
                    text(&rule["name"])
                ),
                "Approve or cancel it in Automations.".into(),
                format!("approve:{}", text(&run["id"])),
                "automations",
            );
            of_bot(item, &rule["bot"], NEEDS_YOU)
        })
        .collect()
}

/// One notice each time a bot's scheduled work stops at its weekly budget: at the first run skipped
/// since the last that ran.
fn budget_items(runs: &[Value]) -> Vec<Value> {
    let mut stopped: Vec<&str> = Vec::new();
    let mut items = Vec::new();
    let scheduled = |r: &&Value| {
        r["rule"].get("preset").is_some()
            || r["rule"]["bot"].is_string() && r["trigger"]["kind"] == "cron"
    };
    for run in runs.iter().filter(scheduled) {
        let bot = run["rule"]["bot"].as_str().unwrap_or_default();
        if run["status"] == "done" {
            stopped.retain(|b| *b != bot);
        }
        if run["status"] != "skipped"
            || run["reason"] != crate::bots::goals::wake::BUDGET
            || stopped.contains(&bot)
        {
            continue;
        }
        stopped.push(bot);
        let item = automation_item(
            &run["trigger"]["at"],
            format!("{bot} has spent its weekly budget"),
            "Its Heartbeat, check-ins, monitors and other scheduled rules stop until its last 7 days cost less. It still answers you, and its pull request and ticket rules still run.".into(),
            format!("budget:{}", run["id"].as_str().unwrap_or_default()),
            "automations",
        );
        items.push(of_bot(item, &run["rule"]["bot"], NEEDS_YOU));
    }
    items
}

/// inbox.ts `projected`: the failed runs the run ledger holds, the runs of bots' rules that wait
/// for a yes, the budgets they reached, what the checks of `records` told, the asks of those who may not ask a bot, the asks
/// held as too many, the bots' open proposals, what their advisors pass on, those who may not ask
/// from Slack, then the open gates of tasks.json.
pub(super) fn projected(call: &Call, records: &[Value]) -> Option<Vec<Value>> {
    let path = |key: &str| PathBuf::from(crate::profile::context::path_of(call, key));
    let ledger = crate::automations::scheduler::run_ledger(&path("automationState"))?;
    let runs = ledger["runs"].as_array()?;
    let mut items = failure_items(runs)?;
    items.extend(approval_items(runs));
    items.extend(budget_items(runs));
    items.extend(crate::bots::checks::notice::items(records));
    items.extend(crate::bots::asks::notice::items(runs));
    items.extend(crate::bots::asks::brake::items(runs));
    items.extend(crate::bots::proposals::notice::items(call));
    items.extend(crate::bots::advisor::review::notice::items(call));
    items.extend(crate::slack::notice::items(call));
    items.extend(gate_items(read_json(&path("tasks"))?.as_ref())?);
    Some(items)
}

/// `gatesService.open` then `gateItems`: one notice per open gate on a live task.
fn gate_items(file: Option<&Value>) -> Option<Vec<Value>> {
    let (tasks, gates) = crate::tasks::file::valid(file)?;
    Some(
        gates
            .iter()
            .filter_map(|g| {
                // `new Map(tasks)`: the last task of an id is the one found.
                let task = tasks.iter().rev().find(|t| t["id"] == g["task"])?;
                if g.get("resolvedAt").is_some() || !crate::tasks::file::is_live(task) {
                    return None;
                }
                let coordinator = task["coordinator"].as_str().filter(|c| !c.is_empty());
                let question = g["question"].as_str()?;
                let target = match coordinator {
                    Some(id) => json!({"kind": "session", "id": id}),
                    None => json!({"kind": "inbox"}),
                };
                Some(json!({
                    "session": coordinator.unwrap_or(""),
                    "at": g["at"],
                    "kind": "gate",
                    "title": title(question),
                    "gate": {"id": g["id"], "options": g["options"], "question": question},
                    "fingerprint": format!("gate:{}", g["id"].as_str()?),
                    "target": target,
                }))
            })
            .collect(),
    )
}
