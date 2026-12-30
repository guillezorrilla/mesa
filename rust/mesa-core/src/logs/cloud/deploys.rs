//! `logs deploys` (logs/deploys.ts `cloudDeploys`): each deploy of the services shown over the range,
//! from Cloud Run's revisions and App Engine's versions (deploy-sources.ts) and new GKE pod
//! templates in the entries (pod-deploys.ts), a range reused for two minutes (deploy-cache.ts).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::logs::cloud::gcloud::{Error, Fail};
use crate::logs::cloud::query as q;
use crate::logs::cloud::query::Query;
use crate::logs::cloud::{entry, since};

/// A workload must have logged this long under other hashes before a new one counts as its deploy.
const LEAD_MS: i64 = 5 * 60_000;
const FRESH_MS: i64 = 2 * 60_000;
const FAILED_MS: i64 = 60_000;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let many = |name: &str| {
        let given = call.values.values(name);
        (!given.is_empty()).then(|| given.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())
    };
    let mut query = Query {
        env: call.values.value("env").map(str::to_owned),
        services: many("service"),
        projects: many("project"),
        since: call.values.value("since").map(str::to_owned),
        ..Query::default()
    };
    let (config, gcp) = match crate::logs::cloud::gcp_config(call) {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let env = match q::env_of(&gcp, query.env.as_deref()) {
        Ok(env) => env,
        Err(e) => return Some(q::fail(call, e)),
    };
    query.env = Some(env.clone().unwrap_or_else(|| q::ALL_ENVS.into()));
    let caller = match crate::logs::cloud::agent::caller_read(call) {
        Ok(caller) => caller,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let gate =
        crate::logs::cloud::gcp::agent_gate(call, &caller, &config, &gcp, &query, env.as_deref());
    if let Err(code) = gate {
        return Some(code);
    }
    if let Err(e) = crate::logs::cloud::google::access_token() {
        return Some(q::fail(call, e));
    }
    let file = crate::profile::context::path_of(call, "cloudDeploys");
    let found = match cached(Path::new(&file), &query, || read(&gcp, &query)) {
        Ok(found) => found,
        Err(e) => return Some(q::fail(call, e)),
    };
    let mut text: Vec<String> = found["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|n| format!("note: {}", n["message"].as_str().unwrap_or_default()))
        .collect();
    let rows: Vec<Vec<String>> = found["deploys"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| {
            let s = |k: &str| d[k].as_str().unwrap_or_default().to_owned();
            vec![
                s("at"),
                format!("{}/{}", s("project"), s("service")),
                s("revision"),
                s("source"),
            ]
        })
        .collect();
    let rows: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    text.extend(crate::cli::columns::columns(&rows));
    let text = if text.is_empty() {
        "no deploys".to_owned()
    } else {
        text.join("\n")
    };
    Some(crate::cli::output::say_data(call.json, &found, &text))
}

/// deploy-cache.ts `fresh`: two minutes for a clean read, one for a read with notes.
fn fresh(kept: &Value, now: i64) -> bool {
    let at = since::date_parse(kept["at"].as_str().unwrap_or_default());
    let notes = kept["notes"].as_array().is_some_and(|n| !n.is_empty());
    at.is_some_and(|at| now - at < if notes { FAILED_MS } else { FRESH_MS })
}

/// The cache's schema (deploy-cache.ts `Cache`): each range a strict `{at, deploys, notes}`, notes
/// stripped of keys they do not know; `None` when it does not pass.
fn valid_cache(value: &Value) -> Option<Map<String, Value>> {
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_owned);
    let mut out = Map::new();
    for (key, kept) in value.as_object()? {
        let kept = kept.as_object()?;
        if kept.len() != 3 {
            return None;
        }
        let at = text(kept.get("at"))?;
        let mut deploys = Vec::new();
        for d in kept.get("deploys")?.as_array()? {
            let d = d.as_object()?;
            let keys = ["project", "service", "revision", "at", "source"];
            if d.len() != keys.len()
                || !keys.iter().all(|k| d.get(*k).is_some_and(Value::is_string))
            {
                return None;
            }
            if !["cloud-run", "app-engine", "logs"].contains(&d["source"].as_str()?) {
                return None;
            }
            deploys.push(Value::Object(d.clone()));
        }
        let mut notes = Vec::new();
        for n in kept.get("notes")?.as_array()? {
            let n = n.as_object()?;
            let mut note = Map::new();
            note.insert("project".into(), json!(text(n.get("project"))?));
            note.insert("message".into(), json!(text(n.get("message"))?));
            if let Some(fix) = n.get("fix") {
                note.insert("fix".into(), json!(fix.as_str()?));
            }
            if let Some(action) = n.get("action") {
                if !["login", "enable"].contains(&action.as_str()?) {
                    return None;
                }
                note.insert("action".into(), action.clone());
            }
            notes.push(Value::Object(note));
        }
        out.insert(
            key.clone(),
            json!({"at": at, "deploys": deploys, "notes": notes}),
        );
    }
    Some(out)
}

/// deploy-cache.ts `readCache`: the cache, or none (removed) when it does not read.
fn read_cache(file: &Path) -> Map<String, Value> {
    match crate::shared::state::read_json(file) {
        Some(None) => Map::new(),
        Some(Some(value)) => valid_cache(&value).unwrap_or_else(|| {
            let _ = std::fs::remove_file(file);
            Map::new()
        }),
        None => {
            let _ = std::fs::remove_file(file);
            Map::new()
        }
    }
}

/// `cloudDeploys` with deploy-cache.ts `cachedDeploys`: `query`'s range from the cache while fresh,
/// else `read`'s, kept with only the ranges still fresh.
pub(crate) fn cached(
    file: &Path,
    query: &Query,
    read: impl FnOnce() -> Result<Value, Error>,
) -> Result<Value, Error> {
    let sorted = |v: &Option<Vec<String>>| {
        let mut v = v.clone().unwrap_or_default();
        v.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        v
    };
    let mut key = vec![
        json!(query.env),
        json!(sorted(&query.projects)),
        json!(sorted(&query.services)),
        json!(query.since.as_deref().unwrap_or("1h")),
    ];
    key.extend(query.before.as_ref().map(|before| json!(before)));
    let key = crate::shared::formats::js_json::compact(&json!(key));
    let now = crate::shared::state::now_ms();
    let cache = read_cache(file);
    if let Some(hit) = cache.get(&key)
        && fresh(hit, now)
    {
        return Ok(json!({"deploys": hit["deploys"], "notes": hit["notes"]}));
    }
    let found = read()?;
    let at = crate::shared::state::iso(now);
    // The cache only saves a read: one that cannot be kept still answers.
    let _ = crate::shared::state::change_json::<(), ()>(file, |current| {
        let current = current.and_then(valid_cache).unwrap_or_default();
        let mut next: Map<String, Value> =
            current.into_iter().filter(|(_, v)| fresh(v, now)).collect();
        let entry = json!({"at": at, "deploys": found["deploys"], "notes": found["notes"]});
        next.insert(key.clone(), entry);
        crate::shared::state::Change::Next(Value::Object(next), ())
    });
    Ok(found)
}

/// A thread's answer, or internal for one that panicked.
fn joined<T>(handle: std::thread::ScopedJoinHandle<'_, Result<T, Error>>) -> Result<T, Error> {
    handle
        .join()
        .unwrap_or_else(|_| Err(("internal", "a read failed".into(), None)))
}

/// `readDeploys`: each project's listings and the range's entries at once, those in range and shown.
pub(crate) fn read(gcp: &Value, query: &Query) -> Result<Value, Error> {
    let now = crate::shared::state::now_ms();
    // since_time's ISO time always parses.
    let from = since::date_parse(&since::since_time(
        query.since.as_deref().unwrap_or("1h"),
        now,
    )?)
    .unwrap_or_default();
    let picked = q::services_by_project(gcp, query.services.as_deref())?;
    let filters = q::cloud_filters(gcp, query, now)?;
    let from_iso = crate::shared::state::iso(from);
    let (entries, lists) = std::thread::scope(|s| {
        let entries = s.spawn(|| entry_deploys(gcp, &filters));
        let lists: Vec<_> = filters
            .keys()
            .map(|p| {
                let from_iso = &from_iso;
                s.spawn(move || listed_deploys(p, from_iso))
            })
            .collect();
        let lists: Vec<(Vec<Value>, Vec<Value>)> = lists
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect();
        (entries.join().unwrap_or_default(), lists)
    });
    let (services, mut deploys, mut notes) = entries;
    for (d, n) in lists {
        deploys.extend(d);
        notes.extend(n);
    }
    let mut kept: Vec<(Option<i64>, Value)> = Vec::new();
    for d in deploys {
        // The deploys made here: at, project and service strings.
        let text = |k: &str| d[k].as_str().unwrap_or_default().to_owned();
        let at = since::date_parse(&text("at"));
        let (project, service) = (text("project"), text("service"));
        let (project, service) = (project.as_str(), service.as_str());
        let shown = match &picked {
            Some(_) => {
                q::picked_in(&picked, project).is_some_and(|n| n.iter().any(|x| x == service))
            }
            None => services.contains(&format!("{project}/{service}")),
        };
        if at.is_some_and(|at| at >= from && at <= now) && shown {
            kept.push((at, d));
        }
    }
    q::sort_by_time(&mut kept, false);
    let deploys: Vec<Value> = kept.into_iter().map(|(_, d)| d).collect();
    Ok(json!({"deploys": deploys, "notes": notes}))
}

/// pod-deploys.ts `entryDeploys`: the services the newest entries name and the GKE deploys they show,
/// with a note for each project that could not be read.
#[allow(clippy::type_complexity)]
fn entry_deploys(
    gcp: &Value,
    filters: &Map<String, Value>,
) -> (Vec<String>, Vec<Value>, Vec<Value>) {
    let read: Vec<Result<Vec<Value>, Error>> = std::thread::scope(|s| {
        let handles: Vec<_> = filters
            .iter()
            .map(|(project, filter)| {
                s.spawn(move || {
                    let flag = format!("--project={project}");
                    let limit = q::MAX_LIMIT.to_string();
                    let args = [
                        "logging",
                        "read",
                        filter.as_str().unwrap_or_default(),
                        &flag,
                        "--format",
                        "json",
                        "--limit",
                        &limit,
                    ];
                    crate::logs::cloud::gcloud::json_list(&crate::logs::cloud::gcloud::gcloud(
                        project, &args,
                    )?)
                })
            })
            .collect();
        handles.into_iter().map(joined).collect()
    });
    let (mut services, mut pods, mut notes) = (Vec::new(), Vec::new(), Vec::new());
    for (project, rows) in filters.keys().zip(read) {
        match rows {
            Ok(rows) => {
                for raw in &rows {
                    let entry = entry::cloud_entry(raw, gcp, project);
                    let service = entry["service"].as_str().filter(|s| !s.is_empty());
                    if let Some(service) = service {
                        services.push(format!("{project}/{service}"));
                        if let Some(pod) = pod_template(raw, project, service) {
                            pods.push(pod);
                        }
                    }
                }
            }
            Err(e) => {
                let mut note = q::warning_of(project, &e);
                note["message"] = json!(format!("the entries: {}", e.1));
                notes.push(note);
            }
        }
    }
    (services, pod_deploys(pods), notes)
}

/// pod-deploys.ts `podTemplateOf`: a GKE container entry's pod template, its workload and time.
fn pod_template(raw: &Value, project: &str, service: &str) -> Option<(Option<i64>, Value)> {
    let labels = raw.get("labels");
    let label = |k: &str| {
        labels
            .and_then(|l| l.get(k))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let revision = label("k8s-pod/pod-template-hash")?;
    if entry::value_at(raw, "resource.type") != Some(json!("k8s_container")) {
        return None;
    }
    let workload = [
        entry::text_of(entry::value_at(raw, "resource.labels.cluster_name")).unwrap_or_default(),
        entry::text_of(entry::value_at(raw, "resource.labels.namespace_name")).unwrap_or_default(),
        label("logging.gke.io/top_level_controller_name").unwrap_or_else(|| service.to_owned()),
    ]
    .join("/");
    let time = match raw.get("timestamp").filter(|v| !v.is_null()) {
        None => String::new(),
        Some(v) => entry::js_string(v),
    };
    let at = since::date_parse(&time);
    let pod = json!({"project": project, "service": service, "workload": workload, "revision": revision, "time": time});
    Some((at, pod))
}

/// pod-deploys.ts `podDeploys`: each workload's first entry of a new hash, LEAD_MS after it first logged.
fn pod_deploys(mut pods: Vec<(Option<i64>, Value)>) -> Vec<Value> {
    q::sort_by_time(&mut pods, false);
    let mut seen: Vec<(String, Option<i64>, Vec<String>)> = Vec::new();
    let mut found = Vec::new();
    for (at, pod) in &pods {
        // pod_template's pods: project, workload and revision strings.
        let text = |k: &str| pod[k].as_str().unwrap_or_default().to_owned();
        let key = format!("{}/{}", text("project"), text("workload"));
        let revision = text("revision");
        match seen.iter_mut().find(|(k, _, _)| *k == key) {
            None => seen.push((key, *at, vec![revision])),
            Some((_, since, hashes)) => {
                if !hashes.contains(&revision) {
                    hashes.push(revision.clone());
                    if let (Some(at), Some(since)) = (at, since)
                        && *at - *since >= LEAD_MS
                    {
                        found.push(json!({"project": pod["project"], "service": pod["service"], "revision": revision, "at": pod["time"], "source": "logs"}));
                    }
                }
            }
        }
    }
    found
}

/// deploy-sources.ts `NOT_USED`: a source gcloud says this project does not use.
fn not_used(said: &str) -> bool {
    said.split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .any(|line| {
            let low = line.to_ascii_lowercase();
            let apps = low
                .find("apps instance ")
                .is_some_and(|at| low[at + 14..].contains(" not found"));
            apps || [
                "does not contain an app engine application",
                "has not been used in project",
                "service_disabled",
            ]
            .iter()
            .any(|w| low.contains(w))
        })
}

/// deploy-sources.ts `REGION`: `/^[a-z]+(?:-[a-z]+)*\d+$/`.
fn region(r: &str) -> bool {
    let letters = r.trim_end_matches(|c: char| c.is_ascii_digit());
    letters.len() < r.len()
        && letters
            .split('-')
            .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase()))
}

/// deploy-sources.ts `listed`: gcloud's JSON list in `project`; none when it does not use the source.
fn listed(project: &str, argv: &[&str]) -> Result<Vec<Value>, Error> {
    match crate::logs::cloud::gcloud::run(argv, crate::logs::cloud::gcloud::TIMEOUT) {
        Ok(out) => crate::logs::cloud::gcloud::json_list(&out),
        Err(Fail::Failed { detail, output })
            if not_used(if output.is_empty() { &detail } else { &output }) =>
        {
            Ok(Vec::new())
        }
        Err(fail) => Err(crate::logs::cloud::gcloud::error(&fail, project)),
    }
}

fn text_at(row: &Value, path: &str) -> Option<String> {
    entry::text_of(entry::value_at(row, path))
}

/// The label `key` of `metadata.labels`, a non-empty string.
fn label(row: &Value, key: &str) -> Option<String> {
    entry::value_at(row, "metadata.labels")?
        .get(key)?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// deploy-sources.ts `cloudRun`: the regions `services list` names, then each region's revisions.
fn cloud_run(project: &str, from: &str) -> Result<Vec<Value>, Error> {
    let flag = format!("--project={project}");
    let services = listed(
        project,
        &[
            "run",
            "services",
            "list",
            &flag,
            "--format",
            "json(metadata.labels)",
        ],
    )?;
    let mut regions: Vec<String> = Vec::new();
    for s in &services {
        if let Some(r) = label(s, "cloud.googleapis.com/location").filter(|r| region(r))
            && !regions.contains(&r)
        {
            regions.push(r);
        }
    }
    let filter = format!("--filter=metadata.creationTimestamp>=\"{from}\"");
    let read: Vec<Result<Vec<Value>, Error>> = std::thread::scope(|s| {
        let handles: Vec<_> = regions
            .iter()
            .map(|r| {
                let (flag, filter) = (&flag, &filter);
                s.spawn(move || {
                    let region = format!("--region={r}");
                    let format = "json(metadata.name,metadata.creationTimestamp,metadata.labels)";
                    listed(
                        project,
                        &[
                            "run",
                            "revisions",
                            "list",
                            flag,
                            &region,
                            "--format",
                            format,
                            filter,
                        ],
                    )
                })
            })
            .collect();
        handles.into_iter().map(joined).collect()
    });
    let mut deploys = Vec::new();
    for rows in read {
        let rows = rows?;
        for row in &rows {
            let service = label(row, "serving.knative.dev/service");
            let (revision, at) = (
                text_at(row, "metadata.name"),
                text_at(row, "metadata.creationTimestamp"),
            );
            if let (Some(service), Some(revision), Some(at)) = (service, revision, at) {
                deploys.push(json!({"project": project, "service": service, "revision": revision, "at": at, "source": "cloud-run"}));
            }
        }
    }
    Ok(deploys)
}

/// deploy-sources.ts `appEngine`: App Engine's versions, each at its creation time (else its last deploy).
fn app_engine(project: &str, from: &str) -> Result<Vec<Value>, Error> {
    let flag = format!("--project={project}");
    let filter = format!("--filter=version.createTime>=\"{from}\"");
    let format = "json(id,service,version.createTime,last_deployed_time.datetime)";
    let rows = listed(
        project,
        &[
            "app", "versions", "list", &flag, "--format", format, &filter,
        ],
    )?;
    let mut deploys = Vec::new();
    for row in &rows {
        let (service, revision) = (text_at(row, "service"), text_at(row, "id"));
        let at = text_at(row, "version.createTime")
            .or_else(|| text_at(row, "last_deployed_time.datetime"));
        // A time Date cannot hold (NaN, or past year 9999) is no deploy time.
        let time = at
            .as_deref()
            .and_then(since::date_parse)
            .and_then(since::iso);
        if let (Some(service), Some(revision), Some(time)) = (service, revision, time) {
            deploys.push(json!({"project": project, "service": service, "revision": revision, "at": time, "source": "app-engine"}));
        }
    }
    Ok(deploys)
}

/// deploy-sources.ts `listedDeploys`: every deploy GCP lists in `project` since `from`, a note for each
/// source that failed.
fn listed_deploys(project: &str, from: &str) -> (Vec<Value>, Vec<Value>) {
    let (run, app) = std::thread::scope(|s| {
        let run = s.spawn(|| cloud_run(project, from));
        let app = s.spawn(|| app_engine(project, from));
        (joined(run), joined(app))
    });
    let (mut deploys, mut notes) = (Vec::new(), Vec::new());
    for (what, read) in [("Cloud Run revisions", run), ("App Engine versions", app)] {
        match read {
            Ok(d) => deploys.extend(d),
            Err(e) => {
                let mut note = q::warning_of(project, &e);
                note["message"] = json!(format!("{what}: {}", e.1));
                notes.push(note);
            }
        }
    }
    (deploys, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_and_unused_sources() {
        assert!(region("us-central1") && region("europe-west12"));
        assert!(!region("us-central") && !region("-us1") && !region("us--a1") && !region("1"));
        assert!(not_used("ERROR: Apps instance [p] not found"));
        assert!(!not_used("Apps instance\n not found"));
        assert!(not_used("x SERVICE_DISABLED y"));
    }
}
