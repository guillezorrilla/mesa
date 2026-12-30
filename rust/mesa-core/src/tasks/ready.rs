//! `mesa worker <project> --ready [--graph <name>] [--max 4]`: every ready task the caller coordinates
//! started at once, each through `mesa worker <project> --task <id>` run as its own process (so its
//! claim, tasks/start.rs, starts each task once however many calls race), and one short line per
//! task back: the task, its worker and branch, or why it did not start. Exits 1 when any failed.

use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::sessions::board::successors::Coordinates;
use crate::tasks::file::{settle, with_gates};

/// MAX_STARTS: how many --ready starts at once without --max.
const MAX_STARTS: usize = 4;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let Some(project) = call.one("project") else {
        return Some(usage_error(
            json,
            "say which project: mesa worker <project> --ready",
        ));
    };
    let max = match call.values.value("max").map(str::parse::<usize>) {
        None => MAX_STARTS,
        Some(Ok(n)) if n > 0 => n,
        Some(_) => return Some(usage_error(json, "--max takes a whole number above 0")),
    };
    let coordinator = match coordinator(call) {
        Ok(c) => c,
        Err(failure) => return Some(failure.answer(json)),
    };
    let file = crate::profile::context::path_of(call, "tasks");
    let ready = match ready(
        call,
        Path::new(&file),
        &coordinator,
        call.values.value("graph"),
    ) {
        Ok(ids) => ids,
        Err(failure) => return Some(failure.answer(json)),
    };
    let me = crate::shared::self_path::me()?;
    let profile = crate::profile::context::current(call);
    // Every start runs at once; each answers on its own stdout.
    let children: Vec<(String, Option<std::process::Child>)> = ready
        .into_iter()
        .take(max)
        .map(|id| {
            let mut args: Vec<String> = me[1..].to_vec();
            args.extend(
                [
                    "--profile",
                    &profile,
                    "worker",
                    project,
                    "--task",
                    &id,
                    "--json",
                    "--parent",
                    &coordinator,
                ]
                .map(str::to_owned),
            );
            for flag in ["agent", "model", "effort", "view"] {
                if let Some(v) = call.values.value(flag) {
                    args.extend([format!("--{flag}"), v.to_owned()]);
                }
            }
            let child = Command::new(&me[0])
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .ok();
            (id, child)
        })
        .collect();
    let rows: Vec<Value> = children
        .into_iter()
        .map(|(id, child)| {
            let said = child
                .and_then(|c| c.wait_with_output().ok())
                .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok());
            row(&id, said.as_ref())
        })
        .collect();
    let failed = rows.iter().any(|r| r.get("error").is_some());
    let next = if rows.is_empty() {
        "mesa tasks --ready"
    } else if failed {
        "fix what refused, then mesa worker <project> --ready again"
    } else {
        crate::sessions::start::open::WORKER_NEXT
    };
    let mut lines: Vec<String> = rows.iter().map(line).collect();
    if rows.is_empty() {
        lines.push("no ready task to start".to_owned());
    }
    lines.push(format!("next: {next}"));
    let code = say_data(
        json,
        &json!({"started": rows, "next": next}),
        &lines.join("\n"),
    );
    Some(if failed { ExitCode::from(1) } else { code })
}

/// The caller's session (its Mesa window), else --parent.
fn coordinator(call: &Call) -> Result<String, Failure> {
    if let Some(p) = call.values.value("parent") {
        return Ok(p.to_owned());
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    let profile = crate::profile::context::current(call);
    let caller =
        crate::sessions::record::store::caller(&profile, Path::new(&dir)).and_then(|(r, _)| r);
    caller
        .and_then(|r| r.get("id")?.as_str().map(str::to_owned))
        .ok_or_else(|| {
            Failure::new(
                "usage",
                "mesa worker --ready runs inside a Mesa window; outside one pass --parent <id>",
            )
        })
}

/// The ready tasks `coordinator` plans, in `graph` when given, oldest first.
fn ready(
    call: &Call,
    file: &Path,
    coordinator: &str,
    graph: Option<&str>,
) -> Result<Vec<String>, Failure> {
    let (tasks, gates) = crate::tasks::commands::peek(file)?;
    let tasks = settle(call, tasks)?;
    let coordinates = Coordinates::of(call, coordinator)?;
    let selected = |t: &Value| coordinates.task(t) && graph.is_none_or(|g| t["graph"] == g);
    let tasks = super::verification::for_ready(call, with_gates(&tasks, &gates), selected);
    let selected = tasks.into_iter().filter(selected).collect();
    Ok(crate::bots::items::findings::ready(call, selected)?
        .into_iter()
        .filter_map(|t| t["id"].as_str().map(str::to_owned))
        .collect())
}

/// One task's start as the list shows it: its worker and branch, or its error.
fn row(id: &str, said: Option<&Value>) -> Value {
    match said {
        Some(s) if s["ok"] == true => {
            let d = &s["data"];
            json!({"task": id, "state": "running", "worker": d["worker"], "branch": d["branch"]})
        }
        Some(s) => {
            json!({"task": id, "state": "ready", "error": s["error"]["message"].as_str().unwrap_or("it did not start")})
        }
        None => json!({"task": id, "state": "ready", "error": "its start gave no answer"}),
    }
}

fn line(r: &Value) -> String {
    let s = |k: &str| r[k].as_str().unwrap_or_default().to_owned();
    match r.get("error") {
        Some(_) => format!("{}  {}  refused: {}", s("task"), s("state"), s("error")),
        None => format!(
            "{}  {}  {}  {}",
            s("task"),
            s("state"),
            s("worker"),
            s("branch")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_start_is_one_short_line_and_a_failed_one_says_why() {
        let started =
            json!({"ok": true, "data": {"worker": "a1b2c3d4", "branch": "session/calm-cove-a1"}});
        let refused = json!({"ok": false, "error": {"code": "usage", "message": "task t-b is running, not ready"}});
        let rows = [
            row("t-a", Some(&started)),
            row("t-b", Some(&refused)),
            row("t-c", None),
        ];
        let lines: Vec<String> = rows.iter().map(line).collect();
        assert_eq!(
            lines,
            [
                "t-a  running  a1b2c3d4  session/calm-cove-a1",
                "t-b  ready  refused: task t-b is running, not ready",
                "t-c  ready  refused: its start gave no answer",
            ]
        );
    }
}
