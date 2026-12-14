//! A project checkout's files as core's files/browse.ts and editor.ts read them: a bounded tree,
//! a search by name, one UTF-8 file with its revision, and a session's terminal file link. Symlinks are never followed; a name
//! the collation does not cover, or an unexpected read error, goes to the original.

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};

const MAX_ENTRIES: usize = 1500;
const MAX_RESULTS: usize = 100;
const MAX_DEPTH: usize = 12;
const MAX_TEXT: usize = 64 * 1024;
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
            let checkout = match crate::git::selected_checkout(call, call.one("project")?)? {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let path = call.one("path")?;
            Some(match read(checkout, path, line)? {
                Ok(file) => {
                    let text = file["text"].as_str()?.to_owned();
                    say_data(json, &file, &text)
                }
                Err((code, message)) => fail(json, code, &message),
            })
        }
        // An external editor argv is one config.rs leaves to the original, so an opened config
        // has none, which openExternalFile refuses before it reads the file.
        "files open" => {
            if let Err(code) = line_flag(call)? {
                return Some(code);
            }
            if let Err(code) = crate::git::selected_checkout(call, call.one("project")?)? {
                return Some(code);
            }
            let message = "configure editor.external as absolute executable argv with {file}";
            Some(usage_error(json, message))
        }
        "files tree" => {
            let checkout = match crate::git::selected_checkout(call, call.one("project")?)? {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let root = checkout["path"].as_str()?.to_owned();
            let skip = ignored(&root)?;
            let mut entries = Vec::new();
            let truncated = walk(&root, &skip, &mut |entry| {
                entries.push(entry);
                false
            })?;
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
            let content = call.values.given("content");
            let query = call.one("query")?;
            let checkout = match crate::git::selected_checkout(call, call.one("project")?)? {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let term = crate::schema::js_trim(query).to_lowercase();
            if term.is_empty() {
                return Some(usage_error(json, "search query is required"));
            }
            let root = checkout["path"].as_str()?.to_owned();
            let skip = ignored(&root)?;
            let mut hits = Vec::new();
            let truncated = walk(&root, &skip, &mut |entry| {
                let path = entry["path"].as_str().unwrap_or_default();
                if entry["kind"] != "file" {
                    return false;
                }
                if !content {
                    if path.to_lowercase().contains(&term) {
                        hits.push(json!({"path": path, "line": 1, "preview": path}));
                    }
                    return hits.len() >= MAX_RESULTS;
                }
                // A file over 64 KiB, or one readWorkspaceFile refuses, is passed over.
                let size = std::fs::metadata(Path::new(&root).join(path)).map_or(0, |m| m.len());
                if size > MAX_TEXT as u64 {
                    return false;
                }
                let Some(Ok(file)) = read(checkout.clone(), path, None) else {
                    return false;
                };
                for (index, line) in file["text"]
                    .as_str()
                    .unwrap_or_default()
                    .split('\n')
                    .enumerate()
                {
                    if line.to_lowercase().contains(&term) {
                        let preview = crate::tickets::utf16_head(line, 240).unwrap_or(line);
                        hits.push(json!({"path": path, "line": index + 1, "preview": preview}));
                        if hits.len() >= MAX_RESULTS {
                            break;
                        }
                    }
                }
                hits.len() >= MAX_RESULTS
            })?;
            let text = hits
                .iter()
                .map(|h| {
                    format!(
                        "{}:1: {}",
                        h["path"].as_str().unwrap_or_default(),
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
            let text = if content {
                hits.iter()
                    .map(|h| {
                        format!(
                            "{}:{}: {}",
                            h["path"].as_str().unwrap_or_default(),
                            h["line"],
                            h["preview"].as_str().unwrap_or_default()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                text
            };
            let text = if text.is_empty() {
                "no matches".to_owned()
            } else {
                text
            };
            let data = json!({"checkout": checkout, "query": query, "mode": mode, "hits": hits, "truncated": truncated});
            Some(say_data(json, &data, &text))
        }
        "files write" | "files create" | "files rename" | "files delete" => {
            let checkout = match crate::git::selected_checkout(call, call.one("project")?)? {
                Ok(checkout) => checkout,
                Err(code) => return Some(code),
            };
            let root = checkout["path"].as_str()?.to_owned();
            let usage = |m: &str| Some(usage_error(json, m));
            let text = call.values.value("text").unwrap_or_default();
            let text_ok = text.len() <= MAX_TEXT && !text.contains('\0');
            let revision_ok = |r: &str| {
                r.len() == 64 && r.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            };
            const TEXT: &str = "editor text must be UTF-8 without NUL and at most 64 KiB";
            const REVISION: &str = "expected revision must be a SHA-256 hex digest";
            let path = call.one("path")?;
            match call.name.as_str() {
                "files write" if !text_ok => usage(TEXT),
                "files write" | "files rename" if !revision_ok(call.values.value("revision")?) => {
                    usage(REVISION)
                }
                "files create" if !text_ok => usage(TEXT),
                "files create" | "files delete" => {
                    match checked(&root, path, call.name == "files create")? {
                        Err((code, message)) => Some(fail(json, code, &message)),
                        Ok(_)
                            if call.name == "files delete"
                                && !revision_ok(call.values.value("revision")?) =>
                        {
                            usage(REVISION)
                        }
                        Ok(_) => None,
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// The CLI's `--line` (`Number`, a positive safe integer), checked before core runs; `None` for
/// a value only Node reads the same way.
fn line_flag(call: &Call) -> Option<Result<Option<u64>, ExitCode>> {
    let Some(v) = call.values.value("line") else {
        return Some(Ok(None));
    };
    if !v.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match v.parse::<u64>().ok().filter(|n| (1..=MAX_SAFE).contains(n)) {
        Some(n) => Some(Ok(Some(n))),
        None if v.len() < 20 => Some(Err(usage_error(
            call.json,
            "line must be a positive integer",
        ))),
        None => None,
    }
}

/// `ignoredFolders`: the folders Git ignores, listed but never walked; outside Git, none.
fn ignored(root: &str) -> Option<HashSet<String>> {
    let args = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--directory",
        "-z",
    ];
    Some(match crate::git::git(root, &args)? {
        Ok(listed) => listed
            .split('\0')
            .filter_map(|p| p.strip_suffix('/'))
            .map(str::to_owned)
            .collect(),
        Err(()) => HashSet::new(),
    })
}

/// `walk`: folders first, then names by `localeCompare`; `.git`, symlinks and special files
/// skipped; at most MAX_ENTRIES entries and MAX_DEPTH levels. Whether it stopped short, or
/// `None` for a name outside the collation or an unreadable root.
fn walk(root: &str, skip: &HashSet<String>, visit: &mut dyn FnMut(Value) -> bool) -> Option<bool> {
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
    ) -> Option<bool> {
        let dir = Path::new(w.root).join(relative);
        let read = match fs::read_dir(&dir) {
            Ok(read) => read,
            Err(_) if relative.is_empty() => return None,
            Err(_) => {
                w.incomplete = true;
                return Some(false);
            }
        };
        let mut children = Vec::new();
        for child in read {
            let child = child.ok()?;
            let name = child.file_name().into_string().ok()?;
            let kind = child.file_type().ok()?;
            children.push((name, kind));
        }
        children.sort_by(|(a, ka), (b, kb)| {
            kb.is_dir()
                .cmp(&ka.is_dir())
                .then_with(|| crate::collate::locale_cmp(a, b))
        });
        for (name, kind) in children {
            if name == ".git" || kind.is_symlink() || (!kind.is_file() && !kind.is_dir()) {
                continue;
            }
            w.count += 1;
            if w.count > MAX_ENTRIES {
                return Some(true);
            }
            let path = if relative.is_empty() {
                name
            } else {
                format!("{relative}/{name}")
            };
            let directory = kind.is_dir();
            let kind = if directory { "directory" } else { "file" };
            if visit(json!({"path": path, "kind": kind, "depth": depth})) {
                return Some(true);
            }
            if directory && !w.skip.contains(&path) {
                if depth < MAX_DEPTH && folder(w, &path, depth + 1, visit)? {
                    return Some(true);
                }
                if depth >= MAX_DEPTH {
                    w.incomplete = true;
                }
            }
        }
        Some(false)
    }
    let mut w = Walk {
        root,
        skip,
        count: 0,
        incomplete: false,
    };
    let stopped = folder(&mut w, "", 0, visit)?;
    Some(stopped || w.incomplete)
}

type Refusal = (&'static str, String);

/// files/link.ts `resolveSessionFileLink`: terminal text read as a place in the session's own
/// checkout (its folder, else the project's root), the file there read to check the line.
fn link(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    if let Some(code) = crate::lookups::session(call, id) {
        return Some(code);
    }
    let sessions = crate::profile::path(call, "sessions")?;
    let session = crate::records::find(std::path::Path::new(&sessions), id)?.ok()??;
    if let Err(code) = crate::config::open(call)? {
        return Some(code);
    }
    let project = session.get("project")?.as_str()?;
    let folder = session
        .get("cwd")
        .or_else(|| session.get("worktree").map(|w| &w["path"]))
        .and_then(Value::as_str);
    let registry = crate::projects::registry(std::path::Path::new(&crate::profile::path(
        call, "registry",
    )?))?;
    let at = match crate::git::resolve_checkout(&registry, project, folder) {
        Ok(at) => at,
        Err(failed) => return Some(fail(json, failed.code, &failed.message)),
    };
    let root =
        fs::canonicalize(registry.iter().find(|e| e["name"] == project)?["path"].as_str()?).ok()?;
    let checkout = json!({"project": project, "path": at, "registered": Path::new(&at) == root});
    let Some((path, line)) = file_target(call.one("target")?) else {
        return Some(usage_error(json, "file link needs a path"));
    };
    let Some(line) = line.unwrap_or(Some(1)) else {
        return Some(usage_error(json, "file link line is invalid"));
    };
    let path = if path.starts_with('/') {
        crate::worktree_create::relative(&at, &crate::opened::absolute(path)?)
    } else {
        path.to_owned()
    };
    let file = match read(checkout, &path, Some(line))? {
        Ok(file) => file,
        Err((code, message)) => return Some(fail(json, code, &message)),
    };
    let data = json!({"project": project, "checkout": at, "path": file["path"], "line": line});
    let text = format!("{project}: {}:{line}", file["path"].as_str()?);
    Some(say_data(json, &data, &text))
}

/// file-target.ts `parseFileTarget`: the path and the line it names (`Some(None)`: past a safe
/// integer), or `None` with no path; `.` stops at a line terminator, as JavaScript's does.
fn file_target(target: &str) -> Option<(&str, Option<Option<u64>>)> {
    let target = crate::schema::js_trim(target);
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

/// `readWorkspaceFile`: the file at `path`, checked part by part, as UTF-8 text with its sha256.
pub fn read(checkout: Value, path: &str, line: Option<u64>) -> Option<Result<Value, Refusal>> {
    let root = checkout["path"].as_str()?.to_owned();
    let target = match checked(&root, path, false)? {
        Ok(target) => target,
        Err(refusal) => return Some(Err(refusal)),
    };
    let mut file = fs::File::open(&target).ok()?;
    if !file.metadata().ok()?.is_file() {
        return Some(Err(("usage", format!("{path} is not a regular file"))));
    }
    let mut bytes = Vec::new();
    file.by_ref()
        .take(MAX_TEXT as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    let usage = |m: String| Some(Err(("usage", m)));
    if bytes.len() > MAX_TEXT {
        return usage(format!("{path} exceeds the 64 KiB editor limit"));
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
    checked(root, path, true)
}

/// `checkedFilePath` of an existing file.
pub fn checked_file(root: &str, path: &str) -> Option<Result<String, Refusal>> {
    checked(root, path, false)
}

/// `checkedFilePath`: each part below the checkout must exist, cross no symlink and stay inside.
fn checked(root: &str, path: &str, create: bool) -> Option<Result<String, Refusal>> {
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
                if create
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
            if create {
                return refuse(format!("file {path} already exists"));
            }
            if !stat.is_file() {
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
