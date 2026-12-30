//! Errors mode (logs/errors.ts): `logs errors`, the error groups across logs.gcp's projects
//! (Error Reporting's, else grouped from the logs) with their incidents; and `logs errors samples`,
//! a few recent events of an Error Reporting group, their stacks whole.

pub mod groups;
pub mod incidents;

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::logs::cloud::errors::groups::{grouped, labelled, name_of, with_reported};
use crate::logs::cloud::errors::incidents::{Linked, group_stats, incidents_of};
use crate::logs::cloud::gcloud::Error;
use crate::logs::cloud::query::Query;
use crate::logs::cloud::{self, query as q};
use crate::logs::cloud::{entry, since};

pub const API: &str = "https://clouderrorreporting.googleapis.com/v1beta1/projects";

/// `period`: Error Reporting's fixed period that covers `ms`.
pub fn period(ms: i64) -> &'static str {
    let hours = ms as f64 / 3_600_000.0;
    if hours <= 1.0 {
        "PERIOD_1_HOUR"
    } else if hours <= 6.0 {
        "PERIOD_6_HOURS"
    } else if hours <= 24.0 {
        "PERIOD_1_DAY"
    } else if hours <= 24.0 * 7.0 {
        "PERIOD_1_WEEK"
    } else {
        "PERIOD_30_DAYS"
    }
}

/// `errorSamples` behind the service's checks: the project configured, an agent's read past the
/// prod gate, its events masked for an agent.
pub fn samples(call: &Call) -> Option<ExitCode> {
    let (project, id) = (call.arg("project"), call.arg("group"));
    let (config, gcp) = match crate::logs::cloud::configured(call, &[project]) {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let caller = match crate::logs::cloud::agent::caller_read(call) {
        Ok(caller) => caller,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    if caller.in_window {
        let filters: Map<String, Value> =
            [(project.to_owned(), json!(project))].into_iter().collect();
        let prod = crate::logs::cloud::agent::reads_prod(&gcp, Some(q::ALL_ENVS));
        if let Err(code) = crate::logs::cloud::agent::prod_gate(call, &config, &filters, prod) {
            return Some(code);
        }
    }
    let now = crate::shared::state::now_ms();
    let from = match since::since_time(call.values.value("since").unwrap_or("1d"), now) {
        Ok(at) => since::date_parse(&at).unwrap_or_default(),
        Err(e) => return Some(q::fail(call, e)),
    };
    let url = format!(
        "{API}/{}/events?groupId={}&timeRange.period={}&pageSize=10",
        crate::shared::net::http::encode_uri_component(project),
        crate::shared::net::http::encode_uri_component(id),
        period(crate::shared::state::now_ms() - from)
    );
    let body = match crate::logs::cloud::google::get(project, &url, None) {
        Ok(body) => body,
        Err(e) => return Some(q::fail(call, e)),
    };
    let events = match body.get("errorEvents").filter(|v| !v.is_null()) {
        None => Vec::new(),
        Some(Value::Array(events)) => events.clone(),
        // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
        Some(_) => Vec::new(),
    };
    let mask = crate::logs::cloud::agent::masks(&caller, &config);
    let mut out = Vec::new();
    let mut text = Vec::new();
    for event in &events {
        let field = |k: &str| event.get(k).filter(|v| !v.is_null()).cloned();
        let time = field("eventTime").unwrap_or(json!(""));
        let service = event
            .get("serviceContext")
            .and_then(|c| c.get("service"))
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(Value::Null);
        let mut message = field("message").unwrap_or(json!(""));
        if mask {
            message = json!(crate::logs::cloud::agent::mask_text(&entry::js_string(
                &message
            )));
        }
        text.push(format!(
            "{}\n{}",
            entry::js_string(&time),
            entry::js_string(&message)
        ));
        out.push(json!({"time": time, "service": service, "message": message}));
    }
    let data = json!({"events": out});
    Some(crate::cli::output::say_data(
        call.json,
        &data,
        &text.join("\n\n"),
    ))
}

/// `logs errors` (cloud-service.ts `errors`): an agent's read past the prod gate, the groups
/// masked for it, and an Ask's run keeping the errors read as the Logging filter it stands for.
pub fn errors(call: &Call) -> Option<ExitCode> {
    let asked = match q::from_call(call) {
        Ok(query) => query,
        Err(code) => return Some(code),
    };
    let (config, gcp) = match crate::logs::cloud::gcp_config(call) {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let env = match q::env_of(&gcp, asked.env.as_deref()) {
        Ok(env) => env,
        Err(e) => return Some(q::fail(call, e)),
    };
    let caller = match cloud::agent::caller_read(call) {
        Ok(caller) => caller,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let mut query = asked.clone();
    query.env = Some(env.clone().unwrap_or_else(|| q::ALL_ENVS.into()));
    let gate =
        crate::logs::cloud::gcp::agent_gate(call, &caller, &config, &gcp, &query, env.as_deref());
    if let Err(code) = gate {
        return Some(code);
    }
    let now = crate::shared::state::now_ms();
    let mut found = match cloud_errors(&gcp, &query, now) {
        Ok(found) => found,
        Err(e) => return Some(q::fail(call, e)),
    };
    if caller.run.is_some() {
        let mut errors_only = query.clone();
        errors_only.severity = Some("error".into());
        let filter = match q::cloud_filter(&gcp, &errors_only, now, &[]) {
            Ok(filter) => filter,
            Err(e) => return Some(q::fail(call, e)),
        };
        let projects = asked.projects.clone().unwrap_or_else(|| q::projects(&gcp));
        let filters: Map<String, Value> =
            projects.into_iter().map(|p| (p, json!(filter))).collect();
        let mut own = asked.clone();
        own.severity = Some("error".into());
        if let Err(code) = cloud::agent::keep_queries(call, &caller, &filters, &own.own()) {
            return Some(code);
        }
    }
    if cloud::agent::masks(&caller, &config) {
        found = mask_errors(found);
    }
    let mut text: Vec<String> = found["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|w| format!("warning: {}", w["message"].as_str().unwrap_or_default()))
        .collect();
    let mut rows = Vec::new();
    // cloud_errors' groups: count a number, project, message and services strings.
    for g in found["groups"].as_array().into_iter().flatten() {
        let services: Vec<String> = g["services"]
            .as_array()
            .into_iter()
            .flatten()
            .map(entry::js_string)
            .collect();
        let text = |k: &str| g[k].as_str().unwrap_or_default().to_owned();
        rows.push([
            cli_help::js::number_to_string(g["count"].as_f64().unwrap_or_default()),
            text("badge"),
            format!("{}/{}", text("project"), services.join(",")),
            text("message"),
        ]);
    }
    let rows: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    text.extend(crate::cli::columns::columns(&rows));
    let text = if text.is_empty() {
        "no errors".to_owned()
    } else {
        text.join("\n")
    };
    Some(crate::cli::output::say_data(call.json, &found, &text))
}

/// gcloud.ts `needsSignIn`: a failure only signing in again fixes.
fn needs_sign_in((_, _, details): &Error) -> bool {
    details.as_ref().is_some_and(|d| d["action"] == "login")
}

/// errors.ts `cloudErrors`: each project's errors grouped from a Logging read, merged with Error
/// Reporting's groups (its badges with an env picked; its groups, labelled, for every env), most
/// first, with their incidents and a warning for each project or source that failed.
pub(crate) fn cloud_errors(gcp: &Value, query: &Query, now: i64) -> Result<Value, Error> {
    let since = query.since.clone().unwrap_or_else(|| "1h".into());
    // since_time's ISO time always parses.
    let from = since::date_parse(&since::since_time(&since, now)?).unwrap_or_default();
    let env = q::env_of(gcp, query.env.as_deref())?;
    let picked = q::services_by_project(gcp, query.services.as_deref())?;
    let projects: Vec<String> = q::cloud_filters(gcp, query, now)?.keys().cloned().collect();
    // One token for every project's call; a sign-in failure stops the read here, once.
    let token = crate::logs::cloud::google::access_token();
    if let Err(e) = &token
        && needs_sign_in(e)
    {
        return Err(e.clone());
    }
    let (done, warnings) = q::each_project(&projects, |project| {
        let names = q::picked_in(&picked, project).unwrap_or(&[]);
        project_errors(
            gcp,
            query,
            project,
            (&since, from, now),
            &token,
            names,
            env.is_some(),
        )
    })?;
    let mut all: Vec<(Value, Vec<Value>)> = Vec::new();
    let mut notes = Vec::new();
    let mut read_from = Map::new();
    for (project, (groups, note, oldest)) in done {
        all.extend(groups);
        notes.extend(note);
        read_from.extend(oldest.map(|time| (project, json!(time))));
    }
    profile_paths::js::sort(&mut all, |a, b| {
        b.0["count"].as_f64().unwrap_or(f64::NAN) - a.0["count"].as_f64().unwrap_or(f64::NAN)
    });
    // The groups made here: project, id and message strings, services a list.
    let linked: Vec<Linked> = all
        .iter()
        .map(|(g, entries)| Linked {
            key: name_of(g),
            message: g["message"].as_str().unwrap_or_default(),
            services: g["services"].as_array().map_or(&[], Vec::as_slice),
            entries,
        })
        .collect();
    let incidents = incidents_of(&linked, from, now);
    notes.extend(warnings);
    let groups: Vec<&Value> = all.iter().map(|(g, _)| g).collect();
    let mut found =
        json!({"env": env, "groups": groups, "incidents": incidents, "warnings": notes});
    if !read_from.is_empty() {
        found["readFrom"] = Value::Object(read_from);
    }
    Ok(found)
}

/// The most errors read of a project.
const READ: u64 = 1000;

/// Its groups, a note, and the time of the oldest error they count when older ones were left.
type ProjectErrors = (Vec<(Value, Vec<Value>)>, Option<Value>, Option<String>);

/// One project's part of `cloudErrors`: its groups with their own entries and stats, and a note when
/// Error Reporting could not be read.
fn project_errors(
    gcp: &Value,
    query: &Query,
    project: &str,
    (since, from, now): (&str, i64, i64),
    token: &Result<String, Error>,
    names: &[String],
    env: bool,
) -> Result<ProjectErrors, Error> {
    let mut read = query.clone();
    read.projects = Some(vec![project.to_owned()]);
    read.severity = Some("error".into());
    read.since = Some(since.to_owned());
    read.limit = Some(READ);
    let (reading, reported) = std::thread::scope(|s| {
        let reading = s.spawn(|| q::cloud_logs(gcp, &read, now));
        let reported = match token {
            Ok(token) => reported_groups(project, (from, now), token, names),
            Err(e) => Err(e.clone()),
        };
        let read = reading
            .join()
            .unwrap_or_else(|_| Err(("internal", "the Logging read failed".into(), None)));
        (read, reported)
    });
    let (reported, note) = match reported {
        Ok(groups) => (groups, None),
        Err(e) => (Vec::new(), Some(reporting_note(project, &e))),
    };
    // With Error Reporting's groups in hand, a failed read only costs their labels.
    let entries = match reading {
        Ok(read) => read.entries,
        Err(e) if env || reported.is_empty() => return Err(e),
        Err(_) => Vec::new(),
    };
    // Error Reporting's own groups count the whole range.
    let cut = entries.len() as u64 >= READ && (env || reported.is_empty());
    let oldest = entries.last().filter(|_| cut);
    let oldest = oldest.and_then(|e| e["time"].as_str()).map(str::to_owned);
    let made = grouped(project, &entries);
    let from_logs: Vec<Value> = made.iter().map(|(g, _)| g.clone()).collect();
    let listed = if env || reported.is_empty() {
        with_reported(from_logs, &reported)
    } else {
        labelled(reported, &from_logs)
    };
    let by_key = |key: &str| {
        made.iter()
            .find(|(g, _)| g["id"] == key)
            .map(|(_, e)| e.clone())
    };
    let mut groups = Vec::new();
    for mut group in listed {
        let own = match by_key(group["id"].as_str().unwrap_or_default()) {
            Some(own) => own,
            None => match by_key(&crate::logs::cloud::errors::groups::group_key(&group)) {
                Some(own) => own,
                None => group
                    .get("samples")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
            },
        };
        let stats = group_stats(&own, from, now);
        for (k, v) in stats.as_object().into_iter().flatten() {
            group[k] = v.clone();
        }
        groups.push((group, own));
    }
    Ok((groups, note, oldest))
}

/// errors.ts `reportedGroups`: one project's Error Reporting groups over the range, most first; a
/// field of a shape Google does not send reads as JS's `String(x ?? '')` does.
fn reported_groups(
    project: &str,
    (from, now): (i64, i64),
    token: &str,
    names: &[String],
) -> Result<Vec<Value>, Error> {
    let one = match names {
        [name] => format!(
            "&serviceFilter.service={}",
            crate::shared::net::http::encode_uri_component(name)
        ),
        _ => String::new(),
    };
    let url = format!(
        "{API}/{}/groupStats?timeRange.period={}&order=COUNT_DESC&pageSize=50{one}",
        crate::shared::net::http::encode_uri_component(project),
        period(now - from)
    );
    let body = crate::logs::cloud::google::get(project, &url, Some(token))?;
    let present = |v: Option<&Value>| v.filter(|v| !v.is_null()).cloned();
    let text = |v: Option<&Value>| present(v).map(|v| entry::js_string(&v)).unwrap_or_default();
    let stats = match present(body.get("errorGroupStats")) {
        None => Vec::new(),
        Some(Value::Array(stats)) => stats,
        // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
        Some(_) => Vec::new(),
    };
    let mut groups = Vec::new();
    let none = Map::new();
    for stat in &stats {
        let stat = stat.as_object().unwrap_or(&none);
        let group = match present(stat.get("group")) {
            None => serde_json::Map::new(),
            Some(Value::Object(group)) => group,
            // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
            Some(_) => serde_json::Map::new(),
        };
        let representative = match present(stat.get("representative")) {
            None => serde_json::Map::new(),
            Some(Value::Object(r)) => r,
            // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
            Some(_) => serde_json::Map::new(),
        };
        let message = text(representative.get("message"));
        let first_seen = text(stat.get("firstSeenTime"));
        let mut services: Vec<String> = Vec::new();
        let affected = match present(stat.get("affectedServices")) {
            None => Vec::new(),
            Some(Value::Array(a)) => a,
            // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
            Some(_) => Vec::new(),
        };
        for s in &affected {
            let s = text(s.get("service"));
            if !s.is_empty() && !services.contains(&s) {
                services.push(s);
            }
        }
        let badge = match since::date_parse(&first_seen) {
            Some(at) if at >= from => json!("new"),
            _ if group.get("resolutionStatus").and_then(Value::as_str) == Some("RESOLVED") => {
                json!("back")
            }
            _ => Value::Null,
        };
        groups.push(json!({
            "project": project,
            "id": text(group.get("groupId")),
            "message": message.split('\n').next().unwrap_or_default(),
            "sample": crate::vault::map::clip(&message, 4000),
            "count": crate::logs::cloud::google::count(stat.get("count")).map(crate::shared::formats::js_json::number),
            "firstSeen": first_seen,
            "lastSeen": text(stat.get("lastSeenTime")),
            "services": services,
            "badge": badge,
            "source": "error-reporting",
        }));
    }
    if names.len() > 1 {
        groups.retain(|g| {
            g["services"]
                .as_array()
                .is_some_and(|s| s.iter().any(|s| names.iter().any(|n| s == n.as_str())))
        });
    }
    Ok(groups)
}

/// errors.ts `reportingNote`: why Error Reporting could not be read for `project`, and its fix.
fn reporting_note(project: &str, (_, message, details): &Error) -> Value {
    let detail = |k: &str| details.as_ref().and_then(|d| d.get(k));
    let status = detail("status").and_then(Value::as_f64);
    let why = if status == Some(403.0) {
        "the Error Reporting API is off for it, or the account lacks Error Reporting Viewer"
    } else {
        message
    };
    let mut note = json!({
        "project": project,
        "message": format!("Error Reporting could not be read for {project} ({why}): its errors are grouped from the logs instead, with no New or Back again badges"),
    });
    let fix = detail("fix")
        .and_then(Value::as_str)
        .filter(|f| !f.is_empty());
    if let Some(fix) = fix {
        note["fix"] = json!(fix);
        if let Some(action) = detail("action")
            .and_then(Value::as_str)
            .filter(|a| !a.is_empty())
        {
            note["action"] = json!(action);
        }
    } else if status == Some(403.0) {
        note["fix"] = json!(format!(
            "gcloud services enable clouderrorreporting.googleapis.com --project {project}"
        ));
        note["action"] = json!("enable");
    }
    note
}

/// mask.ts `maskErrors`: every group and incident with what it carries from the logs masked.
/// `found` is cloud_errors' answer, whose texts are strings and lists lists.
pub(crate) fn mask_errors(mut found: Value) -> Value {
    fn mask(v: &mut Value) {
        *v = json!(cloud::agent::mask_text(&entry::js_string(v)));
    }
    fn each(v: &mut Value) -> std::slice::IterMut<'_, Value> {
        v.as_array_mut().map_or([].iter_mut(), |l| l.iter_mut())
    }
    for group in each(&mut found["groups"]) {
        for k in ["id", "message", "sample"] {
            mask(&mut group[k]);
        }
        for s in each(&mut group["services"]) {
            mask(s);
        }
        if let Some(samples) = group.get_mut("samples").and_then(Value::as_array_mut) {
            for e in samples.iter_mut() {
                *e = cloud::agent::mask_entry(e);
            }
        }
        for v in each(&mut group["variants"]) {
            mask(&mut v["message"]);
        }
        for f in each(&mut group["facets"]) {
            for v in each(&mut f["values"]) {
                mask(&mut v["value"]);
            }
        }
    }
    for incident in each(&mut found["incidents"]) {
        for k in ["id", "origin"] {
            mask(&mut incident[k]);
        }
        for k in ["groups", "services"] {
            for v in each(&mut incident[k]) {
                mask(v);
            }
        }
        for l in each(&mut incident["links"]) {
            for k in ["from", "to", "detail"] {
                mask(&mut l[k]);
            }
        }
    }
    found
}
