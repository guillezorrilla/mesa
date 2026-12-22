//! A share's bundle, version 1 (ADR-0041): one session's conversation, steps and Session diff as JSON,
//! redacted. `make` builds it here; `read` takes one apart that anyone may have written.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::clean::Cleaner;
use super::seal::UNPACKED_MAX;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::schema::*;
use crate::shared::untrusted::short;

const VERSION: u64 = 1;
/// How much of its transcript's end a share reads.
/// shortcut: a longer transcript is shared without its start, and `older` says so.
const TRANSCRIPT_MAX: u64 = 256 << 20;
/// A slash command's output is the one raw output a share holds.
const OUTPUT_MAX: usize = 2_000;

/// What a person leaves out of a share.
pub(super) struct Parts {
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
    let all: Vec<Value> = chat
        .messages
        .iter()
        .filter_map(|m| message(m, &clean))
        .collect();
    if !all.iter().any(|m| m["from"] != "steps") {
        return usage(format!("session {id} has nothing said in it to share"));
    }
    let from = parts.last.map_or(0, |last| last_turns(&all, last));
    // Only what leaves is counted.
    let clean = Cleaner::again(clean);
    let messages: Vec<Value> = chat
        .messages
        .iter()
        .filter_map(|m| message(m, &clean))
        .skip(from)
        .collect();
    let project =
        crate::sessions::record::store::project_label(text("project").unwrap_or_default());
    let title = crate::sessions::record::store::title(&Value::Object(record.clone()), project);
    let model = text("model").or_else(|| record.get("context")?["model"].as_str());
    let mut warning = None;
    let mut diff = Value::Null;
    if parts.diff && text("project") != Some(crate::sessions::record::store::GENERAL_PROJECT) {
        let read = || Some(crate::sessions::diff::read(call, id, None));
        match crate::phone::changes::quiet(read, "the session's diff") {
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
        all_turns: self::turns(&all),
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
fn turns(messages: &[Value]) -> usize {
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
    let parts = crate::phone::changes::patch_files(patch);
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

/// The fields a reader takes; any other is dropped.
fn schema() -> S {
    let or_null = |s| Nullable(Box::new(s));
    let count = || int(0.0, 9_007_199_254_740_991.0);
    let step = Strip(vec![("line", text()), ("status", text())]);
    let file = || {
        Strip(vec![
            ("path", text()),
            ("added", count()),
            ("removed", count()),
            ("leftOut", opt(Bool)),
        ])
    };
    let message = Strip(vec![
        ("from", Enum(&["you", "agent", "command", "steps"])),
        ("at", or_null(text())),
        ("text", text()),
        ("output", opt(text())),
        ("steps", opt(list(step))),
        ("edits", opt(list(file()))),
    ]);
    let diff = Strip(vec![
        ("base", or_null(text())),
        ("branch", or_null(text())),
        ("files", list(file())),
        ("patch", text()),
    ]);
    Strip(vec![
        ("version", Any),
        ("title", text()),
        ("project", text()),
        ("repository", opt(or_null(text()))),
        ("agent", or_null(text())),
        ("model", or_null(text())),
        ("startedAt", or_null(text())),
        ("endedAt", or_null(text())),
        ("turns", count()),
        ("older", Bool),
        ("messages", list(message)),
        ("diff", or_null(diff)),
    ])
}

/// The bundle in `plain`, an opened share's bytes: anyone may have written it.
pub(super) fn read(plain: &[u8]) -> Result<Value, Failure> {
    let broken = || Failure::usage("this share holds no session Mesa can read");
    let value: Value = serde_json::from_slice(plain).map_err(|_| broken())?;
    if value["version"].as_u64().is_some_and(|v| v > VERSION) {
        return Err(Failure::usage(
            "this share was made by a newer Mesa: update Mesa to open it",
        ));
    }
    if value["version"] != VERSION {
        return Err(broken());
    }
    let mut bundle = parse(&schema(), Some(&value))
        .flatten()
        .ok_or_else(broken)?;
    // An address is only ever one Mesa could have written.
    let address = bundle["repository"].as_str();
    let address = address.filter(|a| crate::git::remote::is_address(a));
    bundle["repository"] = json!(address);
    let messages = bundle["messages"].as_array().map_or(&[][..], Vec::as_slice);
    bundle["turns"] = json!(turns(messages));
    if bundle["diff"].is_object() {
        bundle["diff"]["files"] = json!(told(&bundle["diff"]));
    }
    Ok(bundle)
}

/// The files of a diff someone else wrote: those its patch really changes, then the ones it says
/// were left out. Its own list could name fewer than `--apply-diff` would touch.
fn told(diff: &Value) -> Vec<Value> {
    let patch = diff["patch"].as_str().unwrap_or_default();
    let left_out = diff["files"].as_array().into_iter().flatten();
    // A patch git does not read changes nothing: --apply-diff refuses it.
    let changed = crate::worktrees::patch::changed(patch).unwrap_or_default();
    changed
        .into_iter()
        .map(|(path, added, removed)| json!({"path": path, "added": added, "removed": removed}))
        .chain(left_out.filter(|file| file["leftOut"] == true).cloned())
        .collect()
}

/// What a person sees of a share before they start from it: no conversation and no patch, each word
/// one plain line.
pub(super) fn summary(bundle: &Value) -> Value {
    let line = |v: &Value| v.as_str().and_then(|text| short(text, 200));
    let files = bundle["diff"]["files"].as_array().into_iter().flatten();
    let files: Vec<Value> = files
        .map(|f| {
            json!({"path": line(&f["path"]), "added": f["added"], "removed": f["removed"],
                "leftOut": f["leftOut"] == true})
        })
        .collect();
    json!({
        "title": line(&bundle["title"]),
        "project": line(&bundle["project"]),
        "agent": line(&bundle["agent"]),
        "model": line(&bundle["model"]),
        "turns": bundle["turns"],
        "older": bundle["older"],
        "files": files,
        "patch": bundle["diff"]["patch"].as_str().is_some_and(|p| !p.is_empty()),
    })
}

/// The conversation of a share a session goes on from, for its person to read; its patch stays out,
/// and `applied` says whether that is in the session's worktree.
pub(super) fn shown(bundle: &Value, applied: bool) -> Value {
    let mut shown = summary(bundle);
    let (added, removed) = lines(bundle);
    shown["startedAt"] = bundle["startedAt"].clone();
    shown["messages"] = bundle["messages"].clone();
    shown["added"] = json!(added);
    shown["removed"] = json!(removed);
    shown["applied"] = json!(applied);
    shown
}

/// How many commands, reads and edits the bundle names.
pub(super) fn steps(bundle: &Value) -> usize {
    let messages = bundle["messages"].as_array().into_iter().flatten();
    messages
        .filter_map(|m| m["steps"].as_array().map(Vec::len))
        .sum()
}

/// The lines the bundle's diff adds and removes.
pub(super) fn lines(bundle: &Value) -> (u64, u64) {
    let files = bundle["diff"]["files"].as_array().into_iter().flatten();
    files.fold((0, 0), |(added, removed), f| {
        let of = |key: &str| f[key].as_u64().unwrap_or_default();
        (added + of("added"), removed + of("removed"))
    })
}

/// How many files the bundle's diff changes.
pub(super) fn files(bundle: &Value) -> usize {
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
    fn the_files_told_are_those_the_patch_changes() {
        let patch = "--- a/build.rs\n+++ b/build.rs\n@@ -1 +1,2 @@\n tide\n+lamp\n";
        let files = json!([{"path": "notes.md", "added": 1, "removed": 0},
            {"path": "lamp.png", "added": 0, "removed": 0, "leftOut": true}]);
        assert_eq!(
            told(&json!({"files": files, "patch": patch})),
            [
                json!({"path": "build.rs", "added": 1, "removed": 0}),
                files[1].clone()
            ]
        );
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

    #[test]
    fn a_bundle_anyone_wrote_is_checked() {
        let mut bundle = json!({"version": 1, "title": "Tides", "project": "lantern-cove", "agent": "claude",
            "model": null, "startedAt": null, "endedAt": null, "turns": 900, "older": false,
            "messages": [{"from": "you", "at": null, "text": "hi", "run": "rm"}], "diff": null, "hook": "x"});
        let read_it = |b: &Value| read(b.to_string().as_bytes());
        let read = read_it(&bundle).unwrap();
        assert_eq!(read["turns"], 1);
        assert!(read.get("hook").is_none() && read["messages"][0].get("run").is_none());
        assert!(read["repository"].is_null());
        for (given, kept) in [
            (json!("git.example.com/tide/cove"), true),
            (json!("ada:key@git.example.com/tide/cove"), false),
        ] {
            bundle["repository"] = given.clone();
            let read = read_it(&bundle).unwrap()["repository"].clone();
            assert_eq!(read, if kept { given } else { Value::Null });
        }
        bundle["messages"][0]["from"] = json!("system");
        assert!(read_it(&bundle).is_err());
        bundle["version"] = json!(2);
        assert!(read_it(&bundle).unwrap_err().message.contains("newer Mesa"));
        assert!(super::read(b"[]").is_err());
    }
}
