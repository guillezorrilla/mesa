//! packages/core/src/phone/serve/changes.ts `answerChanges`, patch-files.ts and kept-diffs.ts: a
//! session's changes (its diff cut into files, a file's patch a page at a time), a note on its
//! lines or a reply's passage sent to its agent, and its checkout's source control and files,
//! each through the owner its `mesa` command uses (sessions/diff.rs, `review`, `git`, `files`).

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::git::patch_files::{diff_lines, patch_files};
use crate::phone::answer::{command, run};

/// kept-diffs.ts DIFF_KEPT_MS: how long a diff read serves the pages after it.
const DIFF_KEPT_MS: i64 = 60_000;
/// The lines of a text search the phone shows.
const PHONE_HITS: usize = 100;
/// The largest image the phone is sent.
const IMAGE_BYTES: usize = 400 * 1024;
/// The largest text the phone opens, and saves.
const TEXT_BYTES: usize = 200 * 1024;
/// patch-files.ts: lines and bytes a page holds at most, and a line's longest.
const PAGE_LINES: usize = 400;
const PAGE_BYTES: usize = 48 * 1024;
const LINE_CHARS: usize = 2000;

/// Answers a changes call; `None` for a method that is none.
pub fn answer(call: &Call, asked: &Value) -> Option<Result<Value, String>> {
    let text = |k: &str| asked[k].as_str().unwrap_or_default();
    let id = text("id");
    Some(match asked["method"].as_str()? {
        "changes" => session_diff(call, id, false).map(|(data, patch)| {
            let files: Vec<Value> = patch_files(&patch).into_iter().map(|f| f.row()).collect();
            json!({"base": data["base"], "branch": data["branch"], "omitted": data["omitted"],
                "files": files})
        }),
        "diff" => session_diff(call, id, true)
            .and_then(|(_, patch)| page(&patch, text("path"), text("rev"), &asked["from"])),
        "note" => note(call, id, asked),
        "quote" => quote(call, id, asked),
        "status" => git(call, id, &["git", "status"], &[]).map(|s| {
            let files: Vec<Value> = s["changes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| json!({"path": c["path"], "index": c["index"], "workingTree": c["workingTree"]}))
                .collect();
            json!({"branch": s["branch"], "files": files})
        }),
        "stage" => {
            let how = if asked["staged"] == true { "stage" } else { "unstage" };
            git(call, id, &["git", how], &[text("path")]).map(|_| json!({}))
        }
        "message" => git(call, id, &["git", "message"], &[]).map(|m| json!({"message": m["message"]})),
        "commit" => git(call, id, &["git", "commit", &format!("--message={}", text("message"))], &[])
            .map(|c| json!({"oid": c["oid"]})),
        "sync" => git(call, id, &["git", text("action")], &[])
            .map(|s| json!({"remote": s["remote"], "upstream": s["upstream"]})),
        "branches" => git(call, id, &["git", "branches"], &[]).map(|b| {
            let branches = b["branches"].as_array().cloned().unwrap_or_default();
            let current = branches.iter().find(|b| b["current"] == true).map_or(Value::Null, |b| b["name"].clone());
            // A branch checked out in another worktree cannot be switched to here.
            let names: Vec<Value> = branches
                .iter()
                .filter(|b| b["current"] == true || !crate::shared::formats::js_json::truthy(&b["checkedOutAt"]))
                .map(|b| b["name"].clone())
                .collect();
            json!({"current": current, "names": names})
        }),
        "switch" => git(call, id, &["git", "branch", "checkout"], &[text("name")]).map(|_| json!({})),
        "files" => git(call, id, &["files", "tree"], &[]).map(|t| {
            let entries: Vec<Value> = t["entries"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|e| json!({"path": e["path"], "dir": e["kind"] == "directory"}))
                .collect();
            json!({"entries": entries, "truncated": t["truncated"]})
        }),
        "search" => {
            let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
            let query = [text("query")];
            let hits = if asked["mode"] == "content" {
                git(call, id, &["files", "search"], &query).map(|found| {
                    let files = list(&found["files"]);
                    let hits = files.iter().flat_map(|file| {
                        let hits = list(&file["hits"]).into_iter();
                        hits.map(|hit| json!({"path": file["path"], "line": hit["line"], "preview": hit["text"]}))
                    });
                    hits.take(PHONE_HITS).collect::<Vec<Value>>()
                })
            } else {
                git(call, id, &["files", "find"], &query).map(|found| {
                    let hits = list(&found["hits"]).into_iter();
                    hits.map(|hit| json!({"path": hit["path"], "line": found.get("line").unwrap_or(&json!(1)), "preview": hit["path"]}))
                        .collect()
                })
            };
            hits.map(|hits| json!({"hits": hits}))
        }
        "file" => preview_file(call, id, text("path")),
        "write" => write(call, id, text("path"), text("text"), text("revision")),
        _ => return None,
    })
}

/// readings.ts `workingFolder`: the project the session works in, and its folder there.
fn place(call: &Call, id: &str) -> Result<(String, Option<String>), String> {
    let dir = crate::profile::context::path(call, "sessions").ok_or("no profile")?;
    match crate::sessions::merge::working_folder(std::path::Path::new(&dir), id) {
        Some(Ok((_, project, folder))) => Ok((project, folder)),
        Some(Err(failed)) => Err(failed.message),
        None => Err(format!("session {id}'s record does not read")),
    }
}

/// A `mesa git` or `files` command on the session's project, in the checkout it works in.
fn git(call: &Call, id: &str, words: &[&str], values: &[&str]) -> Result<Value, String> {
    let (project, folder) = place(call, id)?;
    let mut words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    if let Some(folder) = folder {
        words.push(format!("--checkout={folder}"));
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let values: Vec<&str> = std::iter::once(project.as_str())
        .chain(values.iter().copied())
        .collect();
    command(call, &words, &values)
}

/// kept-diffs.ts `keptDiffs` over inspect.ts `diff`: the session's diff and patch, a read kept
/// under DIFF_KEPT_MS old taken again with `reuse`.
fn session_diff(call: &Call, id: &str, reuse: bool) -> Result<(Value, String), String> {
    kept(id, reuse, || {
        quiet(
            || {
                Some(crate::sessions::diff::read(
                    call,
                    id,
                    None,
                    &Default::default(),
                ))
            },
            "this session's diff",
        )
    })
}

/// kept-diffs.ts `keptDiffs`: `read`'s answer, or one kept under `key` lately when `reuse`;
/// a failed read is not kept.
pub fn kept<T: Clone + Send + 'static>(
    key: &str,
    reuse: bool,
    read: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    type Kept = HashMap<String, (i64, Box<dyn std::any::Any + Send>)>;
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let now = crate::shared::state::now_ms();
    if reuse && let Ok(mut held) = KEPT.lock() {
        let held = held.get_or_insert_with(HashMap::new);
        held.retain(|_, (at, _)| now - *at < DIFF_KEPT_MS);
        if let Some(found) = held.get(key).and_then(|(_, v)| v.downcast_ref::<T>()) {
            return Ok(found.clone());
        }
    }
    let read = read()?;
    if let Ok(mut held) = KEPT.lock() {
        let held = held.get_or_insert_with(HashMap::new);
        held.retain(|_, (at, _)| now - *at < DIFF_KEPT_MS);
        held.insert(key.to_owned(), (now, Box::new(read.clone())));
    }
    Ok(read)
}

/// A data owner run with its refusal kept, not said: its answer, or the message it failed with.
pub fn quiet<T>(
    read: impl FnOnce() -> Option<Result<T, std::process::ExitCode>>,
    what: &str,
) -> Result<T, String> {
    match crate::cli::output::quietly(read) {
        Some(Ok(value)) => Ok(value),
        Some(Err(_)) => Err(crate::cli::output::last_failure()
            .map(|(_, m)| m)
            .unwrap_or_default()),
        None => Err(format!("mesa phone serve cannot read {what}")),
    }
}

/// changes.ts `diff`: a page of file `path` of a patch, refused when it is no longer the
/// revision the phone opened.
pub fn page(patch: &str, path: &str, rev: &str, from: &Value) -> Result<Value, String> {
    let file = patch_files(patch).into_iter().find(|f| f.path == path);
    match file {
        Some(file) if file.rev == rev => {
            Ok(patch_page(&file.lines, from.as_u64().unwrap_or(0) as usize))
        }
        _ => Err(format!("{path} changed since it was opened; open it again")),
    }
}

/// patch-files.ts `patchPage`: the page from `from`, at least one line, with where it starts.
pub fn patch_page(lines: &[String], from: usize) -> Value {
    let from = from.min(lines.len());
    let at = diff_lines(&lines[..from]).1;
    let mut page: Vec<String> = Vec::new();
    let mut bytes = 0;
    for whole in lines.iter().skip(from).take(PAGE_LINES) {
        let line = match crate::tickets::service::utf16_head(whole, LINE_CHARS) {
            Some(head) if head.len() < whole.len() => format!("{head} ..."),
            _ => whole.clone(),
        };
        bytes += line.len() + 1;
        if !page.is_empty() && bytes > PAGE_BYTES {
            break;
        }
        page.push(line);
    }
    json!({"lines": page, "from": from, "at": at, "total": lines.len()})
}

/// changes.ts `sendNote`: the note kept on the file's lines and sent alone; one the guardrail
/// stops, or that fails to reach the agent, is not kept.
fn note(call: &Call, id: &str, asked: &Value) -> Result<Value, String> {
    let n = |k: &str| asked[k].as_u64().unwrap_or(0);
    let path = asked["path"].as_str().unwrap_or_default();
    let flags = [
        format!("--path={path}"),
        format!("--line={}", n("line")),
        format!("--end={}", n("end")),
        format!("--text={}", asked["text"].as_str().unwrap_or_default()),
    ];
    let mut words = vec!["review", "notes", "add"];
    words.extend(flags.iter().map(String::as_str));
    let kept = command(call, &words, &[id])?;
    let note = kept["id"].as_str().unwrap_or_default().to_owned();
    let remove = || {
        let _ = command(call, &["review", "notes", "remove"], &[id, &note]);
    };
    let path_flag = format!("--path={path}");
    let only = format!("--note={note}");
    let sent = match command(
        call,
        &["review", "notes", "send", "--no-from", &path_flag, &only],
        &[id],
    ) {
        Ok(sent) => sent,
        Err(message) => {
            remove();
            return Err(message);
        }
    };
    let delivery = match &sent["delivery"] {
        Value::Null => {
            if sent["sent"].as_array().is_some_and(|s| !s.is_empty()) {
                json!({"status": "delivered"})
            } else {
                json!({"status": "failed", "reason": "nothing was sent"})
            }
        }
        delivery => delivery.clone(),
    };
    if delivery["status"] == "failed" {
        remove();
    }
    Ok(delivered(&delivery))
}

/// changes.ts `delivered`: a delivery's status, and its reason when it has one.
fn delivered(delivery: &Value) -> Value {
    let mut out = json!({"status": delivery["status"]});
    if crate::shared::formats::js_json::truthy(&delivery["reason"]) {
        out["reason"] = delivery["reason"].clone();
    }
    out
}

/// changes.ts `quote`: a comment on a passage of one of the session's replies, through the
/// guardrail (`review send`); the reply must still hold the passage.
fn quote(call: &Call, id: &str, asked: &Value) -> Result<Value, String> {
    let text = |k: &str| asked[k].as_str().unwrap_or_default();
    let replies = command(call, &["review", "responses"], &[id])?;
    let reply = replies["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["revision"] == text("revision"));
    let gone = || "that reply changed; read it again".to_owned();
    let reply = reply.ok_or_else(gone)?;
    let body = reply["text"].as_str().unwrap_or_default();
    // indexOf and length count UTF-16 units.
    let start = body.find(text("passage")).ok_or_else(gone)?;
    let start = body[..start].encode_utf16().count();
    let end = start + text("passage").encode_utf16().count();
    let flags = [
        format!(
            "--selection-profile={}",
            reply["profile"].as_str().unwrap_or_default()
        ),
        format!("--source={}", reply["source"].as_str().unwrap_or_default()),
        format!("--revision={}", text("revision")),
        format!("--start={start}"),
        format!("--end={end}"),
        format!("--comment={}", text("comment")),
    ];
    let mut words = vec!["review", "send", "--no-from"];
    words.extend(flags.iter().map(String::as_str));
    run(call, &words, &[id], &[])
        .map(|sent| delivered(&sent))
        .map_err(|e| crate::sessions::host::client::js_string(&e["message"]))
}

/// changes.ts `previewFile`: a file's text, or else its image under IMAGE_BYTES.
fn preview_file(call: &Call, id: &str, path: &str) -> Result<Value, String> {
    let not_text = match git(call, id, &["files", "read"], &[path]) {
        Ok(file) => return text_preview(&file, path),
        Err(message) => message,
    };
    let (_, root) = checkout(call, id).map_err(|_| not_text.clone())?;
    let Some(Ok(file)) = crate::projects::files::checked_file(&root, path) else {
        return Err(not_text);
    };
    let Ok((bytes, mime)) = crate::sessions::input::image::read_image(&file) else {
        return Err(not_text);
    };
    if bytes.len() > IMAGE_BYTES {
        return Err(format!("{path} is over 400 KB, too large for the phone"));
    }
    Ok(
        json!({"kind": "image", "mime": mime, "data": crate::shared::formats::base64url::standard(&bytes)}),
    )
}

/// The session's project, and the checkout it works in.
fn checkout(call: &Call, id: &str) -> Result<(String, String), String> {
    let (project, folder) = place(call, id)?;
    let registry = crate::profile::context::path(call, "registry").ok_or("no profile")?;
    let registry = crate::projects::registry::registry(std::path::Path::new(&registry))
        .ok_or("the projects do not read")?;
    let root = crate::git::command::resolve_checkout(&registry, &project, folder.as_deref())
        .map_err(|failed| failed.message)?;
    Ok((project, root))
}

fn text_preview(file: &Value, path: &str) -> Result<Value, String> {
    if file["text"].as_str().is_some_and(|t| t.len() > TEXT_BYTES) {
        return Err(format!("{path} is over 200 KB, too large for the phone"));
    }
    let root = file["checkout"]["path"]
        .as_str()
        .ok_or("missing checkout")?;
    let digest = file["revision"].as_str().ok_or("missing file revision")?;
    let revision = format!("{}{digest}", file_prefix(root, path));
    Ok(json!({"kind": "text", "text": file["text"], "revision": revision}))
}

/// Bind the opaque phone revision to the canonical checkout and file the read actually used.
fn file_prefix(root: &str, path: &str) -> String {
    let key = crate::shared::hash::sha256(format!("{root}\0{path}").as_bytes());
    format!("{key}:")
}

/// The phone's edit of a text file of the session's checkout, with a receipt for an actual write.
fn write(call: &Call, id: &str, path: &str, text: &str, revision: &str) -> Result<Value, String> {
    let (project, root) = checkout(call, id)?;
    save(&root, path, text, revision, |digest| {
        let action = crate::receipts::write::Action {
            kind_type: "action",
            kind: "phone",
            summary: format!("Edited {path} in session {id}'s checkout from the phone"),
            project: Some(project),
            session: Some(id.to_owned()),
            inputs: json!({"via": "phone", "session": id, "path": path}),
            outputs: json!({"path": path, "revision": digest}),
            ..Default::default()
        };
        // The file is saved either way.
        let _ = crate::receipts::write::record(call, action);
    })
}

/// `text` written over file `path` under `root`, as `mesa files write` does, or `stale` when it is no
/// longer the `revision` the phone read.
fn save(
    root: &str,
    path: &str,
    text: &str,
    revision: &str,
    record: impl FnOnce(&str),
) -> Result<Value, String> {
    use crate::projects::files::{Changed, change};
    if text.len() > TEXT_BYTES {
        return Err(format!("{path} is over 200 KB, too large for the phone"));
    }
    let prefix = file_prefix(root, path);
    let Some(expected) = revision.strip_prefix(&prefix) else {
        return Ok(json!({"status": "stale"}));
    };
    let folder = json!({"path": root});
    let digest = match change("write", folder, path, "", text, Some(expected)) {
        Ok(saved) => {
            let digest = saved["revision"].as_str().ok_or("missing file revision")?;
            record(digest);
            digest.to_owned()
        }
        // This very text, by an earlier send of this save whose answer was lost.
        Err(Changed::Stale {
            revision,
            same_text: true,
            ..
        }) => revision,
        Err(Changed::Stale { .. }) => return Ok(json!({"status": "stale"})),
        Err(Changed::Refused((_, message))) => return Err(message),
    };
    Ok(json!({"status": "saved", "revision": format!("{prefix}{digest}")}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::patch_files::PATCH;

    #[test]
    fn an_edit_stays_in_the_checkout_and_on_the_revision_read() {
        let dir = std::env::temp_dir().join(format!("mesa-phone-write-{}", std::process::id()));
        let root = dir.join("lantern-cove");
        std::fs::create_dir_all(&root).unwrap();
        let out = dir.join("harbor.txt");
        std::fs::write(&out, "harbor\n").unwrap();
        std::os::unix::fs::symlink(&out, root.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(&dir, root.join("up")).unwrap();
        let at = root.to_str().unwrap();
        let of = |text: &str| crate::shared::hash::sha256(text.as_bytes());
        let no_receipt = |_: &str| panic!("no edit was made");

        for path in ["../harbor.txt", "link.txt", "up/harbor.txt"] {
            let revision = format!("{}{}", file_prefix(at, path), of("harbor\n"));
            assert!(
                save(at, path, "gone\n", &revision, no_receipt).is_err(),
                "{path}"
            );
        }
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "harbor\n");

        let path = "README.md";
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        for mark in ["", "\u{feff}"] {
            let before = format!("{mark}one\n");
            let after = format!("{mark}two\n");
            std::fs::write(root.join(path), &before).unwrap();
            std::fs::write(other.join(path), &before).unwrap();
            let read = crate::projects::files::read_whole(json!({"path": at}), path)
                .unwrap()
                .unwrap();
            let preview = text_preview(&read, path).unwrap();
            assert_eq!(preview["text"], "one\n");
            let rev = preview["revision"].as_str().unwrap();
            let moved = save(other.to_str().unwrap(), path, "two\n", rev, no_receipt).unwrap();
            assert_eq!(moved["status"], "stale");
            assert_eq!(std::fs::read_to_string(other.join(path)).unwrap(), before);

            let mut receipts = Vec::new();
            let mut send =
                || save(at, path, "two\n", rev, |r| receipts.push(r.to_owned())).unwrap();
            let saved = send();
            assert_eq!(saved["status"], "saved");
            assert_eq!(send(), saved);
            assert_eq!(receipts, [of(&after)]);
            assert_eq!(std::fs::read_to_string(root.join(path)).unwrap(), after);
            let stale = save(at, path, "three\n", rev, no_receipt).unwrap();
            assert_eq!(stale["status"], "stale");
            let next = saved["revision"].as_str().unwrap();
            assert!(save(at, path, &"a".repeat(TEXT_BYTES + 1), next, no_receipt).is_err());
            assert_eq!(
                save(at, path, "three\n", next, |_| {}).unwrap()["status"],
                "saved"
            );
            assert_eq!(
                std::fs::read_to_string(root.join(path)).unwrap(),
                format!("{mark}three\n")
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn pages_start_where_the_last_ended() {
        let files = patch_files(PATCH);
        let page = patch_page(&files[0].lines, 6);
        assert_eq!(page["lines"], json!(["+new", " same"]));
        assert_eq!(page["at"], json!({"old": 2, "new": 1, "inHunk": true}));
        assert_eq!(page["total"], 8);
        assert!(super::page(PATCH, "a.txt", "nope", &json!(0)).is_err());
    }
}
