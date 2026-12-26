//! `mesa discover adopt` (sessions/start/discovery-adopt.ts `adoptDiscovered`, the service's
//! `adoptDiscovered` and `adoptDiscoveredEach`): each project folder registered unless it is, then
//! its recent native conversations adopted record-only, and with `--live` its running sessions
//! reopened in Mesa windows, over one scan (sessions/native/discover.rs); `--ids` adopts those of one folder.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, usage_error};
use crate::sessions::start::adopt::Adopt;

/// `DISCOVERY_DAYS`.
const DAYS: u64 = 30;
const DAY_MS: i64 = 86_400_000;

/// A conversation or running session to adopt: its agent, id, folder, and name (`None` when not
/// read, `Some(None)` when it has none).
struct Found {
    agent: &'static str,
    id: String,
    cwd: String,
    name: Option<Option<String>>,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let ids: Option<Vec<&str>> = call
        .values
        .value("ids")
        .map(|ids| ids.split(',').filter(|i| !i.is_empty()).collect());
    let more = call.rest("more");
    if ids.is_some() && !more.is_empty() {
        return Some(usage_error(json, "--ids takes one path"));
    }
    if ids.is_some() && call.values.given("days") {
        let message = "--ids adopts those conversations without a scan: drop --days";
        return Some(usage_error(json, message));
    }
    let days = match call.values.value("days") {
        None => DAYS,
        Some(flag) => match crate::sessions::record::lookups::whole(flag) {
            Some(days) => days,
            None => {
                let message = format!("--days must be a whole number, not {flag}");
                return Some(usage_error(json, &message));
            }
        },
    };
    let config = match crate::profile::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let ctx = crate::sessions::start::launch::Ctx::new(call, config)?;
    let given: Vec<&str> = std::iter::once(call.one("path")?)
        .chain(more.iter().map(String::as_str))
        .collect();
    let mut folders = Vec::new();
    for path in &given {
        let path = crate::sessions::record::opened::absolute(path)?;
        let real = std::fs::metadata(&path)
            .ok()
            .filter(|m| m.is_dir())
            .and_then(|_| std::fs::canonicalize(&path).ok());
        let Some(real) = real else {
            return Some(fail(json, "not_found", &format!("{path} is not a folder")));
        };
        folders.push(real.to_str()?.to_owned());
    }
    let home = ctx.home.clone();
    let now = crate::shared::state::now_ms();
    let scan = match &ids {
        Some(_) => None,
        None => {
            if !(1..=365).contains(&days) {
                let message = format!("days must be a whole number from 1 to 365, not {days}");
                return Some(usage_error(json, &message));
            }
            Some(crate::sessions::native::discover::scan(
                call,
                &home,
                now,
                now - days as i64 * DAY_MS,
                days,
                usize::MAX,
            )?)
        }
    };
    let listed = crate::sessions::native::discover::listing(&home, now)?;
    let running: HashSet<&str> = listed
        .iter()
        .filter(|l| !l.stopped)
        .map(|l| l.id.as_str())
        .collect();
    let live_flag = call.values.given("live");
    let registry_file = crate::profile::context::path(call, "registry")?;
    let mut items = Vec::new();
    for path in &folders {
        let mut failed: Vec<Value> = Vec::new();
        let of_folder = |rows: &Value| -> Vec<Found> {
            rows.as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["project"] == path.as_str())
                .filter_map(|r| {
                    let agent = if r["agent"] == "codex" {
                        "codex"
                    } else {
                        "claude"
                    };
                    Some(Found {
                        agent,
                        id: r["id"].as_str()?.to_owned(),
                        cwd: r["cwd"].as_str()?.to_owned(),
                        name: Some(r["name"].as_str().map(str::to_owned)),
                    })
                })
                .collect()
        };
        let live: Vec<Found> = match (&scan, live_flag) {
            (_, false) => Vec::new(),
            (Some(scan), true) => of_folder(&scan["live"]),
            (None, true) => {
                let held = held(call, &ctx)?;
                listed
                    .iter()
                    .filter(|l| !l.stopped && !held.contains(&l.id))
                    .filter(|l| {
                        crate::projects::folder::folder(&home, &l.cwd).as_deref()
                            == Some(path.as_str())
                    })
                    .map(|l| Found {
                        agent: l.agent,
                        id: l.id.clone(),
                        cwd: l.cwd.clone(),
                        name: None,
                    })
                    .collect()
            }
        };
        let reopened: HashSet<String> = live.iter().map(|f| f.id.clone()).collect();
        let conversations = match (&scan, &ids) {
            (Some(scan), _) => of_folder(&scan["conversations"]),
            (None, ids) => {
                let mut found = Vec::new();
                for id in ids.iter().flatten() {
                    // A running session is only reopened (`live`), never recorded as past.
                    if reopened.contains(*id) {
                        continue;
                    }
                    if running.contains(id) && !live_flag {
                        let reason = format!("{id} is running: pass --live to reopen it");
                        failed.push(json!({"agentSessionId": id, "reason": reason}));
                        continue;
                    }
                    match crate::sessions::start::adopt::conversation(&home, id)? {
                        None => {
                            let reason = format!(
                                "{id} is not a Claude Code or Codex conversation on this machine"
                            );
                            failed.push(json!({"agentSessionId": id, "reason": reason}));
                        }
                        Some((_, cwd))
                            if crate::projects::folder::folder(&home, &cwd).as_deref()
                                != Some(path.as_str()) =>
                        {
                            let reason = format!("{id} ran in {cwd}, outside {path}");
                            failed.push(json!({"agentSessionId": id, "reason": reason}));
                        }
                        Some((agent, cwd)) => found.push(Found {
                            agent,
                            id: (*id).to_owned(),
                            cwd,
                            name: None,
                        }),
                    }
                }
                found
            }
        };
        // adoptInto: the folder registered unless it is, then what was found adopted.
        let before = crate::projects::registry::registry(Path::new(&registry_file))?;
        let known = before
            .iter()
            .find(|e| e["path"] == path.as_str())
            .and_then(|e| e["name"].as_str())
            .map(str::to_owned);
        let project = match &known {
            Some(name) => name.clone(),
            None => match crate::projects::register::register_at(
                Path::new(&registry_file),
                path,
                true,
                None,
            ) {
                Ok((project, _)) => project["name"].as_str()?.to_owned(),
                Err(failure) => return Some(failure.answer(json)),
            },
        };
        let registry = crate::projects::registry::registry(Path::new(&registry_file))?;
        let mut warnings: Vec<String> = Vec::new();
        let mut adopt =
            |rows: Vec<Found>, resume: bool, failed: &mut Vec<Value>| -> Option<Vec<Value>> {
                let mut done = Vec::new();
                for Found {
                    agent,
                    id,
                    cwd,
                    name,
                } in rows
                {
                    let into = crate::sessions::start::adopt::project_of(&cwd, &registry)
                        .unwrap_or(&project)
                        .to_owned();
                    let asked = Adopt {
                        id: &id,
                        project: Some(&into),
                        name,
                        no_resume: !resume,
                        ran: Some((agent, cwd)),
                    };
                    match crate::sessions::start::adopt::adopt_session(call, &ctx, asked) {
                        Ok((record, placed, warning)) => {
                            let mut row =
                                json!({"id": record["id"], "agentSessionId": id, "agent": agent});
                            if let Some(name) = record
                                .get("name")
                                .and_then(Value::as_str)
                                .filter(|n| !n.is_empty())
                            {
                                row["name"] = json!(name);
                            }
                            if placed != project {
                                row["project"] = json!(placed);
                            }
                            done.push(row);
                            if resume
                                && let Some(w) = warning
                                && !warnings.contains(&w)
                            {
                                warnings.push(w);
                            }
                        }
                        Err(failure) => {
                            failed.push(json!({"agentSessionId": id, "reason": failure.message}))
                        }
                    }
                }
                Some(done)
            };
        let adopted = adopt(conversations, false, &mut failed)?;
        let reopened = adopt(live, true, &mut failed)?;
        let mut item = json!({
            "project": project,
            "registered": known.is_none(),
            "adopted": adopted,
            "reopened": reopened,
            "failed": failed,
        });
        if let Some(warning) = warnings.into_iter().reduce(|a, b| format!("{a}; {b}")) {
            item["warning"] = json!(warning);
        }
        items.push(item);
    }
    let failed = items
        .iter()
        .any(|i| i["failed"].as_array().is_some_and(|f| !f.is_empty()));
    let text = items
        .iter()
        .map(adoption_text)
        .collect::<Vec<_>>()
        .join("\n");
    // The action's own warning: each folder's, once (joinWarnings over a Set), or the one's.
    let (data, warning) = if given.len() > 1 {
        let mut warnings: Vec<&str> = Vec::new();
        for w in items.iter().filter_map(|i| i["warning"].as_str()) {
            if !warnings.contains(&w) {
                warnings.push(w);
            }
        }
        let warning = (!warnings.is_empty()).then(|| warnings.join("; "));
        (json!({"items": items}), warning)
    } else {
        let data = items.into_iter().next()?;
        let warning = data["warning"].as_str().map(str::to_owned);
        (data, warning)
    };
    let (receipt, unkept) = receipt(call, &ctx, &given, days, ids.as_deref(), &data)?;
    let warning = crate::sessions::start::launch::join_warnings(warning, unkept);
    let code = crate::receipts::write::recorded(json, data, &text, (receipt, warning));
    // bulkExit: 2 when any item failed.
    Some(if failed { ExitCode::from(2) } else { code })
}

/// The service's `record` of an adoption (kind guardrail): kept only when its first reopened
/// session launched with its checks off (`reopenedLaunch`); its `{id, path}` or null, and the
/// warning when it could not be written.
fn receipt(
    call: &Call,
    ctx: &crate::sessions::start::launch::Ctx,
    given: &[&str],
    days: u64,
    ids: Option<&[&str]>,
    data: &Value,
) -> Option<(Value, Option<String>)> {
    let items: Vec<&Value> = match data["items"].as_array() {
        Some(items) => items.iter().collect(),
        None => vec![data],
    };
    let first = items
        .iter()
        .flat_map(|i| i["reopened"].as_array().into_iter().flatten())
        .find_map(|r| r["id"].as_str());
    let Some(first) = first else {
        return Some((Value::Null, None));
    };
    let record = crate::sessions::record::store::find(Path::new(&ctx.sessions), first)?.ok()??;
    let guard = crate::sessions::start::receipt::launch_guardrail(&ctx.config["agents"], &record);
    if guard.is_empty() {
        return Some((Value::Null, None));
    }
    // adoptionOutputs: the ids adopted and reopened.
    let outputs_of = |i: &Value| {
        let ids = |k: &str| -> Value {
            i[k].as_array()
                .into_iter()
                .flatten()
                .map(|a| a["id"].clone())
                .collect()
        };
        json!({"registered": i["registered"], "adopted": ids("adopted"), "reopened": ids("reopened"), "failed": i["failed"]})
    };
    let count: usize = items
        .iter()
        .map(|i| {
            ["adopted", "reopened"]
                .map(|k| i[k].as_array().map_or(0, Vec::len))
                .iter()
                .sum::<usize>()
        })
        .sum();
    let projects: Vec<&str> = items.iter().filter_map(|i| i["project"].as_str()).collect();
    let live = call.values.given("live").then_some(true);
    let paths: Vec<String> = given
        .iter()
        .map(|p| crate::sessions::record::opened::absolute(p))
        .collect::<Option<_>>()?;
    let (inputs, mut outputs, project) = if data["items"].is_array() {
        let mut inputs = json!({"paths": paths, "days": days});
        if let Some(live) = live {
            inputs["live"] = json!(live);
        }
        let outputs = json!({"items": items.iter().map(|i| outputs_of(i)).collect::<Vec<_>>()});
        (inputs, outputs, None)
    } else {
        let mut inputs = json!({"days": days});
        if let Some(live) = live {
            inputs["live"] = json!(live);
        }
        if let Some(ids) = ids {
            inputs["ids"] = json!(ids);
        }
        inputs["path"] = json!(paths[0]);
        (
            inputs,
            outputs_of(data),
            Some(projects.first()?.to_string()),
        )
    };
    outputs.as_object_mut()?.extend(guard);
    let action = crate::receipts::write::Action {
        kind_type: "session",
        kind: "guardrail",
        summary: format!(
            "Adopted {} on {}",
            crate::impact::report::counted(count, "session"),
            projects.join(", ")
        ),
        project,
        inputs,
        outputs,
        ..Default::default()
    };
    let vault = crate::receipts::write::vault_for(call)?;
    let profile = crate::profile::context::name(call)?;
    Some(crate::receipts::write::kept(
        vault,
        &profile,
        &crate::cli::dispatch::argv()?,
        action,
    ))
}

/// The ids of conversations a session of any profile holds already.
fn held(call: &Call, ctx: &crate::sessions::start::launch::Ctx) -> Option<HashSet<String>> {
    let (records, _) = crate::sessions::record::store::scan(Path::new(&ctx.sessions))?;
    let mut held: HashSet<String> = records
        .iter()
        .filter_map(|r| r.get("agentSessionId")?.as_str())
        .map(str::to_owned)
        .collect();
    held.extend(crate::sessions::native::history::elsewhere(call)?);
    Some(held)
}

/// The CLI's `adoptionText`: one folder's counts, what went into another project, failures.
fn adoption_text(item: &Value) -> String {
    let len = |k: &str| item[k].as_array().map_or(0, Vec::len);
    let adopted = len("adopted");
    let summary: Vec<String> = [
        if item["registered"] == true {
            "registered".to_owned()
        } else {
            String::new()
        },
        format!(
            "{adopted} session{} adopted",
            if adopted == 1 { "" } else { "s" }
        ),
        if len("reopened") > 0 {
            format!("{} reopened", len("reopened"))
        } else {
            String::new()
        },
        if len("failed") > 0 {
            format!("{} failed", len("failed"))
        } else {
            String::new()
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect();
    let mut lines = vec![format!(
        "{}: {}",
        item["project"].as_str().unwrap_or_default(),
        summary.join(", ")
    )];
    for a in ["adopted", "reopened"]
        .iter()
        .flat_map(|k| item[*k].as_array().into_iter().flatten())
    {
        if let Some(p) = a["project"].as_str() {
            lines.push(format!(
                "adopted {} into {p}",
                a["agentSessionId"].as_str().unwrap_or_default()
            ));
        }
    }
    for f in item["failed"].as_array().into_iter().flatten() {
        lines.push(format!(
            "failed {}: {}",
            f["agentSessionId"].as_str().unwrap_or_default(),
            f["reason"].as_str().unwrap_or_default()
        ));
    }
    lines.join("\n")
}
