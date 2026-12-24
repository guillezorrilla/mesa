//! A log source's entries (logs/read.ts `readEntries`) as `mesa logs <source>` prints them, and a
//! request's lines across a project's sources (logs/request.ts `requestLines`, `mesa logs request`).

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::logs::local::entries::{RawLine, at_least, entry_text, parse_log, request_ids};

const DEFAULT_TAIL: usize = 200;
/// How many raw lines a filtered read looks at, at least (`LOOK`); a request reads as many.
const LOOK: usize = 2000;
/// Bytes per line a file tail reads first (`LINE_BYTES`).
const LINE_BYTES: usize = 200;

/// Why a read failed: core's MesaError, or an answer already printed (the project's own check).
enum Failed {
    Mesa(&'static str, String),
    Printed(ExitCode),
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    match call.name.as_str() {
        "logs" => {
            let source = call.arg("source");
            let tail = match call.values.value("tail") {
                Some(v) => match crate::sessions::record::lookups::whole(v) {
                    Some(n) => usize::try_from(n).unwrap_or(usize::MAX),
                    None => {
                        let message = format!("--tail must be a whole number, not {v}");
                        return Some(fail(json, "usage", &message));
                    }
                },
                None => DEFAULT_TAIL,
            };
            let level = call.values.value("level");
            if let Some(level) = level.filter(|l| !crate::logs::local::entries::LEVELS.contains(l))
            {
                let message =
                    format!("--level must be one of error, warn, info, debug, not {level}");
                return Some(fail(json, "usage", &message));
            }
            let project =
                || crate::projects::registry::logs_entry(call, call.values.value("project"));
            let since = call.values.value("since");
            let entries = match read_entries(call, source, tail, level, since, &project)? {
                Ok((entries, _)) => entries,
                Err(Failed::Mesa(code, message)) => return Some(fail(json, code, &message)),
                Err(Failed::Printed(code)) => return Some(code),
            };
            let lines: Vec<String> = entries.iter().map(entry_text).collect();
            let text = if lines.is_empty() {
                format!("no entries in {source}")
            } else {
                lines.join("\n")
            };
            Some(say_data(
                json,
                &json!({"source": source, "entries": entries}),
                &text,
            ))
        }
        // "logs request", the other name cli/dispatch.rs routes here.
        _ => request(call),
    }
}

/// `readEntries`: the last `tail` entries at `level` or worse since `since`, and whether the source may
/// hold older ones than those looked at. `project` names a `file:` source's project.
fn read_entries(
    call: &Call,
    source: &str,
    tail: usize,
    level: Option<&str>,
    since: Option<&str>,
    project: &dyn Fn() -> Result<Value, ExitCode>,
) -> Option<Result<(Vec<Value>, bool), Failed>> {
    let since = match since {
        None => None,
        Some(s) => match crate::logs::cloud::since::since_time(s, crate::shared::state::now_ms()) {
            Ok(iso) => Some(crate::shared::formats::schema::iso_ms(&iso)?),
            Err((code, message, _)) => return Some(Err(Failed::Mesa(code, message))),
        },
    };
    let look = if level.is_some() || since.is_some() {
        tail.max(LOOK)
    } else {
        tail.saturating_mul(2)
    };
    let raw = match raw_lines(call, source, project, look)? {
        Ok(raw) => raw,
        Err(failed) => return Some(Err(failed)),
    };
    let mut entries = Vec::new();
    for entry in parse_log(&raw)? {
        let timed = match (since, entry["time"].as_str()) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(at), Some(time)) => {
                crate::logs::cloud::since::date_parse(time).is_some_and(|t| t >= at)
            }
        };
        if timed && at_least(&entry, level) {
            entries.push(entry);
        }
    }
    let found = entries.len();
    let kept = if tail == 0 {
        Vec::new()
    } else {
        entries.split_off(found.saturating_sub(tail))
    };
    let truncated = raw.len() >= look || kept.len() < found;
    Some(Ok((kept, truncated)))
}

/// docker.ts `CONTAINER_NAME`: `/^[A-Za-z0-9][\w.-]*$/`.
fn container_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.first().is_some_and(u8::is_ascii_alphanumeric)
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(c))
}

/// `rawLines`: at least the last `lines` raw lines of `source`.
fn raw_lines(
    call: &Call,
    source: &str,
    project: &dyn Fn() -> Result<Value, ExitCode>,
    lines: usize,
) -> Option<Result<Vec<RawLine>, Failed>> {
    let mesa = |code, message: String| Some(Err(Failed::Mesa(code, message)));
    let parsed = source
        .split_once(':')
        .filter(|(k, n)| !k.is_empty() && !n.is_empty());
    match parsed {
        Some(("docker", name)) if container_name(name) => Some(docker_lines(name, lines)?),
        Some(("session", id)) => {
            if crate::profile::context::is_foreign_id(id) {
                return mesa("not_found", format!("{id}: session not managed by mesa"));
            }
            if !crate::profile::context::has_record(call, id)? {
                return mesa("not_found", format!("no session {id}"));
            }
            crate::sessions::record::store::get(
                Path::new(&crate::profile::context::path_of(call, "sessions")),
                id,
            )?;
            let logs = crate::profile::context::path_of(call, "logs");
            match crate::agents::reading::run_result::output_tail(&logs, id, Some(lines)) {
                Some(text) => Some(Ok(text
                    .into_iter()
                    .map(|text| RawLine { text, time: None })
                    .collect())),
                None => mesa("not_found", format!("session {id} has no output log")),
            }
        }
        Some(("file", name)) => {
            let entry = match project() {
                Ok(entry) => entry,
                Err(code) => return Some(Err(Failed::Printed(code))),
            };
            let named = entry["name"].as_str()?;
            // log-files.ts `keptAnywhere`: a path is one of the files the project keeps.
            let anywhere = name.starts_with('/');
            let kept = entry["logFiles"]
                .as_array()
                .is_some_and(|f| f.iter().any(|p| p == name));
            if anywhere && !kept {
                return mesa(
                    "usage",
                    format!("{name} is not one of project {named}'s log files"),
                );
            }
            let file = if anywhere {
                name.to_owned()
            } else {
                if !crate::logs::local::files::is_log_file_name(name) || name.ends_with(".log") {
                    return mesa(
                        "usage",
                        format!(
                            "{name} is not a log file name: letters, digits, dots, dashes and underscores, without .log"
                        ),
                    );
                }
                format!(
                    "{}/{named}/{name}.log",
                    crate::profile::context::path_of(call, "serverLogs")
                )
            };
            if !Path::new(&file).exists() {
                return mesa(
                    "not_found",
                    format!("no log file {name} in project {named}"),
                );
            }
            let mut bytes = (lines.saturating_mul(LINE_BYTES)).max(64 * 1024);
            loop {
                let (read, truncated) = tail_lines(&file, bytes)?;
                if !truncated || read.len() >= lines {
                    let from = if lines == 0 {
                        0
                    } else {
                        read.len().saturating_sub(lines)
                    };
                    let text = |l: &String| {
                        terminal_line(l)
                            .trim_end_matches(crate::shared::formats::schema::is_js_space)
                            .to_owned()
                    };
                    return Some(Ok(read[from..]
                        .iter()
                        .map(|l| RawLine {
                            text: text(l),
                            time: None,
                        })
                        .collect()));
                }
                bytes = bytes.saturating_mul(2);
            }
        }
        _ => mesa(
            "usage",
            format!("{source} is not a log source: docker:<name>, session:<id> or file:<name>"),
        ),
    }
}

/// A container's last `lines` lines (`dockerLines`), each split into docker's stamp and its text.
fn docker_lines(name: &str, lines: usize) -> Option<Result<Vec<RawLine>, Failed>> {
    let count = lines.to_string();
    let args = [
        "-c",
        "exec docker logs \"$@\" 2>&1",
        "sh",
        "--timestamps",
        "--tail",
        &count,
        name,
    ];
    // A timeout is the runner's own wording: the original's.
    let ran = crate::shared::process::run("sh", &args, 10)?;
    if !ran.ok {
        let detail = match crate::shared::formats::schema::js_trim(&ran.stdout) {
            "" => format!("Command failed: sh {}", args.join(" ")),
            text => text.to_owned(),
        };
        let message = format!("could not read docker logs of {name}: {detail}");
        return Some(Err(Failed::Mesa("not_found", message)));
    }
    let text = ran.stdout.strip_suffix('\n').unwrap_or(&ran.stdout);
    Some(Ok(text.split('\n').map(stamped).collect()))
}

/// read.ts `stamped`: `<RFC 3339 time> <text>`.
fn stamped(line: &str) -> RawLine {
    let b = line.as_bytes();
    let shape = b.len() >= 11
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[7] == b'-'
        && b[8..10].iter().all(u8::is_ascii_digit)
        && b[10] == b'T';
    match line.find(' ').filter(|at| shape && *at > 0) {
        Some(at) => RawLine {
            text: line[at + 1..].to_owned(),
            time: Some(line[..at].to_owned()),
        },
        None => RawLine {
            text: line.to_owned(),
            time: None,
        },
    }
}

/// file-tail.ts `tailLines`: the lines in the last `bytes` of `file`, a partial first one dropped,
/// and whether the read began past the start.
fn tail_lines(file: &str, bytes: usize) -> Option<(Vec<String>, bool)> {
    let mut f = std::fs::File::open(file).ok()?;
    let size = f.metadata().ok()?.len();
    let start = size.saturating_sub(bytes as u64);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buffer = Vec::new();
    f.take(size - start).read_to_end(&mut buffer).ok()?;
    let mut lines: Vec<String> = String::from_utf8_lossy(&buffer)
        .split('\n')
        .map(str::to_owned)
        .collect();
    if start > 0 {
        lines.remove(0);
    }
    Some((lines, start > 0))
}

/// terminal-line.ts `terminalLine`: each backspace erases the character before it, then escape
/// sequences go.
fn terminal_line(line: &str) -> String {
    if !line.contains('\u{8}') && !line.contains('\u{1b}') {
        return line.to_owned();
    }
    let mut kept: Vec<char> = Vec::new();
    for c in line.chars() {
        if c == '\u{8}' {
            kept.pop();
        } else {
            kept.push(c);
        }
    }
    crate::sessions::window::terminal_text::plain_text(&kept.into_iter().collect::<String>())
}

/// `mesa logs request <id>` (service.ts `request`, `requestLines`).
fn request(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("id")?;
    let entry = match crate::projects::registry::logs_entry(call, call.values.value("project")) {
        Ok(entry) => entry,
        Err(code) => return Some(code),
    };
    let sources = match crate::logs::local::sources::sources(call, &entry) {
        Ok(sources) => sources,
        Err(code) => return Some(code),
    };
    let sources: Vec<String> = sources
        .iter()
        .filter_map(|s| s["id"].as_str().map(str::to_owned))
        .collect();
    let project = || Ok(entry.clone());
    // Promise.all: a docker read waits on docker, so the reads that need no process settle first.
    // shortcut: docker reads are taken as settling in source order; a slow container can come
    // later in JS. Order them by finish time if a request across many containers needs it.
    let docker = |s: &String| s.strip_prefix("docker:").is_some_and(container_name);
    let order: Vec<usize> = (0..sources.len())
        .filter(|i| !docker(&sources[*i]))
        .chain((0..sources.len()).filter(|i| docker(&sources[*i])))
        .collect();
    let mut reads = vec![Vec::new(); sources.len()];
    let (mut truncated, mut failed) = (Vec::new(), Vec::new());
    for at in order {
        let source = &sources[at];
        match read_entries(call, source, LOOK, None, None, &project)? {
            Ok((entries, cut)) => {
                if cut {
                    truncated.push(source.clone());
                }
                reads[at] = entries
                    .into_iter()
                    .filter(|e| {
                        request_ids(e["message"].as_str().unwrap_or_default())
                            .iter()
                            .any(|r| r == id)
                    })
                    .collect();
            }
            Err(Failed::Mesa(_, message)) => {
                failed.push(json!({"source": source, "message": message}))
            }
            Err(Failed::Printed(_)) => return None,
        }
    }
    let mut timed = Vec::new();
    for (at, entries) in reads.into_iter().enumerate() {
        let mut stamps = Vec::new();
        for e in &entries {
            stamps.push(match e["time"].as_str().filter(|t| !t.is_empty()) {
                Some(t) => crate::logs::cloud::since::date_parse(&t.replacen(',', ".", 1)),
                None => None,
            });
        }
        let mut last = stamps
            .iter()
            .flatten()
            .next()
            .map_or(f64::NEG_INFINITY, |t| *t as f64);
        for (mut e, stamp) in entries.into_iter().zip(stamps) {
            if let Some(t) = stamp {
                last = t as f64;
            }
            e["source"] = json!(sources[at]);
            timed.push((e, last));
        }
    }
    timed.sort_by(|a, b| a.1.total_cmp(&b.1));
    let entries: Vec<Value> = timed.into_iter().map(|(e, _)| e).collect();
    let mut lines: Vec<String> = entries
        .iter()
        .map(|e| {
            format!(
                "{} {}",
                e["source"].as_str().unwrap_or_default(),
                entry_text(e)
            )
        })
        .collect();
    if lines.is_empty() {
        lines.push(format!("no lines name request {id}"));
    }
    lines.extend(
        truncated
            .iter()
            .map(|s| format!("older lines of {s} not searched")),
    );
    lines.extend(failed.iter().map(|f| {
        format!(
            "could not read {}: {}",
            f["source"].as_str().unwrap_or_default(),
            f["message"].as_str().unwrap_or_default()
        )
    }));
    let data = json!({"id": id, "sources": sources, "entries": entries, "truncated": truncated, "failed": failed});
    Some(say_data(json, &data, &lines.join("\n")))
}
