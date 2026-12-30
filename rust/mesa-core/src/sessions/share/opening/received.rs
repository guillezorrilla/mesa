//! A bundle that anyone may have written, taken apart: checked against its fields, its files told from
//! its patch, and what a person is shown of it.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::sessions::share::seal::bundle::{VERSION, lines, turns};
use crate::shared::formats::schema::*;
use crate::shared::text::untrusted::short;

/// The fields a reader takes; any other is dropped.
fn schema(child: bool) -> S {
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
    let mut fields = vec![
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
    ];
    if child {
        fields.push(("parent", count()));
        fields.push((
            "report",
            opt(Strip(vec![("kind", text()), ("message", text())])),
        ));
    } else {
        fields.push(("crew", opt(list(schema(true)))));
    }
    Strip(fields)
}

/// The bundle in `plain`, an opened share's bytes: anyone may have written it.
pub(super) fn read(plain: &[u8]) -> Result<Value, Failure> {
    let broken = || Failure::usage("this share holds no session Mesa can read");
    let value: Value = serde_json::from_slice(plain).map_err(|_| broken())?;
    if value["version"] == super::super::request::VERSION {
        return super::super::request::read(value);
    }
    if value["version"].as_u64().is_some_and(|v| v > VERSION) {
        return Err(Failure::usage(
            "this share was made by a newer Mesa: update Mesa to open it",
        ));
    }
    if value["version"] != VERSION {
        return Err(broken());
    }
    let mut bundle = parse(&schema(false), Some(&value))
        .flatten()
        .ok_or_else(broken)?;
    normalize(&mut bundle);
    for (index, child) in bundle
        .get_mut("crew")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .enumerate()
    {
        if child["version"] != VERSION || child["parent"].as_u64().is_none_or(|p| p > index as u64)
        {
            return Err(broken());
        }
        normalize(child);
    }
    // Only the selected session's patch can be applied.
    if bundle["diff"].is_object() {
        bundle["diff"]["files"] = json!(told(&bundle["diff"]));
    }
    Ok(bundle)
}

fn normalize(bundle: &mut Value) {
    let address = bundle["repository"]
        .as_str()
        .filter(|a| crate::git::remote::is_address(a));
    bundle["repository"] = json!(address);
    let messages = bundle["messages"].as_array().map_or(&[][..], Vec::as_slice);
    bundle["turns"] = json!(turns(messages));
}

/// The files of a diff someone else wrote: those its patch really changes, then the ones it says
/// were left out. Its own list could name fewer than `--apply-diff` would touch.
fn told(diff: &Value) -> Vec<Value> {
    let patch = diff["patch"].as_str().unwrap_or_default();
    let left_out = diff["files"].as_array().into_iter().flatten();
    // A patch git does not read changes nothing: --apply-diff refuses it.
    let changed = crate::worktrees::create::patch::changed(patch).unwrap_or_default();
    changed
        .into_iter()
        .map(|(path, added, removed)| json!({"path": path, "added": added, "removed": removed}))
        .chain(left_out.filter(|file| file["leftOut"] == true).cloned())
        .collect()
}

/// What a person sees of a share before they start from it: no conversation and no patch, each word
/// one plain line.
pub(in crate::sessions::share) fn summary(bundle: &Value) -> Value {
    let line = |v: &Value| v.as_str().and_then(|text| short(text, 200));
    let files = bundle["diff"]["files"].as_array().into_iter().flatten();
    let files: Vec<Value> = files
        .map(|f| {
            json!({"path": line(&f["path"]), "added": f["added"], "removed": f["removed"],
                "leftOut": f["leftOut"] == true})
        })
        .collect();
    let mut summary = json!({
        "title": line(&bundle["title"]),
        "project": line(&bundle["project"]),
        "agent": line(&bundle["agent"]),
        "model": line(&bundle["model"]),
        "turns": bundle["turns"],
        "older": bundle["older"],
        "files": files,
        "patch": bundle["diff"]["patch"].as_str().is_some_and(|p| !p.is_empty()),
    });
    if let Some(crew) = bundle["crew"].as_array() {
        summary["crewCount"] = json!(crew.len());
    }
    summary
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
    if let Some(crew) = bundle["crew"].as_array() {
        shown["crew"] = crew
            .iter()
            .map(|child| {
                let mut member = summary(child);
                member["parent"] = child["parent"].clone();
                member["report"] = child["report"].clone();
                member["messages"] = child["messages"].clone();
                member["changes"] = child["diff"]["patch"].clone();
                member
            })
            .collect();
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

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
