//! sessions/input/change-review.ts: a session's changed file read with its selectable hunks
//! (`changeReview`, `mesa review changes`), a hunk with a comment checked again into feedback
//! (`previewChangeReview`, `review change-preview`), and that feedback sent through sendReview
//! (review_send.rs, `review change-send`).

use std::process::ExitCode;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::dispatch::Call;
use crate::output::{say_data, usage_error};
use crate::tmux::Failed;

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn usage(message: impl Into<String>) -> Failed {
    Failed::new("usage", message)
}

/// The byte offsets where `/^@@ .*$/gm` matches: `^` after any JS line terminator.
fn hunk_starts(patch: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut line_start = true;
    for (i, c) in patch.char_indices() {
        if line_start && patch[i..].starts_with("@@ ") {
            starts.push(i);
        }
        line_start = matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    }
    starts
}

/// The hunks of `patch`: each from its `@@` line to the next one's.
fn hunks(patch: &str) -> Vec<Value> {
    let starts = hunk_starts(patch);
    starts
        .iter()
        .enumerate()
        .map(|(index, &start)| {
            let end = starts.get(index + 1).copied().unwrap_or(patch.len());
            let text = &patch[start..end];
            let header = text.split('\n').next().unwrap_or_default();
            json!({"index": index, "header": header, "text": text})
        })
        .collect()
}

/// A git call's reason as core's runner gives it; `None` when git said nothing (core then gives
/// execFile's own message).
fn ran_detail(ran: &crate::process::Ran) -> Option<String> {
    ran.detail().map(str::to_owned)
}

/// `changeReview` of session `id`'s `path`: the ChangeReview, or core's refusal; `None` for the
/// original.
pub fn read(call: &Call, id: &str, path: &str, staged: bool) -> Option<Result<Value, ExitCode>> {
    let json = call.json;
    let dir = crate::profile::path(call, "sessions")?;
    let record = crate::records::get(std::path::Path::new(&dir), id)?;
    let project = record
        .get("project")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if record.get("kind") != Some(&json!("interactive"))
        || project == crate::records::GENERAL_PROJECT
    {
        return Some(Err(usage_error(
            json,
            "change review needs a project agent session",
        )));
    }
    if path.is_empty() {
        return Some(Err(usage_error(json, "select a changed file")));
    }
    if let Err(code) = crate::config::open(call)? {
        return Some(Err(code));
    }
    let registry = crate::projects::registry(std::path::Path::new(&crate::profile::path(
        call, "registry",
    )?))?;
    let selected = record
        .get("cwd")
        .or_else(|| record.get("worktree").map(|w| &w["path"]))
        .and_then(Value::as_str);
    let reviewed = (|| -> Option<Result<Value, Failed>> {
        let checkout = match crate::git::resolve_checkout(&registry, project, selected) {
            Ok(checkout) => checkout,
            Err(failed) => return Some(Err(failed)),
        };
        let spec = match git_path::port::literal_path(path.to_owned()) {
            Ok(spec) => spec,
            Err(message) => return Some(Err(usage(message))),
        };
        // readGitDiff, with PATCH_FLAGS.
        let mut args = vec![
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--find-renames",
        ];
        if staged {
            args.push("--cached");
        }
        args.extend(["--", &spec]);
        let ran = match crate::git::command(&checkout, &args, 15) {
            Ok(ran) => ran,
            Err(failed) => return Some(Err(failed)),
        };
        if !ran.ok {
            let detail = ran_detail(&ran)?;
            return Some(Err(usage(format!("cannot read Git diff: {detail}"))));
        }
        let patch = ran.stdout;
        if patch.len() > 1 << 20 {
            return Some(Err(usage("selected file diff exceeds 1 MiB")));
        }
        let head = match crate::git::command(&checkout, &["rev-parse", "HEAD"], 5) {
            Ok(ran) => ran,
            Err(failed) => return Some(Err(failed)),
        };
        if !head.ok {
            let detail = ran_detail(&head)?;
            return Some(Err(usage(format!("cannot read Git HEAD: {detail}"))));
        }
        let base_kind = if staged { "HEAD" } else { "index" };
        let mut base = head.stdout.trim().to_owned();
        if !staged {
            let args = ["ls-files", "--stage", "-z", "--", spec.as_str()];
            let index = match crate::git::command(&checkout, &args, 5) {
                Ok(ran) => ran,
                Err(failed) => return Some(Err(failed)),
            };
            if !index.ok {
                let detail = ran_detail(&index)?;
                return Some(Err(usage(format!("cannot read Git index: {detail}"))));
            }
            match index_blob(&index.stdout) {
                Some(blob) => base = blob.to_owned(),
                None => return Some(Err(usage("selected file has no index base"))),
            }
        }
        let source = sha(&patch);
        let revision = sha(&format!("{base_kind}\0{base}\0{patch}"));
        Some(Ok(
            json!({"profile": crate::profile::name(call)?, "session": id,
            "project": project, "checkout": checkout, "path": path, "staged": staged,
            "baseKind": base_kind, "base": base, "source": source, "revision": revision,
            "hunks": hunks(&patch)}),
        ))
    })()?;
    Some(reviewed.map_err(|failed| failed.print(json)))
}

/// `/^\d+ ([0-9a-f]{40,64}) 0\t/` of `git ls-files --stage -z`: the staged blob.
pub fn index_blob(out: &str) -> Option<&str> {
    let (mode, rest) = out.split_once(' ')?;
    if mode.is_empty() || !mode.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (blob, rest) = rest.split_once(' ')?;
    let hex = blob
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    ((40..=64).contains(&blob.len()) && hex && rest.starts_with("0\t")).then_some(blob)
}

/// `mesa review changes <session> <path>`, past the session lookup.
pub fn changes(call: &Call) -> Option<ExitCode> {
    let id = call.one("session")?;
    let change = match read(call, id, call.one("path")?, call.values.given("staged"))? {
        Ok(change) => change,
        Err(code) => return Some(code),
    };
    let lines: Vec<String> = change["hunks"]
        .as_array()?
        .iter()
        .map(|h| {
            format!(
                "{} {}",
                h["index"],
                h["header"].as_str().unwrap_or_default()
            )
        })
        .collect();
    let text = if lines.is_empty() {
        "No text hunks in this diff".to_owned()
    } else {
        lines.join("\n")
    };
    Some(say_data(call.json, &change, &text))
}

/// `mesa review change-preview` and `change-send`, past the profile check and the session
/// lookup (lookups.rs): previewChangeReview, printed or sent.
pub fn preview(call: &Call) -> Option<ExitCode> {
    let checked = match checked(call)? {
        Ok(checked) => checked,
        Err(code) => return Some(code),
    };
    if call.name == "review change-send" {
        let id = call.one("session")?;
        return crate::review_send::send(call, id, "change", &checked, "change review");
    }
    Some(say_data(call.json, &checked, checked["prompt"].as_str()?))
}

/// previewChangeReview's checked preview, or its refusal printed.
fn checked(call: &Call) -> Option<Result<Value, ExitCode>> {
    let json = call.json;
    let id = call.one("session")?;
    let path = call.values.value("path")?;
    let source = call.values.value("source")?;
    let revision = call.values.value("revision")?;
    let comment = call.values.value("comment")?;
    let hunk = crate::js_json::number_of(call.values.value("hunk")?);
    let staged = call.values.given("staged");
    let change = match read(call, id, path, staged)? {
        Ok(change) => change,
        Err(code) => return Some(Err(code)),
    };
    if change["source"] != source || change["revision"] != revision {
        let message = "the Git diff or HEAD changed; choose the hunk again";
        return Some(Err(crate::output::fail(json, "locked", message)));
    }
    let hunks = change["hunks"].as_array()?;
    // `hunks[n]`: -0 reads index 0, as an integer key does.
    let index =
        (hunk.fract() == 0.0 && hunk >= 0.0 && hunk < hunks.len() as f64).then_some(hunk as usize);
    let Some(index) = index else {
        return Some(Err(usage_error(json, "select a hunk from this diff")));
    };
    let text = hunks[index]["text"].as_str()?;
    if text.len() > 8 << 10 {
        return Some(Err(usage_error(json, "selected hunk exceeds 8 KiB")));
    }
    if crate::schema::js_trim(comment).is_empty()
        || comment.contains('\0')
        || comment.len() > 4 << 10
    {
        let message = "review comment must be 1-4096 bytes and contain no NUL";
        return Some(Err(usage_error(json, message)));
    }
    let (base_kind, base) = (change["baseKind"].as_str()?, change["base"].as_str()?);
    let src = change["source"].as_str()?;
    let prompt = format!(
        "Review {} change in {path} at {base_kind} {base} (patch {}).\nQuoted hunk: {}\nComment: {comment}",
        if staged { "staged" } else { "working" },
        &src[..12],
        crate::js_json::compact(&json!(text)),
    );
    let key = crate::js_json::compact(&json!([id, path, staged, source, revision, index, comment]));
    Some(Ok(
        json!({"id": sha(&key), "target": id, "source": src, "revision": change["revision"],
        "passage": text, "comment": comment, "prompt": prompt, "path": path,
        "baseKind": base_kind, "base": base, "staged": staged}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunks_start_at_each_at_line() {
        let patch = "diff --git a/x b/x\n@@ -1 +1 @@\n-a\n+b\n@@ -5 +5 @@ f\n x\r@@ y\n";
        let h = hunks(patch);
        assert_eq!(h.len(), 3);
        assert_eq!(h[0]["header"], "@@ -1 +1 @@");
        assert_eq!(h[1]["text"], "@@ -5 +5 @@ f\n x\r");
        assert_eq!(h[2]["header"], "@@ y");
    }

    #[test]
    fn index_blob_reads_stage_zero() {
        let blob = "a".repeat(40);
        assert_eq!(
            index_blob(&format!("100644 {blob} 0\tx\0")),
            Some(blob.as_str())
        );
        assert_eq!(index_blob(&format!("100644 {blob} 1\tx\0")), None);
        assert_eq!(index_blob("100644 abc 0\tx"), None);
    }
}
