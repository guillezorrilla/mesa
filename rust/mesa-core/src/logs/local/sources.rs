//! Where a project's lines can come from (logs/sources.ts): its sessions' windows, containers and log
//! files, each with its state and last line.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::fail;
use crate::logs::local::files::{is_log_file_name, strings};

/// source-id.ts `LIVE_MS`: how long a source may go without a line and still read as live.
const LIVE_MS: i64 = 60_000;

/// log-files.ts `changedAt`: when a file last changed, as an ISO time; null when it is gone.
fn changed_at(path: &Path) -> Value {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = std::fs::metadata(path) else {
        return Value::Null;
    };
    json!(crate::shared::state::iso(
        meta.mtime() * 1000 + meta.mtime_nsec() / 1_000_000
    ))
}

/// log-files.ts `stateAt`: live with a line in the last minute, else quiet.
fn state_at(last: &Value, now: i64) -> &'static str {
    match last
        .as_str()
        .and_then(crate::shared::formats::schema::iso_ms)
    {
        Some(at) if now - at < LIVE_MS => "live",
        _ => "quiet",
    }
}

fn source(kind: &str, id: &str, name: &str, detail: &str, state: &str, last: Value) -> Value {
    json!({"id": format!("{kind}:{id}"), "kind": kind, "name": name, "detail": detail,
        "state": state, "lastLine": last})
}

/// sources.ts `EXITED_LATELY`: `Exited (<n>) <within the hour> ago`.
fn exited_lately(status: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let Some((code, rest)) = status
        .strip_prefix("Exited (")
        .and_then(|r| r.split_once(") "))
    else {
        return false;
    };
    let Some(age) = rest.strip_suffix(" ago") else {
        return false;
    };
    let unit = |one: &str| {
        age.split_once(' ')
            .is_some_and(|(n, u)| digits(n) && (u == one || u.strip_suffix('s') == Some(one)))
    };
    digits(code)
        && (age == "Less than a second"
            || age == "About a minute"
            || unit("second")
            || unit("minute"))
}

/// sources.ts `containers`: running ones and those that exited within the hour, from `docker ps`.
fn containers(now: i64) -> Vec<Value> {
    let format = "{{.Names}}\t{{.Image}}\t{{.Status}}\t{{.State}}";
    let args = [
        "ps",
        "--all",
        "--filter",
        "status=running",
        "--filter",
        "status=exited",
        "--format",
        format,
    ];
    let Some(ps) = crate::shared::process::run("docker", &args, 5).filter(|r| r.ok) else {
        return Vec::new();
    };
    ps.stdout
        .split('\n')
        .filter_map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            let col = |i: usize| cols.get(i).copied();
            let (name, status, state) = (cols[0], col(2).unwrap_or(""), col(3));
            if name.is_empty() || !(state == Some("running") || exited_lately(status)) {
                return None;
            }
            let last = last_docker_line(name);
            let state = if state == Some("running") {
                state_at(&last, now)
            } else {
                "stopped"
            };
            let detail = format!("{}, {status}", col(1).unwrap_or(""));
            Some(source("docker", name, name, &detail, state, last))
        })
        .collect()
}

/// sources.ts `lastDockerLine`: `docker logs --timestamps --tail 1` through sh.
fn last_docker_line(name: &str) -> Value {
    let args = [
        "-c",
        "exec docker logs \"$@\" 2>&1",
        "sh",
        "--timestamps",
        "--tail",
        "1",
        name,
    ];
    let stamp = crate::shared::process::run("sh", &args, 5)
        .filter(|r| r.ok)
        .and_then(|r| {
            crate::shared::formats::schema::js_trim(&r.stdout)
                .split(' ')
                .next()
                .map(str::to_owned)
        });
    match stamp {
        Some(s) if crate::shared::formats::schema::iso_ms(&s).is_some() => json!(s),
        _ => Value::Null,
    }
}

/// sources.ts `logSources`: containers, sessions, the project's log files, then the kept ones.
pub fn sources(call: &Call, entry: &Value) -> Result<Vec<Value>, ExitCode> {
    let project = entry["name"].as_str().unwrap_or_default();
    let now = crate::shared::state::now_ms();
    let mut found = containers(now);
    let sessions = crate::profile::context::path_of(call, "sessions");
    let records = match crate::sessions::record::store::listed(Path::new(&sessions)) {
        Ok(records) => records,
        Err(failure) => return Err(failure.answer(call.json)),
    };
    let logs = crate::profile::context::path_of(call, "logs");
    for r in &records {
        // A record that reads has a string id.
        let id = r.get("id").and_then(Value::as_str).unwrap_or_default();
        let log = Path::new(&logs).join(format!("{id}.log"));
        let ended = r.get("endedAt").is_some_and(|e| !e.is_null() && e != "");
        let field = |k: &str| r.get(k).and_then(Value::as_str);
        if field("project") != Some(project)
            || field("agent") != Some("terminal")
            || ended
            || !log.exists()
        {
            continue;
        }
        let last = changed_at(&log);
        let detail = format!("terminal session {id}");
        let title = crate::sessions::record::store::title(&Value::Object(r.clone()), id);
        found.push(source(
            "session",
            id,
            &title,
            &detail,
            state_at(&last, now),
            last,
        ));
    }
    let dir = Path::new(&crate::profile::context::path_of(call, "serverLogs")).join(project);
    if dir.exists() {
        let mut files = Vec::new();
        let shown = dir.display().to_string();
        let listed = match std::fs::read_dir(&dir) {
            Ok(listed) => listed.collect::<Result<Vec<_>, _>>(),
            Err(e) => Err(e),
        };
        let listed = match listed {
            Ok(listed) => listed,
            Err(e) => {
                let message = crate::shared::state::node_error(&e, "scandir", &shown);
                return Err(fail(call.json, "internal", &message));
            }
        };
        for f in listed {
            // A name that is not UTF-8 reaches node mangled, which FILE_NAME does not match.
            let Ok(name) = f.file_name().into_string() else {
                continue;
            };
            if let Some(stem) = name.strip_suffix(".log").filter(|s| is_log_file_name(s)) {
                files.push((stem.to_owned(), changed_at(&dir.join(&name))));
            }
        }
        // `(b.lastLine ?? '').localeCompare(a.lastLine ?? '')` over ISO times: plain order.
        files.sort_by(|a, b| b.1.as_str().unwrap_or("").cmp(a.1.as_str().unwrap_or("")));
        for (name, last) in files {
            found.push(source(
                "file",
                &name,
                &name,
                "log file",
                state_at(&last, now),
                last,
            ));
        }
    }
    for path in strings(&entry["logFiles"]) {
        let last = changed_at(Path::new(&path));
        // path.basename: the last part, trailing slashes dropped.
        let base = path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        let detail = if last.is_null() {
            format!("{path} (not there)")
        } else {
            path.clone()
        };
        found.push(source(
            "file",
            &path,
            &base,
            &detail,
            state_at(&last, now),
            last,
        ));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exited_within_the_hour() {
        for s in [
            "Exited (0) Less than a second ago",
            "Exited (1) 5 minutes ago",
            "Exited (137) About a minute ago",
            "Exited (0) 1 second ago",
            "Exited (2) 1 minute ago",
        ] {
            assert!(exited_lately(s), "{s}");
        }
        for s in [
            "Exited (0) About an hour ago",
            "Exited (0) 2 hours ago",
            "Up 5 minutes",
            "Exited (x) 5 minutes ago",
            "Exited (0) 5 minutess ago",
        ] {
            assert!(!exited_lately(s), "{s}");
        }
    }
}
