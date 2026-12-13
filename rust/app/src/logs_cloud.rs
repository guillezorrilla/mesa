//! Cloud Logs' setup and sign-in (logs/cloud-service.ts): `logs setup`, `login`, `enable`,
//! `projects` (gcp-projects.ts) and `envs` (gcp-envs.ts), over the person's gcloud (gcloud.rs).

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::gcloud::{self, Fail};
use crate::output::{fail_with, say_data, usage_error};

/// How many GCP projects the switcher's Recent keeps.
const RECENT: usize = 12;
/// `LOGIN_TIMEOUT_MS`, in seconds.
const LOGIN_TIMEOUT: u64 = 180;
const ENV_WORDS: [&str; 4] = ["prod", "staging", "beta", "dev"];
const RUN: &str = "resource.type=\"cloud_run_revision\"";

pub fn answer(call: &Call) -> Option<ExitCode> {
    match call.name.as_str() {
        "logs setup" => setup(call),
        "logs login" => {
            if let Some(code) = person_only(call, "Signing in to Google Cloud") {
                return Some(code);
            }
            login(call)
        }
        "logs enable" => {
            if let Some(code) = person_only(call, "Turning on an API in a GCP project") {
                return Some(code);
            }
            let project = call.one("project")?;
            if let Err(code) = configured(call, &[project])? {
                return Some(code);
            }
            let args = [
                "services",
                "enable",
                "clouderrorreporting.googleapis.com",
                "--project",
                project,
            ];
            if let Err(e) = gcloud::gcloud(project, &args)? {
                return Some(gcloud::fail(call, e));
            }
            let data = json!({"project": project, "enabled": "clouderrorreporting.googleapis.com"});
            Some(say_data(
                call.json,
                &data,
                &format!("Turned on Error Reporting in {project}"),
            ))
        }
        "logs projects" => projects(call),
        "logs envs" => envs(call),
        _ => None,
    }
}

/// `personOnly`: what only a person does to Google Cloud; an agent in a Mesa window is refused.
fn person_only(call: &Call, what: &str) -> Option<ExitCode> {
    crate::profile::window_id()?;
    let message =
        format!("{what} is a person's to do: from the app, or a terminal outside a Mesa session");
    Some(usage_error(call.json, &message))
}

/// `gcpConfig`: the profile's config and its `logs.gcp`; not_found when unset.
pub fn gcp_config(call: &Call) -> Option<Result<(Value, Value), ExitCode>> {
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(Err(code)),
    };
    let gcp = config["logs"]["gcp"].clone();
    if gcp.is_null() {
        let message = "Cloud Logs has no GCP project yet: run mesa logs setup --project <id>";
        let details = json!({"reason": "not_configured"});
        return Some(Err(fail_with(
            call.json,
            "not_found",
            message,
            Some(details),
        )));
    }
    Some(Ok((config, gcp)))
}

/// `configuredProjects`: each of `projects` one Cloud Logs reads; usage naming them when not.
pub fn configured(call: &Call, projects: &[&str]) -> Option<Result<(Value, Value), ExitCode>> {
    let (config, gcp) = match gcp_config(call)? {
        Ok(found) => found,
        Err(code) => return Some(Err(code)),
    };
    let known: Vec<&str> = gcp["projects"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    if let Some(project) = projects.iter().find(|p| !known.contains(p)) {
        let message = format!(
            "no GCP project {project} in logs.gcp.projects: {}",
            known.join(", ")
        );
        return Some(Err(usage_error(call.json, &message)));
    }
    Some(Ok((config, gcp)))
}

/// `gcloudLogin`: `gcloud auth login`, which waits for the person in the browser.
fn login(call: &Call) -> Option<ExitCode> {
    let failed = match gcloud::run(&["auth", "login"], LOGIN_TIMEOUT)? {
        Ok(_) => {
            let data = json!({"signedIn": true});
            return Some(say_data(call.json, &data, "Signed in to Google Cloud"));
        }
        Err(failed) => failed,
    };
    let fix = Some(json!({"fix": gcloud::LOGIN_COMMAND}));
    Some(match &failed {
        Fail::Missing => gcloud::fail(call, gcloud::error(&failed, "")),
        Fail::Timeout => {
            let message = format!(
                "the sign-in was not finished in the browser within {} minutes",
                LOGIN_TIMEOUT / 60
            );
            fail_with(call.json, "timeout", &message, fix)
        }
        Fail::Failed { detail, output } => {
            let said = if output.is_empty() { detail } else { output };
            let message = format!("gcloud auth login failed: {}", gcloud::words(said));
            fail_with(call.json, "internal", &message, fix)
        }
    })
}

/// `gcpSetup` after the CLI's `pairsOf`: logs.gcp written, then the switcher's Recent.
fn setup(call: &Call) -> Option<ExitCode> {
    let mut pairs = Vec::new();
    for pair in call.values.values("env") {
        let Some(at) = pair.find('=').filter(|&at| at > 0) else {
            return Some(usage_error(
                call.json,
                &format!("--env must be name=value, not {pair}"),
            ));
        };
        pairs.push((pair[..at].to_owned(), json!(pair[at + 1..])));
    }
    let envs = crate::gcp_config::js_object(pairs);
    let projects: Vec<String> = call
        .values
        .values("project")
        .into_iter()
        .map(str::to_owned)
        .collect();
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let issues = crate::gcp_config::gcp_issues(&projects, &envs);
    if let Some((path, message)) = issues.first() {
        let details = json!({"issues": issues.iter().map(|(p, m)| json!({"path": p, "message": m})).collect::<Vec<_>>()});
        let message = format!("logs.gcp: {path}: {message}");
        return Some(fail_with(
            call.json,
            "invalid_config",
            &message,
            Some(details),
        ));
    }
    let trimmed: Map<String, Value> = envs
        .into_iter()
        .map(|(k, v)| {
            (
                k,
                json!(crate::schema::js_trim(v.as_str().unwrap_or_default())),
            )
        })
        .collect();
    let mut gcp = json!({"projects": projects, "envs": trimmed});
    if let Some(service) = config["logs"]["gcp"]["service"]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        gcp["service"] = json!(service);
    }
    let after = match crate::config_set::set(call, "logs.gcp", gcp.clone())? {
        Ok(after) => after,
        Err(code) => return Some(code),
    };
    let mut recent: Vec<Value> = projects.iter().map(|p| json!(p)).collect();
    recent.extend(after["logs"]["recentProjects"].as_array()?.iter().cloned());
    let mut seen = Vec::new();
    recent.retain(|p| {
        let first = !seen.contains(p);
        seen.push(p.clone());
        first
    });
    recent.truncate(RECENT);
    if let Err(code) = crate::config_set::set(call, "logs.recentProjects", json!(recent))? {
        return Some(code);
    }
    let text = format!("Cloud Logs reads {}", projects.join(", "));
    Some(say_data(call.json, &json!({"gcp": gcp}), &text))
}

/// JS `String(value)` of a JSON value; `None` for an object or a list.
fn js_string(value: Option<&Value>) -> Option<String> {
    Some(match value {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => cli_help::js::number_to_string(n.as_f64()?),
        Some(_) => return None,
    })
}

/// gcp-projects.ts `GROUP`: `/^(organizations|folders)\/\d+$/`.
fn group(key: &str) -> bool {
    ["organizations/", "folders/"].iter().any(|p| {
        key.strip_prefix(p)
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// gcp-projects.ts `parentKey`.
fn parent_key(parent: Option<&Value>) -> Option<Option<String>> {
    let key = match parent {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(p)) => {
            let kind = match p.get("type").and_then(Value::as_str) {
                Some("organization") => "organizations",
                Some("folder") => "folders",
                _ => "",
            };
            format!("{kind}/{}", js_string(p.get("id"))?)
        }
        _ => return Some(None),
    };
    Some(group(&key).then_some(key))
}

/// `cloudProjects`: gcloud's default project, the projects the account sees (or those holding
/// `--search`), and the organizations and folders they sit in.
fn projects(call: &Call) -> Option<ExitCode> {
    let current = match gcloud::run(&["config", "get", "project"], gcloud::TIMEOUT)? {
        Ok(out) => crate::schema::js_trim(&out).to_owned(),
        Err(_) => String::new(),
    };
    let listing = [
        "projects",
        "list",
        "--format",
        "json(projectId,name,parent)",
    ];
    let out = gcloud::gcloud("any project", &listing)?;
    // Read at once with the listing in core, so it runs even when the listing fails.
    let orgs_args = [
        "organizations",
        "list",
        "--format",
        "json(name,displayName)",
    ];
    let orgs = match gcloud::gcloud("any project", &orgs_args)? {
        Ok(out) => gcloud::json_list(&out)?.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let out = match out {
        Ok(out) => out,
        Err(e) => return Some(gcloud::fail(call, e)),
    };
    let rows = match gcloud::json_list(&out)? {
        Ok(rows) => rows,
        Err(e) => return Some(gcloud::fail(call, e)),
    };
    let term = call
        .values
        .value("search")
        .map(|s| crate::schema::js_trim(s).to_lowercase())
        .unwrap_or_default();
    let mut found = Vec::new();
    for row in &rows {
        let id = js_string(row.get("projectId"))?;
        let name = match row.get("name").filter(|n| !n.is_null()) {
            Some(name) => js_string(Some(name))?,
            None => id.clone(),
        };
        let parent = parent_key(row.get("parent"))?;
        if !term.is_empty() && !format!("{id} {name}").to_lowercase().contains(&term) {
            continue;
        }
        let mut p = json!({"id": id, "name": name});
        if let Some(parent) = parent {
            p["parent"] = json!(parent);
        }
        found.push(p);
    }
    let key = |p: &Value, k: &str| p[k].as_str().unwrap_or_default().to_owned();
    for p in &found {
        crate::collate::locale_cmp(&key(p, "name"), &key(p, "id"))?;
    }
    found.sort_by(|a, b| {
        let by = |k| {
            crate::collate::locale_cmp(&key(a, k), &key(b, k)).unwrap_or(std::cmp::Ordering::Equal)
        };
        by("name").then_with(|| by("id"))
    });
    let current_ok = !current.is_empty()
        && current
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b));
    let groups = project_groups(&found, &orgs)?;
    let rows: Vec<Vec<String>> = found
        .iter()
        .map(|p| vec![key(p, "id"), key(p, "name")])
        .collect();
    let rows: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let mut text = vec![format!(
        "default: {}",
        if current_ok { current.as_str() } else { "none" }
    )];
    text.extend(crate::columns::columns(&rows));
    let data = json!({"current": if current_ok { json!(current) } else { Value::Null }, "projects": found, "groups": groups});
    Some(say_data(call.json, &data, &text.join("\n")))
}

/// gcp-projects.ts `projectGroups`: the organizations, then the folders the projects sit in and
/// their ancestors, each described once; one gcloud will not describe is left out.
fn project_groups(projects: &[Value], orgs: &[Value]) -> Option<Map<String, Value>> {
    let mut groups = Map::new();
    for org in orgs {
        if let Some(name) = org.get("name").and_then(Value::as_str).filter(|n| group(n)) {
            let shown = match org.get("displayName").filter(|d| !d.is_null()) {
                Some(d) => js_string(Some(d))?,
                None => name.to_owned(),
            };
            groups.insert(name.to_owned(), json!({"name": shown}));
        }
    }
    let mut tried: Vec<String> = Vec::new();
    let mut wanted: Vec<String> = projects
        .iter()
        .filter_map(|p| {
            p["parent"]
                .as_str()
                .filter(|k| k.starts_with("folders/"))
                .map(str::to_owned)
        })
        .collect();
    while !wanted.is_empty() {
        let mut batch: Vec<String> = Vec::new();
        for key in wanted.drain(..) {
            if !batch.contains(&key) && !tried.contains(&key) {
                batch.push(key);
            }
        }
        tried.extend(batch.iter().cloned());
        for key in batch {
            let id = &key["folders/".len()..];
            let args = [
                "resource-manager",
                "folders",
                "describe",
                id,
                "--format",
                "json(name,displayName,parent)",
            ];
            let folder = match gcloud::gcloud("any project", &args)? {
                Ok(out) => crate::js_json::parse(&out)?,
                Err(_) => None,
            };
            // `if (!folder) return`: a falsy value is no folder.
            let falsy = |f: &Value| match f {
                Value::Null | Value::Bool(false) => true,
                Value::Number(n) => n.as_f64() == Some(0.0),
                Value::String(s) => s.is_empty(),
                _ => false,
            };
            let Some(folder) = folder.filter(|f| !falsy(f)) else {
                continue;
            };
            let field = |k: &str| folder.as_object().and_then(|o| o.get(k));
            let parent = parent_key(field("parent"))?;
            let shown = match field("displayName").filter(|d| !d.is_null()) {
                Some(d) => js_string(Some(d))?,
                None => key.clone(),
            };
            let mut g = json!({"name": shown});
            if let Some(parent) = parent {
                if parent.starts_with("folders/") {
                    wanted.push(parent.clone());
                }
                g["parent"] = json!(parent);
            }
            groups.insert(key, g);
        }
    }
    Some(groups)
}

/// filter-text.ts `quoted`.
fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `envSuggestions`: one env per GKE cluster, named from it, and one per Cloud Run suffix plus prod.
fn envs(call: &Call) -> Option<ExitCode> {
    let projects = call.values.values("project");
    let bad: Vec<Value> = projects
        .iter()
        .enumerate()
        .filter(|(_, p)| !crate::gcp_config::gcp_project(p))
        .map(|(i, _)| json!({"path": i.to_string(), "message": "must be a GCP project id"}))
        .collect();
    if let Some(first) = bad.first() {
        let message = format!(
            "--project: {}: must be a GCP project id",
            first["path"].as_str()?
        );
        return Some(fail_with(
            call.json,
            "invalid_config",
            &message,
            Some(json!({"issues": bad})),
        ));
    }
    let names = |project: &str,
                 args: &[&str],
                 field: fn(&Value) -> Option<&Value>|
     -> Option<Vec<String>> {
        let mut argv = args.to_vec();
        argv.extend(["--project", project]);
        let rows = match gcloud::gcloud(project, &argv)? {
            Ok(out) => gcloud::json_list(&out)?.unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        Some(
            rows.iter()
                .filter_map(|r| {
                    field(r)?
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                })
                .collect(),
        )
    };
    let (mut clusters, mut services) = (Vec::new(), Vec::new());
    for project in &projects {
        clusters.extend(names(
            project,
            &["container", "clusters", "list", "--format", "json(name)"],
            |r| r.get("name"),
        )?);
        services.extend(names(
            project,
            &["run", "services", "list", "--format", "json(metadata.name)"],
            |r| r.get("metadata")?.get("name"),
        )?);
    }
    clusters.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    clusters.dedup();
    let suffixes: Vec<&str> = ENV_WORDS[1..]
        .iter()
        .copied()
        .filter(|s| services.iter().any(|name| name.ends_with(&format!("-{s}"))))
        .collect();
    let mut suggestions: Vec<Value> = clusters
        .iter()
        .map(|c| {
            let low = c.to_lowercase();
            let name = ENV_WORDS.iter().find(|w| low.contains(*w)).map_or(c.as_str(), |w| w);
            json!({"name": name, "filter": format!("resource.labels.cluster_name={}", quoted(c)), "from": format!("GKE cluster {c}")})
        })
        .collect();
    for s in &suffixes {
        let filter = format!("{RUN} AND resource.labels.service_name=~\"-{s}$\"");
        suggestions.push(
            json!({"name": s, "filter": filter, "from": format!("Cloud Run services ending -{s}")}),
        );
    }
    if !suffixes.is_empty() {
        let filter = format!(
            "{RUN} AND NOT resource.labels.service_name=~\"-({})$\"",
            suffixes.join("|")
        );
        suggestions.push(json!({"name": "prod", "filter": filter, "from": "Cloud Run services with no env suffix"}));
    }
    let rows: Vec<Vec<&str>> = suggestions
        .iter()
        .map(|s| {
            ["name", "filter", "from"]
                .iter()
                .map(|k| s[k].as_str().unwrap_or_default())
                .collect()
        })
        .collect();
    let text = if rows.is_empty() {
        "no GKE clusters or suffixed Cloud Run services found".into()
    } else {
        crate::columns::columns(&rows).join("\n")
    };
    Some(say_data(
        call.json,
        &json!({"suggestions": suggestions}),
        &text,
    ))
}
