//! A project checkout's files as core's files/browse.ts and editor.ts read them: a bounded tree,
//! a search by name, one UTF-8 file with its revision, and a session's terminal file link. Symlinks are never followed; a name
//! the collation does not cover, or an unexpected read error, goes to the original.

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

const MAX_ENTRIES: usize = 1500;
const MAX_RESULTS: usize = 100;
const MAX_DEPTH: usize = 12;
const MAX_TEXT: usize = 64 * 1024;
/// The most text the editor saves, and the most it opens: past the first it only reads.
const MAX_EDIT: usize = 2 * 1024 * 1024;
const MAX_READ: usize = 16 * 1024 * 1024;
const MAX_SAFE: u64 = 9_007_199_254_740_991;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    match call.name.as_str() {
        "files link" => link(call),
        "files read" => {
            let line = match line_flag(call)? {
                Ok(line) => line,
                Err(code) => return Some(code),
            };
            let checkout = match crate::git::command::selected_checkout(call, call.one("project")?)?
            {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let path = call.one("path")?;
            if call.values.given("head") {
                return Some(match head(checkout, path) {
                    Ok(file) => {
                        let text = file["text"].as_str()?.to_owned();
                        say_data(json, &file, &text)
                    }
                    Err((code, message)) => fail(json, code, &message),
                });
            }
            Some(match read_at_most(checkout, path, line, MAX_READ)? {
                Ok(mut file) => {
                    if call.values.value("known") == file["revision"].as_str() {
                        file.as_object_mut()?.shift_remove("text");
                        file["unchanged"] = json!(true);
                        return Some(say_data(json, &file, &format!("{path} is unchanged")));
                    }
                    let text = file["text"].as_str()?.to_owned();
                    say_data(json, &file, &text)
                }
                Err((code, message)) => fail(json, code, &message),
            })
        }
        "files tree" => {
            let checkout = match crate::git::command::selected_checkout(call, call.one("project")?)?
            {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let root = checkout["path"].as_str()?.to_owned();
            let skip = ignored(&root);
            let mut entries = Vec::new();
            let truncated = match walk(&root, "", &skip, &mut |entry| {
                entries.push(entry);
                false
            }) {
                Ok(truncated) => truncated,
                Err((code, message)) => return Some(fail(json, code, &message)),
            };
            let text = entries
                .iter()
                .map(|e| {
                    let depth = e["depth"].as_u64().unwrap_or_default() as usize;
                    let slash = if e["kind"] == "directory" { "/" } else { "" };
                    format!(
                        "{}{}{slash}",
                        "  ".repeat(depth),
                        e["path"].as_str().unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let text = if text.is_empty() {
                "no files".to_owned()
            } else {
                text
            };
            let data = json!({"checkout": checkout, "entries": entries, "truncated": truncated});
            Some(say_data(json, &data, &text))
        }
        "files search" => {
            let query = call.one("query")?;
            let checkout = match crate::git::command::selected_checkout(call, call.one("project")?)?
            {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let content = call.values.given("content");
            let term = crate::shared::formats::schema::js_trim(query).to_lowercase();
            if term.is_empty() {
                return Some(usage_error(json, "search query is required"));
            }
            let root = checkout["path"].as_str()?.to_owned();
            let folder = call.values.value("folder").unwrap_or_default();
            let folder = folder.trim_end_matches('/');
            if !folder.is_empty()
                && let Err((code, message)) = checked(&root, folder, Want::Folder)?
            {
                return Some(fail(json, code, &message));
            }
            let skip = ignored(&root);
            let mut hits = Vec::new();
            let walked = walk(&root, folder, &skip, &mut |entry| {
                let path = entry["path"].as_str().unwrap_or_default();
                if entry["kind"] != "file" {
                    return false;
                }
                if !content {
                    if path.to_lowercase().contains(&term) {
                        hits.push(json!({"path": path, "line": 1, "preview": path}));
                    }
                } else if fs::metadata(Path::new(&root).join(path))
                    .is_ok_and(|m| m.len() <= MAX_TEXT as u64)
                {
                    // A file the editor refuses (binary, not UTF-8, unreadable) is skipped.
                    if let Some(Ok(file)) = read(checkout.clone(), path, None) {
                        let text = file["text"].as_str().unwrap_or_default();
                        for (index, line) in text.split('\n').enumerate() {
                            if line.to_lowercase().contains(&term) {
                                // slice(0, 240) without the half of a character it would cut.
                                let preview = crate::tickets::service::utf16_head(line, 240)
                                    .or_else(|| crate::tickets::service::utf16_head(line, 239))
                                    .unwrap_or_default();
                                hits.push(
                                    json!({"path": path, "line": index + 1, "preview": preview}),
                                );
                                if hits.len() >= MAX_RESULTS {
                                    break;
                                }
                            }
                        }
                    }
                }
                hits.len() >= MAX_RESULTS
            });
            let truncated = match walked {
                Ok(truncated) => truncated,
                Err((code, message)) => return Some(fail(json, code, &message)),
            };
            let text = hits
                .iter()
                .map(|h| {
                    format!(
                        "{}:{}: {}",
                        h["path"].as_str().unwrap_or_default(),
                        h["line"],
                        h["preview"].as_str().unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let text = if text.is_empty() {
                "no matches".to_owned()
            } else {
                text
            };
            let mode = if content { "content" } else { "name" };
            let data = json!({"checkout": checkout, "query": query, "mode": mode, "hits": hits, "truncated": truncated});
            Some(say_data(json, &data, &text))
        }
        "files write" | "files create" | "files rename" | "files delete" => {
            let checkout = match crate::git::command::selected_checkout(call, call.one("project")?)?
            {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let path = call.one("path")?;
            // A big text is past what one argument can hold, so it is piped in.
            let piped = match call.name.as_str() {
                "files write" if !call.values.given("text") => {
                    let Some(bytes) = crate::cli::piped::read_stdin() else {
                        return Some(usage_error(json, "pass --text, or the text on stdin"));
                    };
                    match String::from_utf8(bytes) {
                        Ok(text) => Some(text),
                        Err(_) => return Some(usage_error(json, "the text on stdin is not UTF-8")),
                    }
                }
                _ => None,
            };
            let text = match call.name.as_str() {
                "files write" => format!("saved {path}"),
                "files create" => format!("created {path}"),
                "files rename" => format!("renamed {} to {path}", call.one("from")?),
                _ => format!("deleted {path}"),
            };
            let action = match call.name.trim_start_matches("files ") {
                "create" if call.values.given("folder") => "create-folder",
                action => action,
            };
            let text_flag = piped.as_deref().or(call.values.value("text"));
            let text_flag = text_flag.unwrap_or_default();
            let revision = call.values.value("revision");
            let from = call.one("from").unwrap_or_default();
            let changed = change(action, checkout, path, from, text_flag, revision);
            Some(changed_answer(json, changed, &text))
        }
        _ => None,
    }
}

/// The CLI's `--line`: `Number` of it, a positive safe integer, checked before core runs.
pub(super) fn line_flag(call: &Call) -> Option<Result<Option<u64>, ExitCode>> {
    let Some(v) = call.values.value("line") else {
        return Some(Ok(None));
    };
    let n = crate::shared::formats::js_json::number_of(v);
    if n.fract() == 0.0 && (1.0..=MAX_SAFE as f64).contains(&n) {
        return Some(Ok(Some(n as u64)));
    }
    Some(Err(usage_error(
        call.json,
        "line must be a positive integer",
    )))
}

/// `ignoredFolders`: the folders Git ignores, listed but never walked; outside Git, none.
fn ignored(root: &str) -> HashSet<String> {
    let args = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
        "-z",
    ];
    match crate::git::command::git(root, &args) {
        Some(Ok(listed)) => listed
            .split('\0')
            .filter_map(|p| p.strip_suffix('/'))
            .map(str::to_owned)
            .collect(),
        _ => HashSet::new(),
    }
}

/// `walk` of the folder `from` (`""` is the root): folders first, then names in natural order; `.git`, symlinks and special files
/// skipped; at most MAX_ENTRIES entries and MAX_DEPTH levels. Whether it stopped short, or why
/// the root does not read.
fn walk(
    root: &str,
    from: &str,
    skip: &HashSet<String>,
    visit: &mut dyn FnMut(Value) -> bool,
) -> Result<bool, Refusal> {
    struct Walk<'a> {
        root: &'a str,
        skip: &'a HashSet<String>,
        count: usize,
        incomplete: bool,
    }
    fn folder(
        w: &mut Walk,
        relative: &str,
        depth: usize,
        visit: &mut dyn FnMut(Value) -> bool,
    ) -> Result<bool, Refusal> {
        let dir = Path::new(w.root).join(relative);
        let read = match fs::read_dir(&dir) {
            Ok(read) => read,
            Err(e) if depth == 0 => return Err(io_failure(&e, &dir)),
            Err(_) => {
                w.incomplete = true;
                return Ok(false);
            }
        };
        let mut children = Vec::new();
        for child in read.flatten() {
            let name = child.file_name().to_string_lossy().into_owned();
            let Ok(kind) = child.file_type() else {
                continue;
            };
            children.push((name, kind));
        }
        children.sort_by(|(a, ka), (b, kb)| {
            kb.is_dir()
                .cmp(&ka.is_dir())
                .then_with(|| crate::shared::text::collate::natural_cmp(a, b))
        });
        for (name, kind) in children {
            if name == ".git" || kind.is_symlink() || (!kind.is_file() && !kind.is_dir()) {
                continue;
            }
            w.count += 1;
            if w.count > MAX_ENTRIES {
                return Ok(true);
            }
            let path = if relative.is_empty() {
                name
            } else {
                format!("{relative}/{name}")
            };
            let directory = kind.is_dir();
            let kind = if directory { "directory" } else { "file" };
            if visit(json!({"path": path, "kind": kind, "depth": depth})) {
                return Ok(true);
            }
            if directory && !w.skip.contains(&path) {
                if depth < MAX_DEPTH && folder(w, &path, depth + 1, visit)? {
                    return Ok(true);
                }
                if depth >= MAX_DEPTH {
                    w.incomplete = true;
                }
            }
        }
        Ok(false)
    }
    let mut w = Walk {
        root,
        skip,
        count: 0,
        incomplete: false,
    };
    let stopped = folder(&mut w, from, 0, visit)?;
    Ok(stopped || w.incomplete)
}

/// A filesystem error core does not word, as node's message reads (`internal`).
fn io_failure(e: &std::io::Error, path: &Path) -> Refusal {
    let code = match e.kind() {
        std::io::ErrorKind::NotFound => "ENOENT: no such file or directory",
        std::io::ErrorKind::PermissionDenied => "EACCES: permission denied",
        _ => "EIO: i/o error",
    };
    ("internal", format!("{code}, {}", path.display()))
}

pub(super) type Refusal = (&'static str, String);

/// Why an editor change did not happen: a refusal, or a file changed since it was read
/// (`locked`, with its revision now).
pub(crate) enum Changed {
    Refused(Refusal),
    Stale(String, String),
}

impl From<Refusal> for Changed {
    fn from(refusal: Refusal) -> Self {
        Changed::Refused(refusal)
    }
}

/// A change's answer: the FileChange with no receipt, a refusal, or `locked` with the revision.
pub(crate) fn changed_answer(json: bool, changed: Result<Value, Changed>, text: &str) -> ExitCode {
    match changed {
        Ok(data) => crate::receipts::write::recorded(json, data, text, (Value::Null, None)),
        Err(Changed::Refused((code, message))) => fail(json, code, &message),
        Err(Changed::Stale(message, revision)) => crate::cli::output::fail_with(
            json,
            "locked",
            &message,
            Some(json!({"revision": revision})),
        ),
    }
}

/// editor.ts `writeWorkspaceFile`, `createWorkspaceFile`, `renameWorkspaceFile` and
/// `deleteWorkspaceFile` (`action` write, create, create-folder, rename or delete) on `path` in
/// `checkout`: the FileChange. A rename and a delete take a folder too, and need no revision: a person
/// who acts on a row of the tree has read none. One given is checked.
pub(crate) fn change(
    action: &str,
    checkout: Value,
    path: &str,
    from: &str,
    text: &str,
    revision: Option<&str>,
) -> Result<Value, Changed> {
    let root = checkout["path"].as_str().unwrap_or_default().to_owned();
    let usage = |m: &str| Changed::Refused(("usage", m.to_owned()));
    // checkedText
    let checked_text = || {
        if text.len() > MAX_EDIT || text.contains('\0') {
            return Err(usage(
                "editor text must be UTF-8 without NUL and at most 2 MiB",
            ));
        }
        Ok(())
    };
    // checkRevision: the file read now must be the one the editor read.
    let check_revision = |of: &str| -> Result<(), Changed> {
        let revision = match revision {
            None if matches!(action, "rename" | "delete") => return Ok(()),
            revision => revision.unwrap_or_default(),
        };
        let hex = revision.len() == 64
            && revision
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !hex {
            return Err(usage("expected revision must be a SHA-256 hex digest"));
        }
        let current = read_at_most(checkout.clone(), of, None, MAX_READ)
            .unwrap_or_else(|| Err(("not_found", format!("file {of} is unavailable"))))?;
        let now = current["revision"].as_str().unwrap_or_default();
        if now != revision {
            let message = format!("{of} changed outside Mesa; reload before editing");
            return Err(Changed::Stale(message, now.to_owned()));
        }
        Ok(())
    };
    let target_of = |of: &str, want: Want| -> Result<String, Changed> {
        Ok(checked(&root, of, want)
            .unwrap_or_else(|| Err(("not_found", format!("file {of} is unavailable"))))?)
    };
    let revision_of = |of: &str| -> Result<Value, Changed> {
        let file = read_at_most(checkout.clone(), of, None, MAX_READ)
            .unwrap_or_else(|| Err(("not_found", format!("file {of} is unavailable"))))?;
        Ok(file["revision"].clone())
    };
    let io = |e: std::io::Error, at: &str| Changed::Refused(io_failure(&e, Path::new(at)));
    match action {
        "write" => {
            checked_text()?;
            check_revision(path)?;
            let target = target_of(path, Want::File)?;
            let mode = fs::symlink_metadata(&target)
                .map_err(|e| io(e, &target))?
                .permissions()
                .mode();
            // Reading dropped the file's byte order mark, so saving puts it back.
            let mut start = [0; 3];
            let marked = fs::File::open(&target)
                .and_then(|mut file| file.read_exact(&mut start))
                .is_ok()
                && start == *b"\xef\xbb\xbf"
                && !text.starts_with('\u{feff}');
            let bytes = if marked {
                [&start[..], text.as_bytes()].concat()
            } else {
                text.as_bytes().to_vec()
            };
            check_revision(path)?;
            crate::shared::state::write_atomic(Path::new(&target), &bytes, mode & 0o7777)
                .ok_or_else(|| Changed::Refused(("internal", format!("could not write {path}"))))?;
            // Of what was written, not of a new read: someone else may have written since.
            let revision = crate::shared::hash::sha256(&bytes);
            Ok(json!({"checkout": checkout, "path": path, "revision": revision, "action": "write"}))
        }
        "create" => {
            checked_text()?;
            let target = target_of(path, Want::New)?;
            let created =
                crate::shared::state::create_atomic(Path::new(&target), text.as_bytes(), 0o666)
                    .ok_or_else(|| {
                        Changed::Refused(("internal", format!("could not create {path}")))
                    })?;
            if !created {
                return Err(usage(&format!("file {path} already exists")));
            }
            let revision = revision_of(path)?;
            Ok(
                json!({"checkout": checkout, "path": path, "revision": revision, "action": "create"}),
            )
        }
        "create-folder" => {
            let target = target_of(path, Want::New)?;
            fs::create_dir(&target).map_err(|e| io(e, &target))?;
            Ok(json!({"checkout": checkout, "path": path, "action": "create"}))
        }
        "rename" => {
            check_revision(from)?;
            let source = target_of(from, Want::Any)?;
            let target = target_of(path, Want::New)?;
            let renamed =
                json!({"checkout": checkout, "path": path, "from": from, "action": "rename"});
            if Path::new(&source).is_dir() {
                if Path::new(&target).starts_with(&source) {
                    return Err(usage(&format!("{from} cannot be moved into itself")));
                }
                // A folder's rename replaces an empty folder at most, never a file.
                fs::rename(&source, &target).map_err(|e| io(e, &target))?;
                return Ok(renamed);
            }
            check_revision(from)?;
            // A destination appearing meanwhile must survive: a rename would replace it.
            match fs::hard_link(&source, &target) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    return Err(usage(&format!("file {path} already exists")));
                }
                Err(e) => return Err(io(e, &target)),
            }
            fs::remove_file(&source).map_err(|e| io(e, &source))?;
            if revision.is_none() {
                return Ok(renamed);
            }
            let revision = revision_of(path)?;
            Ok(
                json!({"checkout": checkout, "path": path, "from": from, "revision": revision, "action": "rename"}),
            )
        }
        _ => {
            let target = target_of(path, Want::Any)?;
            check_revision(path)?;
            crate::files::trash::trash(&target)
                .map_err(|f| Changed::Refused((f.code, f.message)))?;
            Ok(json!({"checkout": checkout, "path": path, "action": "delete"}))
        }
    }
}

/// files/link.ts `resolveSessionFileLink`: terminal text read as a place in the session's own
/// checkout (its folder, else the project's root). A line past the end is the editor's to clamp.
fn link(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let sessions = crate::profile::context::path(call, "sessions")?;
    let session =
        crate::sessions::record::store::find(std::path::Path::new(&sessions), id)?.ok()??;
    if let Err(code) = crate::profile::config::open(call)? {
        return Some(code);
    }
    let project = session.get("project")?.as_str()?;
    let folder = session
        .get("cwd")
        .or_else(|| session.get("worktree").map(|w| &w["path"]))
        .and_then(Value::as_str);
    let registry = crate::projects::registry::registry(std::path::Path::new(
        &crate::profile::context::path(call, "registry")?,
    ))?;
    let at = match crate::git::command::resolve_checkout(&registry, project, folder) {
        Ok(at) => at,
        Err(failed) => return Some(fail(json, failed.code, &failed.message)),
    };
    let Some((path, line)) = file_target(call.one("target")?) else {
        return Some(usage_error(json, "file link needs a path"));
    };
    let Some(line) = line.unwrap_or(Some(1)) else {
        return Some(usage_error(json, "file link line is invalid"));
    };
    let path = if path.starts_with('/') {
        crate::worktrees::create::relative(&at, &crate::sessions::record::opened::absolute(path)?)
    } else {
        path.to_owned()
    };
    if let Err((code, message)) = checked_file(&at, &path)? {
        return Some(fail(json, code, &message));
    }
    let data = json!({"project": project, "checkout": at, "path": path, "line": line});
    let text = format!("{project}: {path}:{line}");
    Some(say_data(json, &data, &text))
}

/// file-target.ts `parseFileTarget`: the path and the line it names (`Some(None)`: past a safe
/// integer), or `None` with no path; `.` stops at a line terminator, as JavaScript's does.
fn file_target(target: &str) -> Option<(&str, Option<Option<u64>>)> {
    let target = crate::shared::formats::schema::js_trim(target);
    if target.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    let digits = |s: &str, first: bool| {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (!first || !s.starts_with('0'))
    };
    // The shortest path whose rest is `:line` or `:line:column`, else all of it.
    let (path, line) = target
        .char_indices()
        .map(|(i, _)| i)
        .find_map(|i| {
            let rest = target[i..].strip_prefix(':')?;
            let line = rest.split_once(':').map_or(rest, |(l, _)| l);
            let column = rest.split_once(':').map(|(_, c)| c);
            (digits(line, true) && column.is_none_or(|c| digits(c, false)))
                .then(|| (&target[..i], Some(line)))
        })
        .unwrap_or((target, None));
    if path.is_empty() {
        return None;
    }
    let line = line.map(|l| l.parse::<u64>().ok().filter(|n| *n <= MAX_SAFE));
    Some((path, line))
}

/// The text of `path` in the last commit, empty and `tracked: false` when that has no such file.
fn head(checkout: Value, path: &str) -> Result<Value, Refusal> {
    let relative = git_path::port::relative_file_path(path.to_owned())
        .map_err(|message| ("usage", message))?;
    let root = checkout["path"].as_str().unwrap_or_default();
    let spec = format!("HEAD:./{relative}");
    let args = ["-C", root, "show", &spec];
    let ran = crate::shared::process::run_bytes_at_most("git", &args, 10, None, MAX_READ as u64)
        .flatten()
        .ok_or_else(|| ("internal", "git did not answer".to_owned()))?;
    let (tracked, bytes) = ran;
    let text = if tracked { bytes } else { Vec::new() };
    let text =
        String::from_utf8(text).map_err(|_| ("usage", format!("{path} is not UTF-8 text")))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    Ok(json!({"checkout": checkout, "path": path, "text": text, "tracked": tracked}))
}

/// `readWorkspaceFile`: the file at `path`, checked part by part, as UTF-8 text with its sha256,
/// refused past 64 KiB: a file shown inside something else. The editor reads up to MAX_READ.
pub fn read(checkout: Value, path: &str, line: Option<u64>) -> Option<Result<Value, Refusal>> {
    read_at_most(checkout, path, line, MAX_TEXT)
}

/// `read`, up to the 2 MiB the editor changes: a new file as part of a diff.
pub fn read_for_diff(checkout: Value, path: &str) -> Option<Result<Value, Refusal>> {
    read_at_most(checkout, path, None, MAX_EDIT)
}

fn read_at_most(
    checkout: Value,
    path: &str,
    line: Option<u64>,
    most: usize,
) -> Option<Result<Value, Refusal>> {
    let root = checkout["path"].as_str()?.to_owned();
    let target = match checked(&root, path, Want::File)? {
        Ok(target) => target,
        Err(refusal) => return Some(Err(refusal)),
    };
    let failed = |e: std::io::Error| Some(Err(io_failure(&e, Path::new(&target))));
    let mut file = match fs::File::open(&target) {
        Ok(file) => file,
        Err(e) => return failed(e),
    };
    match file.metadata() {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => return Some(Err(("usage", format!("{path} is not a regular file")))),
        Err(e) => return failed(e),
    }
    let mut bytes = Vec::new();
    if let Err(e) = file.by_ref().take(most as u64 + 1).read_to_end(&mut bytes) {
        return failed(e);
    }
    let usage = |m: String| Some(Err(("usage", m)));
    if bytes.len() > most {
        let limit = if most < 1 << 20 {
            format!("{} KiB", most >> 10)
        } else {
            format!("{} MiB", most >> 20)
        };
        return usage(format!("{path} exceeds the {limit} editor limit"));
    }
    if bytes.contains(&0) {
        return usage(format!("{path} is binary"));
    }
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return usage(format!("{path} is not UTF-8 text"));
    };
    // TextDecoder drops a leading byte order mark.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines = text.split('\n').count() as u64;
    if line.is_some_and(|l| l > lines) {
        return usage(format!("line must be between 1 and {lines}"));
    }
    let revision: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut data = json!({"checkout": checkout, "path": path, "text": text, "revision": revision, "lines": lines});
    if let Some(line) = line {
        data["targetLine"] = json!(line);
    }
    if bytes.len() > MAX_EDIT {
        data["readOnly"] = json!(true);
    }
    Some(Ok(data))
}

/// `createCheckedFilePath`: the missing parent folders made, each a plain folder inside the
/// checkout, then `checkedFilePath` of a file to create.
pub fn create_checked(root: &str, path: &str) -> Option<Result<String, Refusal>> {
    let parts = match git_path::port::relative_file_path(path.to_owned()) {
        Ok(p) => p,
        Err(message) => return Some(Err(("usage", message))),
    };
    let parts: Vec<&str> = parts.split('/').collect();
    let canonical = fs::canonicalize(root).ok()?;
    let mut parent = canonical.clone();
    for part in &parts[..parts.len() - 1] {
        let target = parent.join(part);
        match fs::create_dir(&target) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return None,
        }
        let stat = fs::symlink_metadata(&target).ok()?;
        if !stat.is_dir() || stat.file_type().is_symlink() {
            return Some(Err(("usage", format!("{path} has an unsafe parent"))));
        }
        parent = fs::canonicalize(&target).ok()?;
        if !parent.starts_with(&canonical) {
            return Some(Err(("usage", format!("{path} leaves the checkout"))));
        }
    }
    checked(root, path, Want::New)
}

/// `checkedFilePath` of an existing file.
pub fn checked_file(root: &str, path: &str) -> Option<Result<String, Refusal>> {
    checked(root, path, Want::File)
}

/// What a path must lead to.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Want {
    /// Nothing yet, in a folder that is there.
    New,
    File,
    Folder,
    /// A file or a folder.
    Any,
}

/// `checkedFilePath`: each part below the checkout must exist, cross no symlink and stay inside.
pub(crate) fn checked(root: &str, path: &str, want: Want) -> Option<Result<String, Refusal>> {
    let parts = match git_path::port::relative_file_path(path.to_owned()) {
        Ok(p) => p,
        Err(message) => return Some(Err(("usage", message))),
    };
    let parts: Vec<&str> = parts.split('/').collect();
    let canonical = fs::canonicalize(root).ok()?;
    let mut parent = canonical.clone();
    for (index, part) in parts.iter().enumerate() {
        let target = parent.join(part);
        let stat = match fs::symlink_metadata(&target) {
            Ok(stat) => stat,
            // A file to create is missing, where the rest of the path must lead.
            Err(e)
                if want == Want::New
                    && index == parts.len() - 1
                    && e.kind() == std::io::ErrorKind::NotFound =>
            {
                return Some(Ok(target.to_str()?.to_owned()));
            }
            Err(_) => return Some(Err(("not_found", format!("file {path} is unavailable")))),
        };
        let refuse = |m: String| Some(Err(("usage", m)));
        if stat.file_type().is_symlink() {
            return refuse(format!("file {path} crosses a symlink"));
        }
        if index == parts.len() - 1 {
            if want == Want::New {
                return refuse(format!("file {path} already exists"));
            }
            if want == Want::Folder && !stat.is_dir() {
                return refuse(format!("{path} is not a folder"));
            }
            if !stat.is_file() && !(stat.is_dir() && want != Want::File) {
                return refuse(format!("{path} is not a regular file"));
            }
        } else {
            if !stat.is_dir() {
                return refuse(format!("{path} has a non-directory parent"));
            }
            parent = fs::canonicalize(&target).ok()?;
            if !parent.starts_with(&canonical) {
                return refuse(format!("file {path} leaves the checkout"));
            }
        }
    }
    Some(Ok(parent.join(parts.last()?).to_str()?.to_owned()))
}
