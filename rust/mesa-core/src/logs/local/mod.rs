//! The local side of the Logs panel (logs/service.ts `logsService`): a project's log sources,
//! modules, log file paths, kept log files (log-files.ts), and `logs run`'s tee (tee.ts).

pub mod entries;
pub mod read;

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

/// source-id.ts `LIVE_MS`: how long a source may go without a line and still read as live.
const LIVE_MS: i64 = 60_000;
const SUGGESTED: usize = 20;
const MODULE_FILES: [&str; 4] = [
    "build.gradle",
    "build.gradle.kts",
    "pom.xml",
    "package.json",
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let flag = call.values.value("project");
    macro_rules! entry {
        ($given:expr) => {
            match crate::projects::registry::logs_entry(call, $given) {
                Ok(entry) => entry,
                Err(code) => return Some(code),
            }
        };
    }
    match call.name.as_str() {
        "logs modules" => {
            let entry = entry!(call.one("project"));
            // A registry entry's path is a string (registry.rs).
            let modules = match project_modules(entry["path"].as_str().unwrap_or_default()) {
                Ok(modules) => modules,
                Err(failure) => return Some(failure.answer(json)),
            };
            let text = if modules.is_empty() {
                "no modules".into()
            } else {
                modules.join("\n")
            };
            Some(say_data(json, &json!({"modules": modules}), &text))
        }
        "logs file" => {
            let entry = entry!(flag);
            let (path, made) = match file(
                call,
                &entry,
                call.arg("name"),
                !call.values.given("path-only"),
            ) {
                Ok(made) => made,
                Err(code) => return Some(code),
            };
            Some(say_data(json, &made, &path))
        }
        "logs run" => {
            let command = call.rest("command");
            if command.is_empty() {
                return Some(usage_error(json, "name the command to run after --"));
            }
            let entry = entry!(flag);
            let (path, mut made) = match file(call, &entry, call.arg("name"), true) {
                Ok(made) => made,
                Err(code) => return Some(code),
            };
            let argv = tee_argv(&path, command);
            made["exec"] = json!(argv);
            let text = format!("mesa: keeping this output for the Logs panel in {path}");
            let _ = say_data(json, &made, &text);
            exec(&argv)
        }
        "logs files" => {
            let entry = entry!(call.one("project"));
            let files: Vec<String> = strings(&entry["logFiles"]);
            let suggested = suggested(entry["path"].as_str().unwrap_or_default(), &files);
            let mut lines = files.clone();
            lines.extend(
                suggested
                    .iter()
                    .map(|p| format!("{p}  (suggested: mesa logs add {p})")),
            );
            let text = if lines.is_empty() {
                "no log files".into()
            } else {
                lines.join("\n")
            };
            Some(say_data(
                json,
                &json!({"files": files, "suggested": suggested}),
                &text,
            ))
        }
        "logs add" | "logs remove" => {
            let entry = entry!(flag);
            let path = match crate::shared::state::absolute(call.arg("path")) {
                Ok(path) => path,
                Err(failure) => return Some(failure.answer(json)),
            };
            let add = call.name == "logs add";
            if add && !std::fs::metadata(&path).is_ok_and(|m| m.is_file()) {
                return Some(fail(json, "not_found", &format!("no file at {path}")));
            }
            let name = entry["name"].as_str().unwrap_or_default();
            let files = match change_log_files(call, name, &path, add) {
                Ok(files) => files,
                Err(failure) => return Some(failure.answer(json)),
            };
            let text = if files.is_empty() && !add {
                "no log files kept".into()
            } else {
                files.join("\n")
            };
            Some(say_data(json, &json!({"files": files}), &text))
        }
        // "logs sources", the last name cli/dispatch.rs routes here.
        _ => {
            let entry = entry!(call.one("project"));
            let sources = match sources(call, &entry) {
                Ok(sources) => sources,
                Err(code) => return Some(code),
            };
            let rows: Vec<Vec<&str>> = sources
                .iter()
                .map(|s| {
                    ["id", "name", "detail"]
                        .iter()
                        .map(|k| s[k].as_str().unwrap_or_default())
                        .collect()
                })
                .collect();
            let text = if rows.is_empty() {
                "no running containers, server sessions or log files for this project".into()
            } else {
                crate::cli::columns::columns(&rows).join("\n")
            };
            Some(say_data(json, &json!({"sources": sources}), &text))
        }
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// log-files.ts `FILE_NAME`: `/^[A-Za-z0-9][\w.-]{0,99}$/`.
pub fn is_log_file_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.first().is_some_and(u8::is_ascii_alphanumeric)
        && b.len() <= 100
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}

/// service.ts `file`: where the project's service `name` keeps its output (its path, and the
/// answer), its folder made unless `make` is false (logFile, logFileName).
fn file(call: &Call, entry: &Value, name: &str, make: bool) -> Result<(String, Value), ExitCode> {
    if !is_log_file_name(name) || name.ends_with(".log") {
        let message = format!(
            "{name} is not a log file name: letters, digits, dots, dashes and underscores, without .log"
        );
        return Err(usage_error(call.json, &message));
    }
    let project = entry["name"].as_str().unwrap_or_default();
    let dir = format!(
        "{}/{project}",
        crate::profile::context::path_of(call, "serverLogs")
    );
    if make {
        use std::os::unix::fs::DirBuilderExt;
        if let Err(e) = std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
        {
            let message = crate::shared::state::node_error(&e, "mkdir", &dir);
            return Err(fail(call.json, "internal", &message));
        }
    }
    let path = format!("{dir}/{name}.log");
    let made = json!({"path": path, "source": format!("file:{name}")});
    Ok((path, made))
}

/// tee.ts `teeArgv`.
pub fn tee_argv(file: &str, command: &[String]) -> Vec<String> {
    let line: Vec<String> = command
        .iter()
        .map(|w| crate::shared::process::shell_word(w))
        .collect();
    let mut argv: Vec<String> = [
        "sh",
        "-c",
        r#"log=$1; line=$2; shift 2; umask 077; : >>"$log" && chmod 600 "$log"; [ -t 0 ] || exec </dev/null; if script --version >/dev/null 2>&1; then exec script -q -a -e -f -c "$line" "$log"; fi; exec script -q -a -F "$log" "$@""#,
        "sh",
        file,
    ]
    .map(str::to_owned)
    .to_vec();
    argv.push(line.join(" "));
    argv.extend(command.iter().cloned());
    argv
}

/// mesa.ts' `exec`: the process replaced by `/usr/bin/env env <argv>`, which finds it on PATH.
fn exec(argv: &[String]) -> Option<ExitCode> {
    Some(crate::shared::process::become_argv(argv))
}

/// modules.ts `projectModules`: top-level folders with a Gradle, Maven or npm build file.
fn project_modules(dir: &str) -> Result<Vec<String>, crate::cli::output::Failure> {
    let shown = dir;
    let dir = Path::new(dir);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let unlisted = |e: std::io::Error| {
        crate::cli::output::Failure::internal(crate::shared::state::node_error(
            &e, "scandir", shown,
        ))
    };
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(unlisted)? {
        let entry = entry.map_err(unlisted)?;
        // A name that is not UTF-8 reaches node mangled; no module is named so.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if entry.file_type().is_ok_and(|t| t.is_dir())
            && !name.starts_with('.')
            && name != "node_modules"
            && MODULE_FILES
                .iter()
                .any(|b| dir.join(&name).join(b).exists())
        {
            found.push(name);
        }
    }
    found.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Ok(found)
}

/// log-files.ts `suggestedLogFiles`: the checkout's gitignored `*.log` files outside node_modules.
// shortcut: git that cannot start, runs past 5 s, or prints non-UTF-8 is read as none, as core
// reads a failed run; a non-UTF-8 path would read differently in node.
fn suggested(dir: &str, known: &[String]) -> Vec<String> {
    let args = [
        "-C",
        dir,
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--",
        "*.log",
        ":(exclude,glob)**/node_modules/**",
    ];
    let Some(ran) = crate::shared::process::run("git", &args, 5).filter(|r| r.ok) else {
        return Vec::new();
    };
    ran.stdout
        .split('\n')
        .filter(|p| !p.is_empty())
        .map(|p| Path::new(dir).join(p).to_string_lossy().into_owned())
        .filter(|p| !known.contains(p))
        .take(SUGGESTED)
        .collect()
}

/// log-files.ts `changeLogFiles` through `updateRegistry`: the list the project has after.
fn change_log_files(
    call: &Call,
    name: &str,
    path: &str,
    add: bool,
) -> Result<Vec<String>, crate::cli::output::Failure> {
    let registry = crate::profile::context::path_of(call, "registry");
    crate::projects::registry::change_registry(Path::new(&registry), |entries| {
        let mut files = Vec::new();
        for entry in entries.iter_mut().filter(|e| e["name"] == name) {
            let mut kept: Vec<String> = strings(&entry["logFiles"]);
            kept.retain(|f| f != path);
            if add {
                kept.push(path.to_owned());
            }
            // RegistrySchema keeps each entry an object.
            if let Some(map) = entry.as_object_mut() {
                map.shift_remove("logFiles");
                if !kept.is_empty() {
                    map.insert("logFiles".into(), json!(kept));
                }
            }
            files = kept;
        }
        Ok(files)
    })?
}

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
        assert!(is_log_file_name("a.b-c_d") && !is_log_file_name("-a") && !is_log_file_name("a/b"));
    }
}
