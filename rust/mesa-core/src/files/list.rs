//! `mesa files list`: the entries of the folders asked for, or the files whose path holds a filter,
//! each with its git status. A folder is read alone, so there is no depth or count to stop at.

use std::path::Path;

use serde_json::{Value, json};

use super::marks::{Marks, status_of};
use crate::cli::output::Failure;
use crate::projects::files::Want;
use crate::shared::text::collate::natural_cmp;

const MAX_MATCHES: usize = 200;

struct Child {
    name: String,
    folder: bool,
}

/// Each folder's `{path, entries}`, the checkout's top folder being `""` and the default. One that is
/// gone, or no longer a folder that can be read, is left out, unless none is left.
pub fn folders(root: &str, marks: &Marks, asked: &[String]) -> Result<Vec<Value>, Failure> {
    let top = [String::new()];
    let asked = if asked.is_empty() { &top } else { asked };
    let mut failed = None;
    let mut read = Vec::new();
    for folder in asked {
        let folder = folder.trim_end_matches('/');
        match children(root, marks, folder) {
            Ok(children) => {
                let entries: Vec<Value> = children
                    .iter()
                    .map(|child| entry(root, marks, &join(folder, &child.name), child.folder))
                    .collect();
                read.push(json!({"path": folder, "entries": entries}));
            }
            Err(failure) => failed = Some(failure),
        }
    }
    match failed {
        Some(failure) if read.is_empty() => Err(failure),
        _ => Ok(read),
    }
}

fn join(folder: &str, name: &str) -> String {
    match folder {
        "" => name.to_owned(),
        _ => format!("{folder}/{name}"),
    }
}

/// What is in `folder`, folders first and names in natural order, with the files git has that are
/// gone from it. `.git`, symlinks and special files are left out.
fn children(root: &str, marks: &Marks, folder: &str) -> Result<Vec<Child>, Failure> {
    let mut found = Vec::new();
    let on_disk = match on_disk(root, folder) {
        Ok(on_disk) => on_disk,
        Err(failure) if marks.gone(folder).next().is_none() => return Err(failure),
        Err(_) => return Ok(sorted(gone(marks, folder, &[]))),
    };
    found.extend(on_disk);
    let gone = gone(marks, folder, &found);
    found.extend(gone);
    Ok(sorted(found))
}

fn on_disk(root: &str, folder: &str) -> Result<impl Iterator<Item = Child> + use<>, Failure> {
    let at = match folder {
        "" => Ok(root.to_owned()),
        _ => super::target(root, folder, Want::Folder),
    }?;
    let read = std::fs::read_dir(&at)
        .map_err(|e| Failure::internal(crate::shared::state::node_error(&e, "scandir", &at)))?;
    Ok(read.flatten().filter_map(|child| {
        let name = child.file_name().to_string_lossy().into_owned();
        let kind = child.file_type().ok()?;
        let shown = name != ".git" && (kind.is_dir() || kind.is_file());
        shown.then(|| Child {
            name,
            folder: kind.is_dir(),
        })
    }))
}

fn gone(marks: &Marks, folder: &str, on_disk: &[Child]) -> Vec<Child> {
    marks
        .gone(folder)
        .filter(|(name, _)| !on_disk.iter().any(|child| child.name == **name))
        .map(|(name, folder)| Child {
            name: name.clone(),
            folder,
        })
        .collect()
}

fn sorted(mut children: Vec<Child>) -> Vec<Child> {
    children.sort_by(|a, b| {
        let folders = b.folder.cmp(&a.folder);
        folders.then_with(|| natural_cmp(&a.name, &b.name))
    });
    children
}

/// One row: `status` when git has something to say of it, with git's own row as `change`; for a
/// folder, `changed` when it holds a change, and `joined`, the end of its chain of only folders.
fn entry(root: &str, marks: &Marks, path: &str, folder: bool) -> Value {
    let kind = if folder { "directory" } else { "file" };
    let mut entry = json!({"path": path, "kind": kind});
    if marks.ignored(path) {
        entry["status"] = json!("ignored");
        return entry;
    }
    if folder {
        if marks.holds(path) {
            entry["changed"] = json!(true);
        }
        let end = chain_end(root, marks, path);
        if end != path {
            entry["joined"] = json!(end);
        }
    } else if let Some(change) = marks.change(path) {
        entry["status"] = json!(status_of(change));
        entry["change"] = change.clone();
    }
    entry
}

/// Where the folders that hold one folder and nothing else lead from `path`.
fn chain_end(root: &str, marks: &Marks, path: &str) -> String {
    let mut end = path.to_owned();
    // Two are enough to know it holds more than one.
    while let Ok(on_disk) = on_disk(root, &end)
        && let children = on_disk.take(2).collect::<Vec<_>>()
        && let [only] = children.as_slice()
        && only.folder
        && gone(marks, &end, &children).is_empty()
    {
        let next = join(&end, &only.name);
        if marks.ignored(&next) {
            break;
        }
        end = next;
    }
    end
}

/// The files git knows or would add whose path holds `filter`, those whose name does first, and
/// whether there were more than it gives.
pub fn matching(root: &str, marks: &Marks, filter: &str) -> Result<(Vec<Value>, bool), Failure> {
    let filter = filter.trim().to_lowercase();
    if filter.is_empty() {
        return Err(Failure::usage("the filter is empty"));
    }
    let args = [
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--deduplicate",
    ];
    let listed = crate::git::command::must(root, &args, "cannot list the files", 15)?;
    let named = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        name.to_lowercase().contains(&filter)
    };
    let mut paths: Vec<(bool, &str)> = listed
        .split('\0')
        .filter(|path| path.to_lowercase().contains(&filter))
        .map(|path| (named(path), path))
        .collect();
    paths
        .sort_by(|(a_named, a), (b_named, b)| b_named.cmp(a_named).then_with(|| natural_cmp(a, b)));
    // Git lists symlinks and submodules too, which the tree leaves out.
    let shown = |path: &&str| match std::fs::symlink_metadata(Path::new(root).join(path)) {
        Ok(stat) => stat.is_file(),
        Err(_) => marks.change(path).is_some(),
    };
    let mut entries: Vec<Value> = paths
        .into_iter()
        .map(|(_, path)| path)
        .filter(shown)
        .take(MAX_MATCHES + 1)
        .map(|path| entry(root, marks, path, false))
        .collect();
    let truncated = entries.len() > MAX_MATCHES;
    entries.truncate(MAX_MATCHES);
    Ok((entries, truncated))
}

/// Each entry as the CLI prints it: its status letter and its path, a folder's with its slash.
pub fn lines(entries: &[Value]) -> Vec<String> {
    let letter = |entry: &Value| match entry["status"].as_str() {
        Some("modified") => "M",
        Some("added") => "A",
        Some("untracked") => "U",
        Some("deleted") => "D",
        Some("conflicted") => "!",
        Some(_) => "i",
        None if entry["changed"] == true => "*",
        None => " ",
    };
    entries
        .iter()
        .map(|e| {
            let slash = if e["kind"] == "directory" { "/" } else { "" };
            format!(
                "{} {}{slash}",
                letter(e),
                e["path"].as_str().unwrap_or_default()
            )
        })
        .collect()
}
