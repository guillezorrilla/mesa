//! A share's bundle, version 1 (ADR-0041): one session's conversation, steps and Session diff as JSON,
//! redacted, and what is counted in one. opening/received.rs reads one that anyone may have written.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::UNPACKED_MAX;
use super::clean::Cleaner;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub(in crate::sessions::share) const VERSION: u64 = 1;
/// How much of its transcript's end a share reads.
/// shortcut: a longer transcript is shared without its start, and `older` says so.
const TRANSCRIPT_MAX: u64 = 256 << 20;
/// A slash command's output is the one raw output a share holds.
const OUTPUT_MAX: usize = 2_000;

/// What a person leaves out of a share.
pub(in crate::sessions::share) struct Parts {
    pub diff: bool,
    /// The newest turns alone.
    pub last: Option<usize>,
}

pub(super) struct Made {
    pub bundle: Value,
    /// How many keys redaction replaced.
    pub replaced: usize,
    /// Why the Session diff is not in it, when it was wanted.
    pub warning: Option<String>,
    /// How many turns the session has, with those `--last` leaves out.
    pub all_turns: usize,
}

/// The bundle of session `id`; `Err` when refused, printed.
pub(super) fn make(call: &Call, id: &str, parts: &Parts) -> Result<Made, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let usage = |message: String| Err(refuse(Failure::usage(message)));
    let config = crate::profile::config::loaded(call)?;
    let sessions = crate::profile::context::path_of(call, "sessions");
    let record =
        crate::sessions::record::store::record(Path::new(&sessions), id).map_err(refuse)?;
    let text = |k: &str| record.get(k).and_then(Value::as_str);
    // A resume leaves earlier records pointing at the same growing transcript.
    let private = match text("agentSessionId").filter(|id| !id.is_empty()) {
        Some(native) => crate::sessions::record::store::listed(Path::new(&sessions))
            .map_err(refuse)?
            .iter()
            .any(|other| {
                other.contains_key("pinContext")
                    && other["agent"] == record["agent"]
                    && other.get("agentSessionId").is_some_and(|id| id == native)
            }),
        None => false,
    };
    if private || record.contains_key("pinContext") {
        return usage(format!(
            "session {id} received private task decisions and cannot be shared"
        ));
    }
    if text("kind") == Some("run") {
        return usage(format!(
            "session {id} is a skill's run, not a conversation: it cannot be shared"
        ));
    }
    let chat =
        crate::sessions::native::chat::chat_of(call, &record, id, usize::MAX, TRANSCRIPT_MAX)?;
    if let Some(why) = chat.unavailable {
        return usage(format!("session {id} cannot be shared: {why}"));
    }
    let clean = Cleaner::new(
        crate::profile::context::home(),
        crate::profile::config::secrets(&config),
    );
    if !chat.messages.iter().any(|m| m["from"] != "steps") {
        return usage(format!("session {id} has nothing said in it to share"));
    }
    // Only what leaves is redacted, and counted: a long session's last turns are quick to measure.
    let from = parts
        .last
        .map_or(0, |last| last_turns(&chat.messages, last));
    let messages: Vec<Value> = chat.messages[from..]
        .iter()
        .filter_map(|m| message(m, &clean))
        .collect();
    let project =
        crate::sessions::record::store::project_label(text("project").unwrap_or_default());
    let title = crate::sessions::record::store::title(&Value::Object(record.clone()), project);
    let model = text("model").or_else(|| record.get("context")?["model"].as_str());
    let mut warning = None;
    let mut diff = Value::Null;
    if parts.diff && text("project") != Some(crate::sessions::record::store::GENERAL_PROJECT) {
        let read = || {
            Some(crate::sessions::diff::read(
                call,
                id,
                None,
                &Default::default(),
            ))
        };
        match crate::phone::answer::changes::quiet(read, "the session's diff") {
            Ok((data, patch)) if patch.len() <= UNPACKED_MAX => {
                diff = changes(&data, &patch, &clean)
            }
            Ok(_) => {
                return usage(format!(
                    "the diff of session {id} is over 20 MB: leave it out with --no-diff"
                ));
            }
            Err(why) => warning = Some(format!("shared without its diff: {why}")),
        }
    }
    let turns = turns(&messages);
    let bundle = json!({
        "version": VERSION,
        "title": clean.cut(&title),
        "project": clean.text(project),
        "repository": repository(call, text("project"), &clean),
        "agent": text("agent"),
        "model": model,
        "startedAt": text("startedAt"),
        "endedAt": text("endedAt"),
        "turns": turns,
        "older": chat.more || from > 0,
        "messages": messages,
        "diff": diff,
    });
    Ok(Made {
        bundle,
        replaced: clean.replaced(),
        warning,
        all_turns: self::turns(&chat.messages),
    })
}

/// The address of `project`'s repository, when it has one and no key is in it.
fn repository(call: &Call, project: Option<&str>, clean: &Cleaner) -> Option<String> {
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry(Path::new(&registry))?;
    let entry = registry.iter().find(|e| e["name"].as_str() == project)?;
    crate::git::remote::address(entry["path"].as_str()?).filter(|a| clean.text(a) == *a)
}

/// One chat item as a share has it: who said what and when, or a run of steps by their lines and the
/// files they edited.
fn message(m: &Value, clean: &Cleaner) -> Option<Value> {
    let from = m["from"].as_str()?;
    let mut out = json!({
        "from": from,
        "at": m["at"].as_str(),
        "text": clean.cut(m["text"].as_str().unwrap_or_default()),
    });
    if let Some(output) = m["output"].as_str() {
        let output = clean.text(output);
        out["output"] = json!(output.chars().take(OUTPUT_MAX).collect::<String>());
    }
    if let Some(steps) = m["steps"].as_array() {
        out["steps"] = steps
            .iter()
            .map(|s| {
                let line = clean.cut(s["line"].as_str().unwrap_or_default());
                json!({"line": line, "status": s["status"]})
            })
            .collect();
    }
    if let Some(edits) = m["edits"].as_array() {
        out["edits"] = edits
            .iter()
            .map(|e| {
                let path = clean.text(e["path"].as_str().unwrap_or_default());
                json!({"path": path, "added": e["added"], "removed": e["removed"]})
            })
            .collect();
    }
    Some(out)
}

fn starts_turn(message: &Value) -> bool {
    matches!(message["from"].as_str(), Some("you" | "command"))
}

/// How many turns `messages` holds: what the person said, each with all that follows it.
pub(in crate::sessions::share) fn turns(messages: &[Value]) -> usize {
    messages.iter().filter(|m| starts_turn(m)).count().max(1)
}

/// Where the newest `last` turns start.
fn last_turns(messages: &[Value], last: usize) -> usize {
    let starts = messages.iter().enumerate().filter(|(_, m)| starts_turn(m));
    let starts: Vec<usize> = starts.map(|(at, _)| at).collect();
    starts
        .len()
        .checked_sub(last)
        .filter(|skipped| *skipped > 0)
        .map_or(0, |skipped| starts[skipped])
}

/// The Session diff: its files, and its patch without env files and changes git does not show.
fn changes(data: &Value, patch: &str, clean: &Cleaner) -> Value {
    let parts = crate::git::patch_files::patch_files(patch);
    let mut files = Vec::new();
    let mut kept = String::new();
    for part in &parts {
        let row = part.row();
        let mut file = json!({"path": clean.text(&part.path), "added": row["added"], "removed": row["removed"]});
        if env_file(&part.lines) || unshown(&part.lines) {
            file["leftOut"] = json!(true);
        } else {
            kept.push_str(&part.lines.join("\n"));
            kept.push('\n');
        }
        files.push(file);
    }
    json!({
        "base": data["base"].as_str().map(|name| clean.text(name)),
        "branch": data["branch"].as_str().map(|name| clean.text(name)),
        "files": files,
        "patch": clean.text(&kept),
    })
}

/// Whether a file's part of a patch says why its change is not shown (binary, too large).
fn unshown(lines: &[String]) -> bool {
    let last = lines.last().map_or("", String::as_str);
    let after = lines.iter().skip_while(|l| !l.starts_with("+++ ")).count();
    !lines.iter().any(|l| l.starts_with("@@")) && (last.starts_with("Binary files ") || after > 1)
}

/// Whether a file's part of a patch names an env file in its header.
fn env_file(lines: &[String]) -> bool {
    let header = lines.iter().take_while(|l| !l.starts_with("@@"));
    header
        .flat_map(|l| l.split(['/', ' ', '"', '\t']))
        .map(str::to_ascii_lowercase)
        .any(|name| {
            let example = [".example", ".sample", ".template"];
            (name == ".env" || name.starts_with(".env.") || name.ends_with(".env"))
                && !example.iter().any(|end| name.ends_with(end))
        })
}

/// How many commands, reads and edits the bundle names.
pub(super) fn steps(bundle: &Value) -> usize {
    let messages = bundle["messages"].as_array().into_iter().flatten();
    messages
        .filter_map(|m| m["steps"].as_array().map(Vec::len))
        .sum()
}

/// The lines the bundle's diff adds and removes.
pub(in crate::sessions::share) fn lines(bundle: &Value) -> (u64, u64) {
    let files = bundle["diff"]["files"].as_array().into_iter().flatten();
    files.fold((0, 0), |(added, removed), f| {
        let of = |key: &str| f[key].as_u64().unwrap_or_default();
        (added + of("added"), removed + of("removed"))
    })
}

/// How many files the bundle's diff changes.
pub(in crate::sessions::share) fn files(bundle: &Value) -> usize {
    bundle["diff"]["files"].as_array().map_or(0, Vec::len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_turns_start_at_what_the_person_said() {
        let said = |from: &str| json!({"from": from});
        let all = ["agent", "you", "agent", "command", "you", "steps"].map(said);
        assert_eq!(turns(&all), 3);
        assert_eq!([1, 2, 3, 9].map(|n| last_turns(&all, n)), [4, 3, 0, 0]);
    }

    #[test]
    fn an_env_file_is_named_and_its_lines_left_out() {
        let part = |path: &str| {
            format!(
                "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-a\n+{path}!\n"
            )
        };
        let patch = ["app/.env.local", "cove.rs", ".env.example"]
            .map(part)
            .concat()
            + "diff --git a/lamp.png b/lamp.png\nBinary files a/lamp.png and b/lamp.png differ\n";
        let clean = Cleaner::new(String::new(), Vec::new());
        let diff = changes(&json!({"base": "main", "branch": null}), &patch, &clean);
        assert_eq!(
            diff["patch"],
            format!("{}{}", part("cove.rs"), part(".env.example"))
        );
        assert_eq!(diff["files"][0]["leftOut"], true);
        assert_eq!(diff["files"][3]["leftOut"], true);
        assert_eq!(
            diff["files"][1],
            json!({"path": "cove.rs", "added": 1, "removed": 1})
        );
    }

    #[test]
    fn a_run_of_steps_names_the_files_it_edited() {
        let steps = json!({"from": "steps", "at": null, "text": "", "steps": [],
            "edits": [{"path": "/Users/ada/cove.rs", "added": 2, "removed": 1, "patch": "+lit"}]});
        let clean = Cleaner::new("/Users/ada".to_owned(), Vec::new());
        assert_eq!(
            message(&steps, &clean).unwrap()["edits"],
            json!([{"path": "~/cove.rs", "added": 2, "removed": 1}])
        );
    }
}
