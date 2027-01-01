//! `mesa automations tick` with the scheduler installed
//! (automations/service.ts `tick`, triggers.ts `observeRules`): the cron, file, state, pr and ticket rules
//! and the asks and waits of bots (bots/asks, bots/waits) observed into the run ledger, runs queued (pending when their guardrail asks), the worker
//! claimed, the runs it interrupts failed and their sessions stopped, waiting runs whose rule is
//! gone cancelled, the worker let go, and the notices delivered.

use std::collections::HashMap;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::monitor::checks;
use crate::automations::cron;
use crate::automations::triggers::changes;
use crate::automations::triggers::forges::Forge;
use crate::automations::triggers::project_read::{self, ProjectRead};
use crate::automations::triggers::trackers::Tracker;
use crate::bots::asks::look::Look;
use crate::cli::dispatch::Call;

pub(super) fn observation_key(rule: &Value) -> String {
    // The original daily check's identity keeps outstanding revisions across schedule edits.
    let mut normalized;
    let rule = if rule.get("changes").is_some() {
        normalized = rule.clone();
        normalized["changes"] = json!(changes::ORIGINAL);
        &normalized
    } else {
        rule
    };
    hex(Sha256::digest(crate::shared::formats::js_json::compact(rule).as_bytes()).as_slice())
}

/// `observeRules` over `ledger`, with the board's `rows` for state rules, the `forges` read for
/// pr rules and the `trackers` read for ticket rules: each rule that triggers, with its trigger;
/// `None` when unsure.
fn observe(
    call: &Call,
    ledger: &mut Map<String, Value>,
    rules: &[&Value],
    seen: Seen,
    now: i64,
) -> Option<Vec<(Value, Value)>> {
    // A recovery-only tick must not advance the clock or clear saved observations.
    if rules.is_empty() {
        return Some(Vec::new());
    }
    let (rows, forges, trackers, looks, monitors, waits_over) = seen;
    let at = crate::shared::state::iso(now);
    let observed_at = ledger
        .get("observedAt")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let registry = crate::projects::registry::registry(Path::new(
        &crate::profile::context::path_of(call, "registry"),
    ))?;
    // A paused or busy Home can still have Friday's check queued on Saturday.
    let today = crate::shared::local_time::day_number(now);
    if rules.iter().any(|rule| rule.get("monitor").is_some()) {
        for run in ledger.get_mut("runs")?.as_array_mut()? {
            if matches!(run["status"].as_str(), Some("pending" | "queued"))
                && run["rule"].get("monitor").is_some()
                && run["trigger"]["kind"] == "cron"
                && run["trigger"].get("excerpt").is_none()
                && let Some(due) = run["trigger"]["value"]
                    .as_str()
                    .and_then(crate::shared::formats::schema::iso_ms)
                && crate::shared::local_time::day_number(due)? < today?
            {
                run["status"] = json!("skipped");
                run["reason"] = json!("monitor check expired");
                run["endedAt"] = json!(at);
            }
        }
    }
    let paused = paused_bots(call, rules)?;
    let mut observed = Vec::new();
    for rule in rules {
        // Every ask of a paused bot waits: each is someone's own words.
        let waits = rule["run"] == "ask"
            && !["asked", "once"].contains(&rule["when"].as_str()?)
            && waits(ledger, rule);
        let paused = paused.iter().any(|name| rule["bot"] == name.as_str());
        // One run of a paused bot's rule waits; what happens meanwhile is seen once it is resumed.
        if waits && (paused || rule.get("monitor").is_some() && checks::method(rule) == "agent") {
            continue;
        }
        let key = observation_key(rule);
        match rule["when"].as_str()? {
            // A bot still to be asked for the last occurrence is asked once, not once for each.
            "cron" if waits && checks::method(rule) == "agent" => {}
            "cron" => {
                if let Some(occurrence) = due(rule, observed_at.as_deref(), now)? {
                    let value = crate::shared::state::iso(occurrence);
                    let mut trigger = json!({"kind": "cron", "at": at, "value": value});
                    if checks::method(rule) != "agent" {
                        let Some(batch) = monitors.get(rule["name"].as_str()?) else {
                            continue;
                        };
                        let new = match batch {
                            Some(batch) => {
                                checks::observe(ledger, rule, batch, &mut trigger, waits)?
                            }
                            None => !waits,
                        };
                        if paused || !new {
                            continue;
                        }
                    }
                    observed.push(((*rule).clone(), trigger));
                }
            }
            "file" => {
                // findProject: an unregistered project throws, which the original words.
                let project = registry.iter().find(|e| e["name"] == rule["project"])?;
                let value = match crate::projects::files::checked_file(
                    project["path"].as_str()?,
                    rule["file"].as_str()?,
                )? {
                    Ok(path) => hex(Sha256::digest(std::fs::read(path).ok()?).as_slice()),
                    Err(("not_found", _)) => "missing".to_owned(),
                    Err(_) => return None,
                };
                let observations = ledger.get_mut("observations")?.as_object_mut()?;
                if let Some(previous) = observations.insert(key, json!(value))
                    && previous != json!(value)
                    && (rule.get("monitor").is_none() || value != "missing")
                {
                    if rule.get("monitor").is_some()
                        && ledger["runs"].as_array()?.iter().any(|run| {
                            run["rule"] == **rule
                                && run["trigger"]["kind"] == "file"
                                && run["trigger"]["value"] == value
                        })
                    {
                        continue;
                    }
                    let trigger =
                        json!({"kind": "file", "at": at, "previous": previous, "value": value});
                    observed.push(((*rule).clone(), trigger));
                }
            }
            "state" => {
                let observations = ledger.get_mut("observations")?.as_object_mut()?;
                let mut triggers = state_triggers(observations, rule, &key, rows, &at)?;
                if paused {
                    keep_first(observations, &key, &mut triggers);
                }
                observed.extend(triggers.into_iter().map(|t| ((*rule).clone(), t)));
            }
            // A forge or tracker that did not read queues nothing and keeps the baseline as it was.
            "pr" => {
                let Some((_, pulls)) = project_read::of(forges, rule)? else {
                    continue;
                };
                if pulls.unread.contains_key(rule["pr"].as_str()?) {
                    continue;
                }
                let observations = ledger.get_mut("observations")?.as_object_mut()?;
                let mut triggers = crate::automations::triggers::pr::triggers(
                    observations,
                    rule,
                    &key,
                    &pulls.events,
                    &at,
                );
                if paused {
                    keep_first(observations, &key, &mut triggers);
                }
                observed.extend(triggers.into_iter().map(|t| ((*rule).clone(), t)));
            }
            "ticket" => {
                let listed = project_read::of(trackers, rule)?;
                let observations = ledger.get_mut("observations")?.as_object_mut()?;
                if let Some(schedule) = rule["changes"].as_str() {
                    if waits || !changes::advance(observations, &key, schedule, now) {
                        continue;
                    }
                    if let Some((_, views)) = listed {
                        let batch =
                            changes::batch(observations, &key, views, rule["view"].as_str(), &at);
                        observed.extend(batch.into_iter().map(|t| ((*rule).clone(), t)));
                    }
                    continue;
                }
                let Some((_, views)) = listed else { continue };
                let mut triggers = crate::automations::triggers::ticket::triggers(
                    observations,
                    rule,
                    &key,
                    views,
                    &at,
                );
                if paused {
                    keep_first(observations, &key, &mut triggers);
                }
                observed.extend(triggers.into_iter().map(|t| ((*rule).clone(), t)));
            }
            "asked" => {
                // A bot gone since the rules were read asks nothing.
                let Some(look) = looks
                    .iter()
                    .find(|l| l.bot["name"] == rule["bot"] && rule["project"] == *l.project)
                else {
                    continue;
                };
                let (views, pulls) = (
                    project_read::of(trackers, rule)?,
                    project_read::of(forges, rule)?,
                );
                let observations = ledger.get_mut("observations")?.as_object_mut()?;
                let asks =
                    crate::bots::asks::trigger::triggers(observations, look, views, pulls, now);
                observed.extend(asks.into_iter().map(|t| ((*rule).clone(), t)));
            }
            // Each is over once: a run of it, whatever became of that, is its last.
            "once" => {
                let over = waits_over.iter().find(|(name, _)| rule["name"] == *name);
                let ran = |run: &Value| run["rule"]["name"] == rule["name"];
                if let Some((_, trigger)) = over
                    && !ledger["runs"].as_array()?.iter().any(ran)
                {
                    observed.push(((*rule).clone(), trigger.clone()));
                }
            }
            _ => return None,
        }
    }
    // Each event rule's forge or tracker as this tick found it, for `automations status`.
    keep_states(ledger, "forges", forges);
    keep_states(ledger, "trackers", trackers);
    if observed_at.is_none_or(|o| at > o) {
        ledger.insert("observedAt".into(), json!(at));
    }
    Some(observed)
}

fn due(rule: &Value, observed: Option<&str>, now: i64) -> Option<Option<i64>> {
    let after = match observed {
        Some(at) => crate::shared::formats::schema::iso_ms(at)?,
        None => now - 60_000,
    };
    let occurrence = cron::due(rule["cron"].as_str()?, after, now)?;
    if rule.get("monitor").is_some()
        && let Some(at) = occurrence
        && crate::shared::local_time::day_number(at)? != crate::shared::local_time::day_number(now)?
    {
        return Some(None);
    }
    Some(occurrence)
}

/// The paused bots, read only when a rule asks one.
fn paused_bots(call: &Call, rules: &[&Value]) -> Option<Vec<String>> {
    if !rules.iter().any(|r| r["run"] == "ask") {
        return Some(Vec::new());
    }
    let bots = crate::bots::store::list(call).ok()?;
    let paused = bots.iter().filter(|b| crate::bots::store::is_paused(b));
    Some(
        paused
            .filter_map(|b| b["name"].as_str().map(str::to_owned))
            .collect(),
    )
}

/// The first of `triggers` kept, and the others as if they had not been seen, so that a later
/// tick finds them.
fn keep_first(observations: &mut Map<String, Value>, key: &str, triggers: &mut Vec<Value>) {
    for later in triggers.drain(1.min(triggers.len())..) {
        let text = |k: &str| later[k].as_str().unwrap_or_default();
        if later["kind"] == "state" {
            let seen = format!("{key}:{}", text("session"));
            observations.insert(seen, later["previous"].clone());
        } else {
            observations.shift_remove(&format!("{key}:{}", text("value")));
        }
    }
}

/// Whether a run of `rule` waits already.
fn waits(ledger: &Map<String, Value>, rule: &Value) -> bool {
    let mut runs = ledger["runs"].as_array().into_iter().flatten();
    runs.any(|run| {
        (run["status"] == "queued" || run["status"] == "pending")
            && run["rule"]["name"] == rule["name"]
    })
}

/// What a tick saw before it observes: the board's rows, the forges, the trackers, what was read for
/// each bot that can be asked, the monitors' readings, and the bots' waits that are over.
type Seen<'a> = (
    &'a [Value],
    &'a [Forge],
    &'a [Tracker],
    &'a [Look],
    &'a HashMap<String, Option<checks::Batch>>,
    &'a [(String, Value)],
);

/// The ledger's `key`: each project's state, or no key when there is none.
fn keep_states<T>(ledger: &mut Map<String, Value>, key: &str, reads: &[ProjectRead<T>]) {
    let states: Map<String, Value> = reads
        .iter()
        .map(|r| (r.project.clone(), r.state.clone()))
        .collect();
    if states.is_empty() {
        ledger.shift_remove(key);
    } else {
        ledger.insert(key.into(), Value::Object(states));
    }
}

/// The state branch of `observeRules`: each managed, non-terminal session of the rule's project
/// observed under `<key>:<id>`, and a trigger for each that changed into the rule's state.
fn state_triggers(
    observations: &mut Map<String, Value>,
    rule: &Value,
    key: &str,
    rows: &[Value],
    at: &str,
) -> Option<Vec<Value>> {
    let mut triggers = Vec::new();
    for row in rows.iter().filter(|r| {
        r["managed"] == true && r["project"] == rule["project"] && r["agent"] != "terminal"
    }) {
        let value = row["lastState"]["state"].clone();
        let previous = observations.insert(format!("{key}:{}", row["id"].as_str()?), value.clone());
        if let Some(previous) = previous
            && previous != value
            && value == rule["state"]
        {
            let mut trigger = json!({"kind": "state", "at": at, "session": row["id"], "previous": previous, "value": value});
            for k in ["confidence", "source"] {
                if let Some(v) = row["lastState"].get(k) {
                    trigger[k] = v.clone();
                }
            }
            if let Some(decision) = row
                .get("decision")
                .filter(|d| crate::shared::formats::js_json::truthy(d))
            {
                trigger["decision"] = decision.clone();
            }
            triggers.push(trigger);
        }
    }
    Some(triggers)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) fn busy(ledger: &Map<String, Value>) -> bool {
    ledger
        .get("worker")
        .and_then(|w| w["pid"].as_f64())
        .is_some_and(crate::shared::process::alive)
}

/// The tick's claim: the observed runs queued, then the worker claimed unless a live one holds it.
/// The runs the claim interrupts (those running), or `Some(None)` when busy; `None` when unsure.
fn claim(
    call: &Call,
    ledger: &mut Map<String, Value>,
    enabled: &[&Value],
    seen: Seen,
    now: i64,
    token: &str,
) -> Option<Option<Vec<Value>>> {
    for (rule, trigger) in observe(call, ledger, enabled, seen, now)? {
        let status = if rule["guardrail"] == "ask" {
            "pending"
        } else {
            "queued"
        };
        let id = crate::receipts::write::ulid(crate::shared::state::now_ms())?;
        let mut run = json!({"id": id, "rule": rule, "trigger": trigger, "status": status, "approved": false});
        if run["trigger"]["refused"] == true {
            let reason = crate::bots::asks::notice::reason(rule["bot"].as_str()?, &run["trigger"]);
            crate::bots::asks::notice::replace(ledger, &rule, &run["trigger"]);
            run["status"] = json!("skipped");
            run["endedAt"] = run["trigger"]["at"].clone();
            run["reason"] = json!(reason);
        } else if let Some(since) =
            crate::bots::asks::brake::held(ledger["runs"].as_array()?, &rule, &run["trigger"])
        {
            run["status"] = json!("pending");
            run["trigger"]["held"] = since;
            run["reason"] = json!(crate::bots::asks::brake::reason(rule["bot"].as_str()?));
        }
        ledger.get_mut("runs")?.as_array_mut()?.push(run);
    }
    take_worker(ledger, token)
}

/// Claim the profile dispatcher, returning the runs that need recovery.
pub(super) fn take_worker(
    ledger: &mut Map<String, Value>,
    token: &str,
) -> Option<Option<Vec<Value>>> {
    if busy(ledger) {
        return Some(None);
    }
    let interrupted = ledger["runs"]
        .as_array()?
        .iter()
        .filter(|r| r["status"] == "running")
        .map(|r| r["id"].clone())
        .collect();
    ledger.insert(
        "worker".into(),
        json!({"token": token, "pid": std::process::id()}),
    );
    Some(Some(interrupted))
}

/// Cancel stale work. A manual run can start with its schedule off, but it still
/// needs the exact definition that was confirmed, just like a scheduled run.
fn settle(ledger: &mut Map<String, Value>, rules: &[Value], held: &[Value]) -> Option<bool> {
    let at = crate::shared::state::iso(crate::shared::state::now_ms());
    let mut queued = false;
    for run in ledger.get_mut("runs")?.as_array_mut()?.iter_mut() {
        if run["status"] != "queued" && run["status"] != "pending" {
            continue;
        }
        if held.contains(&run["rule"]) {
            continue;
        }
        if (run["rule"]["enabled"] == true || run["trigger"]["kind"] == "manual")
            && rules.iter().any(|rule| {
                // A wait keeps its run when its bot is renamed or moved meanwhile.
                *rule == run["rule"]
                    || rule["when"] == "once" && rule["name"] == run["rule"]["name"]
            })
        {
            queued |= run["status"] == "queued";
            continue;
        }
        let run = run.as_object_mut()?;
        run.insert("status".into(), json!("cancelled"));
        run.insert("endedAt".into(), json!(at));
        run.insert("reason".into(), json!("rule removed, disabled or changed"));
    }
    Some(queued)
}

/// The sessions of the `interrupted` runs that are not over, which the tick stops (with force)
/// before it fails their runs; `None` when a stop is the original's, before anything is written.
pub(super) fn to_stop(call: &Call, interrupted: &[Value]) -> Option<Vec<Value>> {
    if interrupted.is_empty() {
        return Some(Vec::new());
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let mut stops = Vec::new();
    for r in crate::sessions::record::store::readable(dir)? {
        let run = r.get("automation").map(|a| &a["run"]);
        if run.is_some_and(|run| interrupted.contains(run))
            && !crate::sessions::start::open::is_over(&r)
        {
            let r = Value::Object(r);
            crate::sessions::end::stop::stoppable(call, &r).ok()?;
            stops.push(r);
        }
    }
    Some(stops)
}

/// Stop sessions owned by the interrupted runs. An interrupted action is never replayed.
pub(super) fn recover(
    call: &Call,
    file: &Path,
    interrupted: &[Value],
    stops: &[Value],
) -> Result<(), crate::cli::output::Failure> {
    if interrupted.is_empty() {
        return Ok(());
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    for r in stops {
        crate::sessions::end::stop::stop_live(call, Path::new(&dir), r, true)?;
    }
    crate::automations::scheduler::update(file, |ledger| {
        let at = crate::shared::state::now_iso();
        let runs = ledger.get_mut("runs").and_then(Value::as_array_mut);
        for run in runs.into_iter().flatten() {
            if interrupted.contains(&run["id"]) && run["status"] == "running" {
                run["status"] = json!("failed");
                run["reason"] = json!("scheduler interrupted; action was not replayed");
                run["endedAt"] = json!(at);
            }
        }
    })
}

/// Record the action outcome for both scheduled and manual runs.
pub(super) fn finish(
    l: &mut Map<String, Value>,
    id: &Value,
    outcome: Result<Value, (&'static str, String)>,
) -> Option<Value> {
    let ended = crate::shared::state::now_iso();

    // updateRun: a run gone from the ledger is not found.
    let r = l["runs"]
        .as_array_mut()?
        .iter_mut()
        .find(|r| r["id"] == *id)?;
    match outcome {
        Ok(result) => {
            r.as_object_mut()?.shift_remove("reason");
            r["status"] = json!("done");
            r["endedAt"] = json!(ended);
            r["result"] = result;
        }
        Err((status, reason)) => {
            r["status"] = json!(status);
            r["reason"] = json!(reason);
            match status {
                "failed" | "skipped" => r["endedAt"] = json!(ended),
                "queued" => {
                    r.as_object_mut()?.shift_remove("startedAt");
                }
                _ => {}
            }
        }
    }
    Some(r.clone())
}

/// The tick for the profile's `rules` with its scheduler installed; `None` when the original
/// would act (an action, a stop or a notice this port does not take), before anything is written.
pub fn answer(call: &Call, rules: &[Value], held: &[Value], bots: &[Value]) -> Option<ExitCode> {
    match tick(call, rules, held, bots) {
        Ok(Some(code)) | Err(code) => Some(code),
        Ok(None) => None,
    }
}

/// `tick` (automations/service.ts): the answer, `Ok(None)` for the original's, or the error.
fn tick(
    call: &Call,
    rules: &[Value],
    held: &[Value],
    bot_records: &[Value],
) -> Result<Option<ExitCode>, ExitCode> {
    let json = call.json;
    let file = crate::profile::context::path_of(call, "automationState");
    let file = Path::new(&file);
    let lost = || crate::automations::scheduler::refusal(file).answer(json);
    let mut before = crate::automations::scheduler::run_ledger(file)
        .ok_or_else(|| crate::automations::scheduler::refusal(file).answer(json))?;
    let inert = || {
        let data = json!({"inert": true, "runs": []});
        crate::cli::output::say_data(json, &data, "inert: true\nruns: []")
    };
    if before["installed"] != true {
        return Ok(Some(inert()));
    }
    crate::audit::sending::sink::tick(call);
    crate::api::automation::scheduled(call);
    let unfinished = || {
        before["runs"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|r| matches!(r["status"].as_str(), Some("running" | "queued" | "pending")))
    };
    if !rules.iter().any(|r| r["enabled"] == true) && !unfinished() {
        return Ok(Some(inert()));
    }
    // Nobody has to look for what an advisor left waiting to reach the person.
    crate::bots::advisor::overdue::pass_on(call);
    // A bot's rules see nothing while the company has bots off.
    let bots = !crate::profile::managed::rules::off("bots.enabled");
    let enabled = rules.iter().filter(|r| r["enabled"] == true);
    let now = crate::shared::state::scheduler_now();
    let mut enabled: Vec<&Value> = enabled
        .filter(|r| bots || r["bot"].is_null())
        .filter(|rule| {
            rule["changes"].as_str().is_none_or(|schedule| {
                !waits(&before, rule)
                    && changes::due(
                        &before["observations"][observation_key(rule)],
                        schedule,
                        now,
                    )
            })
        })
        .collect();
    let internal = |what: &str| crate::cli::output::fail(json, "internal", what);
    let token = crate::receipts::write::ulid(now).ok_or_else(|| internal("Invalid time value"))?;
    // Until somebody signs in nothing is observed, queued or started; the notices go on.
    if let Err(refused) = crate::signin::may_work() {
        crate::notifications::deliver::deliver(call);
        let data = json!({"inert": true, "runs": [], "reason": refused.message});
        let text = format!("inert: true\nruns: []\n{}", refused.message);
        return Ok(Some(crate::cli::output::say_data(json, &data, &text)));
    }
    // The board's rows, looked at before the claim as the original does.
    let rows = if enabled.iter().any(|r| r["when"] == "state") {
        match crate::sessions::board::list::empty(call) {
            Some(()) => Vec::new(),
            None => match crate::sessions::board::look::rows(call, "board") {
                Some(Ok(rows)) => rows,
                Some(Err(failed)) => return Err(failed.print(json)),
                None => return Err(internal("the board does not read")),
            },
        }
    } else {
        Vec::new()
    };
    let unobserved = || internal("the automation rules could not be observed");
    // The pr rules' forges, read once: the trial and the claim see the same pull requests.
    let forges =
        crate::automations::triggers::forges::forges(call, &enabled).ok_or_else(unobserved)?;
    // The ticket rules' trackers, read once as the forges are.
    let trackers = crate::automations::triggers::trackers::trackers(call, &enabled);
    let seen = before["observations"].as_object().ok_or_else(lost)?;
    let looks = crate::bots::asks::look::looks(call, seen, &enabled, &trackers, now)
        .ok_or_else(unobserved)?;
    let mut monitors = HashMap::new();
    let profile = crate::profile::context::current(call);
    for rule in enabled.iter().filter(|r| checks::method(r) != "agent") {
        if due(rule, before.get("observedAt").and_then(Value::as_str), now)
            .ok_or_else(unobserved)?
            .is_some()
            && let Some(bot) = bot_records.iter().find(|b| b["name"] == rule["bot"])
            && !crate::bots::store::is_paused(bot)
        {
            monitors.insert(
                rule["name"].as_str().ok_or_else(unobserved)?.to_owned(),
                // Past its budget nothing is read, so that a change is still new once it can act.
                (!crate::bots::usage::over_budget(call, bot).unwrap_or(false))
                    .then(|| checks::read(&profile, bot, rule, now)),
            );
        }
    }
    // Keep unrelated readings and generated rules when a monitor changes during a slow read.
    let mut rules = std::borrow::Cow::Borrowed(rules);
    if !monitors.is_empty() {
        let path = crate::profile::context::path_of(call, "automations");
        let current = super::rules::rules(Path::new(&path)).map_err(|e| e.answer(json))?;
        let valid = |rule: &Value| checks::method(rule) == "agent" || current.contains(rule);
        if rules.iter().any(|r| !valid(r)) {
            enabled.retain(|r| valid(r));
            rules.to_mut().retain(valid);
        }
    }
    let rules = rules.as_ref();
    let waits_over = crate::bots::waits::due::due(&enabled, bot_records, &before, now);
    let seen = (
        rows.as_slice(),
        forges.as_slice(),
        trackers.as_slice(),
        looks.as_slice(),
        &monitors,
        waits_over.as_slice(),
    );
    // Settled on the ledger as read before anything is written: the claim and what follows it.
    let trial = claim(call, &mut before, &enabled, seen, now, &token).ok_or_else(unobserved)?;
    let interrupted = trial.clone().unwrap_or_default();
    // The runs the loop would run, each one this port runs.
    let queued = trial.is_some() && settle(&mut before.clone(), rules, held).ok_or_else(lost)?;
    let Some(stops) = to_stop(call, &interrupted) else {
        return Ok(None);
    };
    // A ledger shared/formats/yaml.rs cannot write (a character past U+FFFF) is the original's, found before the
    // notices are sent; a failed run's notice says no more than the ledger does.
    crate::shared::formats::yaml::write(&Value::Object(before.clone()), None);
    // The notices as `notifications deliver` sends them (a busy tick sends none): before the
    // claim when it fails no run, after the failures otherwise.
    let notification = match &trial {
        None => Value::Null,
        Some(i) if i.is_empty() && !queued => match crate::notifications::deliver::deliver(call) {
            Some(sent) => sent,
            None => return Ok(None),
        },
        Some(_) => Value::Null,
    };
    // Under the ledger's lock: None for another tick's claim between the trial and here (the
    // original's), else the claim or the error.
    let taken =
        crate::shared::state::locked(file, || -> Option<Result<Option<Vec<Value>>, ExitCode>> {
            let Some(mut ledger) = crate::automations::scheduler::run_ledger(file) else {
                return Some(Err(lost()));
            };
            if ledger["installed"] != true {
                // Uninstalled meanwhile: core's claim says busy.
                return Some(Ok(None));
            }
            let Some(claimed) = claim(call, &mut ledger, &enabled, seen, now, &token) else {
                return Some(Err(unobserved()));
            };
            if claimed.as_ref().is_some_and(|c| *c != interrupted)
                || claimed.is_some() && settle(&mut ledger.clone(), rules, held) != Some(queued)
            {
                return None;
            }
            if crate::automations::scheduler::save(file, &ledger).is_none() {
                return Some(Err(lost()));
            }
            Some(Ok(claimed))
        });
    let claimed = match taken {
        None => {
            let lock = std::path::PathBuf::from(format!("{}.lock", file.display()));
            let failure =
                crate::shared::state::locked_by("the automation run ledger", &lock, "automations");
            return Err(failure.answer(json));
        }
        Some(None) => return Ok(None),
        Some(Some(claimed)) => claimed?,
    };
    let release = || {
        crate::automations::scheduler::update_runs(file, |ledger| {
            if ledger.get("worker").is_some_and(|w| w["token"] == token) {
                ledger.shift_remove("worker");
            }
        })
        .ok_or_else(lost)
    };
    // A worker that came up meanwhile: busy, with the notices already sent.
    let data = if claimed.is_some() {
        if let Err(failure) = recover(call, file, &interrupted, &stops) {
            release()?;
            return Ok(Some(failure.answer(json)));
        }
        let mut completed = Vec::new();
        // Runs put back to wait this tick (a busy session on their branch): tried next tick.
        let mut waiting: Vec<Value> = Vec::new();
        loop {
            let at = crate::shared::state::now_iso();
            let next = crate::automations::scheduler::update_runs(file, |l| -> Option<Value> {
                if l["installed"] != true || !l.get("worker").is_some_and(|w| w["token"] == token) {
                    return None;
                }
                settle(l, rules, held)?;
                let next = l["runs"].as_array_mut()?.iter_mut().find(|r| {
                    r["status"] == "queued"
                        && !waiting.contains(&r["id"])
                        && !held.contains(&r["rule"])
                })?;
                next["status"] = json!("running");
                next["startedAt"] = json!(at);
                Some(next.clone())
            })
            .ok_or_else(lost)?;
            let Some(run) = next else { break };
            let Some(outcome) = crate::automations::action::automation(call, &run) else {
                // Nothing was done: the run goes back to the queue for the original, which this
                // tick then is. shortcut: runs this tick finished before are not in its answer.
                crate::automations::scheduler::update_runs(file, |l| {
                    let found = l["runs"]
                        .as_array_mut()
                        .and_then(|runs| runs.iter_mut().find(|r| r["id"] == run["id"]))
                        .and_then(Value::as_object_mut);
                    if let Some(r) = found {
                        r.insert("status".into(), json!("queued"));
                        r.shift_remove("startedAt");
                    }
                })
                .ok_or_else(lost)?;
                release()?;
                return Ok(None);
            };
            let changed = crate::automations::scheduler::update_runs(file, |l| {
                finish(l, &run["id"], outcome)
            })
            .ok_or_else(lost)?;
            let Some(changed) = changed else {
                release()?;
                let message = format!(
                    "no automation run {}",
                    run["id"].as_str().unwrap_or_default()
                );
                return Err(crate::cli::output::fail(json, "not_found", &message));
            };
            if changed["status"] == "queued" {
                waiting.push(changed["id"].clone());
            }
            completed.push(changed);
        }
        release()?;
        let notification = if interrupted.is_empty() && !queued {
            notification
        } else {
            // shortcut: an Inbox the port does not read here is found only after the stops and
            // the failures are written; the original, run then, claims again and finds nothing
            // left to do, so it answers as this tick would.
            match crate::notifications::deliver::deliver(call) {
                Some(sent) => sent,
                None => return Ok(None),
            }
        };
        json!({"inert": false, "runs": completed, "notification": notification})
    } else {
        json!({"busy": true, "runs": []})
    };
    let text = match json {
        true => String::new(),
        false => crate::shared::formats::yaml::write(&data, None),
    };
    Ok(Some(crate::cli::output::say_data(
        json,
        &data,
        text.trim_end(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticket_timing_does_not_change_the_revision_key() {
        let rule = json!({"when":"ticket","changes":"0 9 * * *"});
        let mut edited = rule.clone();
        edited["changes"] = json!("0 12 * * 3");
        assert_eq!(observation_key(&rule), observation_key(&edited));
        assert_ne!(
            observation_key(&rule),
            observation_key(&json!({"when":"ticket"}))
        );
    }

    #[test]
    fn a_session_turning_to_the_rules_state_triggers_once() {
        let rule = json!({"project": "p", "state": "idle"});
        let row = |id: &str, state: &str, agent: &str| json!({"id": id, "managed": true, "project": "p", "agent": agent, "lastState": {"state": state, "confidence": 0.7, "source": "hook"}});
        let mut seen = Map::new();
        let first = [
            row("a", "working", "claude"),
            row("t", "working", "terminal"),
        ];
        assert_eq!(
            state_triggers(&mut seen, &rule, "k", &first, "T"),
            Some(vec![])
        );
        assert_eq!(
            seen,
            json!({"k:a": "working"})
                .as_object()
                .cloned()
                .unwrap_or_default()
        );
        let then = [row("a", "idle", "claude")];
        let fired = state_triggers(&mut seen, &rule, "k", &then, "T").unwrap_or_default();
        assert_eq!(
            fired,
            vec![
                json!({"kind": "state", "at": "T", "session": "a", "previous": "working", "value": "idle", "confidence": 0.7, "source": "hook"})
            ]
        );
        assert_eq!(
            state_triggers(&mut seen, &rule, "k", &then, "T"),
            Some(vec![])
        );
    }

    #[test]
    fn a_paused_bots_later_events_are_seen_again() {
        let mut seen = Map::new();
        for key in ["k", "k:c1", "k:c2"] {
            seen.insert(key.into(), json!("pr"));
        }
        let pr = |id: &str| json!({"kind": "pr", "value": id});
        let mut triggers = vec![pr("c1"), pr("c2")];
        keep_first(&mut seen, "k", &mut triggers);
        assert_eq!(triggers, [pr("c1")]);
        assert!(seen.contains_key("k:c1") && !seen.contains_key("k:c2"));
        keep_first(&mut seen, "k", &mut Vec::new());
    }
}
