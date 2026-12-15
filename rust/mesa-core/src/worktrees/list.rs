//! `worktrees list` (listWorktrees, withDetails): Git's inventory of a project's checkouts, each
//! with its state, uncommitted changes, commits ahead of the default branch, when it was made, and
//! the operation it is stopped in, and the unfinished sessions holding it (checkoutHolders).

use std::path::Path;
use std::process::ExitCode;
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};
use crate::sessions::window::tmux::Failed;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // The CLI's filters: an empty one filters nothing.
    let flag = |name: &str| call.values.value(name).filter(|v| !v.is_empty());
    let state = flag("state");
    if state.is_some_and(|s| !["ready", "locked", "stale", "detached", "recycled"].contains(&s)) {
        let message = "state must be ready, locked, stale, detached, or recycled";
        return Some(usage_error(json, message));
    }
    if call.values.given("refresh") && !call.values.given("sizes") {
        return Some(usage_error(json, "--refresh needs --sizes"));
    }
    let project = call.arg("project");
    let Inventory { root, mut rows, .. } = match inventory(call, project) {
        Ok(inventory) => inventory,
        Err(code) => return Some(code),
    };
    let marks = match crate::worktrees::marks::read(call) {
        Ok(marks) => marks,
        Err(failure) => return Some(failure.answer(json)),
    };
    for row in &mut rows {
        if marks
            .get(row["path"].as_str().unwrap_or_default())
            .is_some_and(|m| m["pinned"] == true)
        {
            row["pinned"] = json!(true);
        }
    }
    let (branch, holder) = (flag("branch"), flag("holder"));
    rows.retain(|r| {
        branch.is_none_or(|b| r["branch"].as_str().is_some_and(|x| x.contains(b)))
            && holder.is_none_or(|h| {
                r["holders"]
                    .as_array()
                    .is_some_and(|hs| hs.iter().any(|x| x["id"] == h))
            })
            && state.is_none_or(|s| r["state"] == s)
    });
    let base = match rows.iter().find(|r| r["main"] == true) {
        None => None,
        Some(_) => match default_ref(call, project, &root) {
            Ok(base) => base,
            Err(failed) => return Some(failed.print(json)),
        },
    };
    for row in &mut rows {
        if row["state"] == "stale" || row["state"] == "locked" {
            continue;
        }
        if let Err(failed) = details(row, base.as_deref()) {
            return Some(failed.print(json));
        }
    }
    if call.values.given("sizes") {
        let file = crate::profile::context::path_of(call, "worktreeSizes");
        let paths: Vec<String> = rows
            .iter()
            .map(|r| r["path"].as_str().unwrap_or_default().to_owned())
            .collect();
        let sizes = match measure_sizes(Path::new(&file), &paths, call.values.given("refresh")) {
            Ok(sizes) => sizes,
            Err(failure) => return Some(failure.answer(json)),
        };
        for (row, (bytes, at)) in rows.iter_mut().zip(sizes) {
            row["sizeBytes"] = bytes.map_or(Value::Null, crate::shared::js_json::number);
            row["sizeAt"] = json!(at);
        }
    }
    let text = rows
        .iter()
        .map(|r| {
            let label = if r["main"] == true {
                "main"
            } else {
                r["branch"].as_str().unwrap_or("detached")
            };
            let holders: Vec<&str> = r["holders"]
                .as_array()
                .map(|hs| hs.iter().filter_map(|h| h["id"].as_str()).collect())
                .unwrap_or_default();
            let size = match (r.get("sizeAt"), r["sizeBytes"].as_f64()) {
                (None, _) => String::new(),
                (Some(_), Some(bytes)) => format!("  {}", format_bytes(bytes)),
                (Some(_), None) => "  size unknown".to_owned(),
            };
            format!(
                "{label}  {}  {}{size}  {}",
                r["path"].as_str().unwrap_or_default(),
                r["state"].as_str().unwrap_or_default(),
                holders.join(",")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let text = if text.is_empty() {
        "no worktrees".to_string()
    } else {
        text
    };
    Some(say_data(json, &Value::Array(rows), &text))
}

/// `listWorktrees` unfiltered: Git's inventory of `project`'s checkouts, each with its state and
/// the unfinished sessions holding it, beside the root and the records read; or core's answer.
pub(crate) struct Inventory {
    pub root: String,
    pub records: Vec<Value>,
    pub rows: Vec<Value>,
}

pub(crate) fn inventory(call: &Call, project: &str) -> Result<Inventory, ExitCode> {
    let json = call.json;
    let checkout = match crate::git::command::opened_checkout(call, project) {
        Some(checkout) => checkout?,
        None => {
            return Err(crate::cli::output::fail(
                json,
                "internal",
                "the checkout did not resolve",
            ));
        }
    };
    // A resolved checkout always has its path.
    let root = checkout["path"].as_str().unwrap_or_default().to_owned();
    let sessions = crate::profile::context::path_of(call, "sessions");
    let records: Vec<Value> = match crate::sessions::record::store::listed(Path::new(&sessions)) {
        Ok(records) => records.into_iter().map(Value::Object).collect(),
        Err(failed) => return Err(failed.answer(json)),
    };
    let recycle = format!(
        "{}/recycle/",
        crate::profile::context::path_of(call, "root")
    );
    let listed = match listing(&root) {
        Ok(listed) => listed,
        Err(failed) => return Err(failed.print(json)),
    };
    let mut rows = Vec::new();
    for listed in listed {
        let path = listed.path.as_str();
        let available = Path::new(path).exists();
        let path = if available {
            match std::fs::canonicalize(path) {
                Ok(real) => real.to_string_lossy().into_owned(),
                Err(e) => {
                    let message = crate::shared::state::node_error(&e, "realpath", path);
                    return Err(crate::cli::output::fail(json, "internal", &message));
                }
            }
        } else {
            path.to_owned()
        };
        let state = if !available || listed.prunable {
            "stale"
        } else if listed.locked.is_some() {
            "locked"
        } else if path.starts_with(&recycle) {
            "recycled"
        } else if listed.detached {
            "detached"
        } else {
            "ready"
        };
        let mut row = json!({"path": path});
        if let Some(branch) = listed.branch.filter(|b| !b.is_empty()) {
            row["branch"] = json!(branch);
        }
        if let Some(head) = listed.head.filter(|h| !h.is_empty()) {
            row["head"] = json!(head);
        }
        row["main"] = json!(path == root);
        row["state"] = json!(state);
        let holders: Vec<Value> =
            crate::sessions::record::holders::checkout_holders(&records, project, &root, &path)
                .into_iter()
                .map(|r| {
                    let mut holder = json!({"id": r["id"]});
                    if crate::shared::js_json::truthy(&r["name"]) {
                        holder["name"] = r["name"].clone();
                    }
                    holder["state"] = r["lastState"]["state"].clone();
                    holder["at"] = r["lastState"]["at"].clone();
                    holder
                })
                .collect();
        row["holders"] = Value::Array(holders);
        rows.push(row);
    }
    Ok(Inventory {
        root,
        records,
        rows,
    })
}

pub(crate) struct Listed {
    pub path: String,
    pub head: Option<String>,
    pub branch: Option<String>,
    detached: bool,
    /// Why git locked it, empty for no reason given.
    pub locked: Option<String>,
    prunable: bool,
}

/// `gitWorktrees` with core's errors: a failed listing's usage error, a git that does not answer.
pub(crate) fn listing(root: &str) -> Result<Vec<Listed>, Failed> {
    let ran = crate::shared::process::run(
        "git",
        &["-C", root, "worktree", "list", "--porcelain", "-z"],
        5,
    )
    .ok_or_else(|| Failed::new("internal", "git did not answer within 5 s"))?;
    if !ran.ok {
        let detail = ran.detail().unwrap_or_default();
        return Err(Failed::new(
            "usage",
            format!("cannot list worktrees: {detail}"),
        ));
    }
    let listed = ran.stdout;
    let mut rows = Vec::new();
    let mut row: Option<Listed> = None;
    for field in listed.split('\0') {
        if field.is_empty() {
            rows.extend(row.take());
        } else if let Some(path) = field.strip_prefix("worktree ") {
            row = Some(Listed {
                path: path.to_owned(),
                head: None,
                branch: None,
                detached: false,
                locked: None,
                prunable: false,
            });
        } else if let Some(r) = row.as_mut() {
            if let Some(head) = field.strip_prefix("HEAD ") {
                r.head = Some(head.to_owned());
            } else if let Some(branch) = field.strip_prefix("branch refs/heads/") {
                r.branch = Some(branch.to_owned());
            } else if field == "detached" {
                r.detached = true;
            } else if let Some(rest) = field.strip_prefix("locked") {
                r.locked = Some(rest.get(1..).unwrap_or_default().to_owned());
            } else if field.starts_with("prunable") {
                r.prunable = true;
            }
        }
    }
    rows.extend(row);
    Ok(rows)
}

/// `defaultBranchRef`: mesa.yaml's worktrees.base over the profile's, else origin's default
/// branch, else the branch the root is on; `None` where `default_ref` gives core's error.
pub(crate) fn default_branch(call: &Call, project: &str, root: &str) -> Option<Option<String>> {
    default_ref(call, project, root).ok()
}

/// `defaultBranchRef` with core's errors: the registry, the project's mesa.yaml or the profile's
/// config that does not read, a project the registry lacks, git that does not answer.
pub(crate) fn default_ref(
    call: &Call,
    project: &str,
    root: &str,
) -> Result<Option<String>, Failed> {
    let config =
        crate::profile::config::read(Path::new(&crate::profile::context::path_of(call, "config")))?
            .unwrap_or_default();
    let file = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(Path::new(&file))?;
    // findProject, then readProjectFile.
    let entry = registry
        .iter()
        .find(|e| e["name"] == project)
        .ok_or_else(|| {
            Failed::new(
                "not_found",
                format!("no project named {project}; see mesa projects"),
            )
        })?;
    let dir = entry["path"].as_str().unwrap_or_default();
    let yaml = Path::new(dir).join("mesa.yaml");
    if !yaml.exists() {
        let message = format!("no mesa.yaml in {dir}; add one or run mesa register {dir} --create");
        return Err(Failed::new("not_found", message));
    }
    let file = crate::projects::registry::project_full(dir)?;
    let base = file["worktrees"]["base"]
        .as_str()
        .or(config["worktrees"]["base"].as_str());
    if let Some(base) = base {
        return Ok(Some(base.to_owned()));
    }
    // checkoutDefault: git's answer, trimmed, when it ran and said something.
    let ask = |args: &[&str]| -> Result<Option<String>, Failed> {
        let ran = crate::git::command::command(root, args, 5)?;
        Ok(Some(crate::shared::schema::js_trim(&ran.stdout).to_owned())
            .filter(|s| ran.ok && !s.is_empty()))
    };
    match ask(&["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"])? {
        Some(found) => Ok(Some(found)),
        None => ask(&["symbolic-ref", "--short", "-q", "HEAD"]),
    }
}

/// `withDetails` for one readable row.
fn details(row: &mut Value, base: Option<&str>) -> Result<(), Failed> {
    let path = row["path"].as_str().unwrap_or_default().to_owned();
    let status = crate::git::command::command(
        &path,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        5,
    )?;
    if status.ok {
        row["changes"] = count_changes(&status.stdout);
    }
    if let (Some(base), Some(head), false) = (base, row["head"].as_str(), row["main"] == true) {
        let range = format!("{base}..{head}");
        let ran = crate::git::command::command(&path, &["rev-list", "--count", &range], 5)?;
        if ran.ok {
            let trimmed = crate::shared::schema::js_trim(&ran.stdout);
            // Number(''): 0; anything else not a count is NaN, left out.
            if trimmed.is_empty() {
                row["ahead"] = json!(0);
            } else if let Ok(n) = trimmed.parse::<u64>() {
                row["ahead"] = json!(n);
            }
        }
    }
    if row["main"] != true
        && let Ok(meta) = std::fs::metadata(&path)
        && let Ok(created) = meta.created()
    {
        let ms = match created.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_millis() as i64,
            Err(before) => -(before.duration().as_millis() as i64),
        };
        row["createdAt"] = json!(crate::shared::state::iso(ms));
    }
    if let Some(operation) = crate::git::command::operation_in(&path)? {
        row["operation"] = json!(operation);
    }
    Ok(())
}

/// FRESH_MS: how long a measured size, or a null one, is reused.
const FRESH_MS: i64 = 10 * 60_000;

/// worktrees/sizes.ts `measureSizes`: each path's size on disk (`du -sk`, four at once, 60 s
/// each) and when it was measured, reused from the cache `file` for 10 minutes unless
/// `refresh`; a size that cannot be measured is null. New sizes are written back under the lock.
pub(crate) fn measure_sizes(
    file: &Path,
    paths: &[String],
    refresh: bool,
) -> Result<Vec<(Option<f64>, String)>, crate::cli::output::Failure> {
    let now = crate::shared::state::now_ms();
    let at = crate::shared::state::iso(now);
    // readCache: a cache that does not read is dropped.
    let entry = |v: &Value| {
        let o = v.as_object()?;
        let fine = o.len() == 2
            && (o.get("bytes")?.is_null() || o["bytes"].is_number())
            && o.get("at")?.is_string();
        fine.then_some(())
    };
    let valid = |v: &Value| {
        v.as_object()
            .is_some_and(|m| m.values().all(|e| entry(e).is_some()))
    };
    let cached = match crate::shared::state::read_json(file) {
        Some(Some(v)) if valid(&v) => v,
        Some(None) => json!({}),
        _ => {
            let _ = std::fs::remove_file(file);
            json!({})
        }
    };
    let young = |hit: &Value| {
        hit["at"]
            .as_str()
            .and_then(crate::shared::schema::iso_ms)
            .is_some_and(|t| now - t < FRESH_MS)
    };
    let mut measured: Vec<(Option<f64>, String)> = Vec::new();
    for chunk in paths.chunks(4) {
        let sizes: Vec<(Option<f64>, String)> = std::thread::scope(|s| {
            let runs: Vec<_> = chunk
                .iter()
                .map(|path| {
                    let hit = cached.get(path).filter(|h| !refresh && young(h)).cloned();
                    let at = at.clone();
                    s.spawn(move || match hit {
                        Some(hit) => (
                            hit["bytes"].as_f64(),
                            hit["at"].as_str().unwrap_or_default().to_owned(),
                        ),
                        None => {
                            let du = crate::shared::process::run("du", &["-sk", path], 60);
                            (du.filter(|r| r.ok).and_then(|r| du_bytes(&r.stdout)), at)
                        }
                    })
                })
                .collect();
            runs.into_iter()
                .map(|r| r.join().unwrap_or((None, String::new())))
                .collect()
        });
        measured.extend(sizes);
    }
    let news: Vec<(&String, &(Option<f64>, String))> = paths
        .iter()
        .zip(&measured)
        .filter(|(path, (_, at))| cached[path.as_str()]["at"].as_str() != Some(at.as_str()))
        .collect();
    if !news.is_empty() {
        use crate::shared::state::{Change, change_json};
        let changed = change_json::<(), crate::cli::output::Failure>(file, |current| {
            let mut kept = serde_json::Map::new();
            if let Some(current) = current.and_then(Value::as_object) {
                for (path, size) in current {
                    if young(size) {
                        kept.insert(path.clone(), size.clone());
                    }
                }
            }
            for (path, (bytes, at)) in &news {
                let bytes = bytes.map_or(Value::Null, crate::shared::js_json::number);
                kept.insert((*path).clone(), json!({"bytes": bytes, "at": at}));
            }
            Change::Next(Value::Object(kept), ())
        });
        match changed {
            Some(Ok(())) => {}
            Some(Err(failure)) => return Err(failure),
            None => return Err(crate::profile::fresh::unchanged(file)),
        }
    }
    Ok(measured)
}

/// sizes.ts `duBytes`: bytes from `du -sk`'s first field (kibibytes), when it is a number.
fn du_bytes(output: &str) -> Option<f64> {
    let trimmed = crate::shared::schema::js_trim(output);
    let first = trimmed.split_whitespace().next().unwrap_or_default();
    let kib = crate::shared::js_json::number_of(first);
    (!trimmed.is_empty() && kib.is_finite()).then_some(kib * 1024.0)
}

/// lib/format.ts `formatBytes`: bytes in B, KB, MB, GB or TB, one decimal past B.
pub(crate) fn format_bytes(bytes: f64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut value, mut unit) = (bytes, 0);
    // 999.95 KB would print as 1000.0 KB: it reads as the next unit.
    while value >= 999.95 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", crate::shared::js_json::number_text(value))
    } else {
        format!(
            "{} {}",
            crate::shared::js_json::to_fixed(value, 1),
            UNITS[unit]
        )
    }
}

/// `countChanges` of `git status --porcelain=v1 -z`.
fn count_changes(status: &str) -> Value {
    let (mut staged, mut modified, mut untracked) = (0, 0, 0);
    let fields: Vec<&str> = status.split('\0').collect();
    let mut i = 0;
    while i < fields.len() {
        let field = fields[i].as_bytes();
        if field.len() >= 3 {
            let (x, y) = (field[0], field[1]);
            if x == b'?' && y == b'?' {
                untracked += 1;
            } else {
                staged += usize::from(x != b' ');
                modified += usize::from(y != b' ');
            }
            if x == b'R' || x == b'C' {
                i += 1;
            }
        }
        i += 1;
    }
    json!({"staged": staged, "modified": modified, "untracked": untracked})
}

#[cfg(test)]
mod tests {
    use super::{count_changes, du_bytes, format_bytes};
    use serde_json::json;

    #[test]
    fn counts_a_rename_once() {
        let status = "M  a\0R  new\0old\0?? n\0 M b\0";
        assert_eq!(
            count_changes(status),
            json!({"staged": 2, "modified": 1, "untracked": 1})
        );
    }

    #[test]
    fn sizes_read_and_print_as_core_does() {
        assert_eq!(du_bytes("12\t/x\n"), Some(12288.0));
        assert_eq!(du_bytes("du: x: No such file"), None);
        assert_eq!(du_bytes(""), None);
        assert_eq!(format_bytes(512.0), "512 B");
        assert_eq!(format_bytes(999_950.0), "1.0 MB");
        assert_eq!(format_bytes(5_400_000.0), "5.4 MB");
    }
}
