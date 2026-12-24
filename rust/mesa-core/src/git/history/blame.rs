//! `mesa git blame`: who last changed each line of a file, and in which commit, as runs of lines.

use std::collections::HashMap;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn answer(call: &Call, checkout: Value) -> Result<ExitCode, Failure> {
    let cwd = checkout["path"].as_str().unwrap_or_default();
    let path = call.arg("path");
    git_path::port::relative_file_path(path.to_owned())
        .map_err(|why| Failure::new("usage", why))?;
    let line = match call.values.value("line") {
        None => None,
        Some(value) => Some(
            crate::sessions::record::lookups::whole(value)
                .filter(|n| *n > 0)
                .ok_or_else(|| {
                    let why = format!("--line must be a line number from 1, not {value}");
                    Failure::new("usage", why)
                })?,
        ),
    };
    let ranges = blame(cwd, path, line)?;
    let lines: Vec<String> = ranges
        .iter()
        .map(|r| {
            let s = |key: &str| r["commit"][key].as_str().unwrap_or_default();
            let who = if r["commit"].is_null() {
                "Not committed yet".to_owned()
            } else {
                let day = s("authoredAt").get(..10).unwrap_or_default();
                let oid = s("oid").get(..7).unwrap_or_default();
                format!("{oid} {day} {}: {}", s("author"), s("subject"))
            };
            format!("{}-{} {who}", r["line"], r["end"])
        })
        .collect();
    let data = json!({"checkout": checkout, "path": path, "ranges": ranges});
    Ok(say_data(call.json, &data, &lines.join("\n")))
}

/// The file's lines as runs of one commit each, `commit` null for those not committed yet; with
/// `line` that one alone. A file the last commit does not have is `not_found`.
fn blame(cwd: &str, path: &str, line: Option<u64>) -> Result<Vec<Value>, Failure> {
    let only = line.map(|n| format!("-L{n},{n}"));
    let mut args = vec!["blame", "--porcelain"];
    args.extend(only.as_deref());
    args.extend(["--", path]);
    // Git itself blames a new file too, once it is staged.
    let object = format!("HEAD:./{path}");
    if !crate::git::command::command(cwd, &["cat-file", "-e", &object], 5)?.ok {
        let why = format!("cannot blame {path}: the last commit does not have it");
        return Err(Failure::new("not_found", why));
    }
    let ran = crate::git::command::command(cwd, &args, 30)?;
    if !ran.ok {
        let why = format!("cannot blame {path}: {}", ran.detail().unwrap_or_default());
        return Err(Failure::new("usage", why));
    }
    let mut ranges = ranges(&ran.stdout);
    add_parents(cwd, &mut ranges)?;
    Ok(ranges)
}

/// Gives each commit its `parents`, which blame does not name and a diff of the commit starts from.
fn add_parents(cwd: &str, ranges: &mut [Value]) -> Result<(), Failure> {
    let mut oids: Vec<String> = ranges
        .iter()
        .filter_map(|r| r["commit"]["oid"].as_str().map(str::to_owned))
        .collect();
    oids.sort_unstable();
    oids.dedup();
    if oids.is_empty() {
        return Ok(());
    }
    let mut args = vec!["rev-list", "--no-walk", "--parents"];
    args.extend(oids.iter().map(String::as_str));
    let out = crate::git::command::must(cwd, &args, "cannot read the commits", 30)?;
    let parents: HashMap<&str, Vec<&str>> = out
        .lines()
        .filter_map(|line| {
            let mut oids = line.split(' ');
            Some((oids.next()?, oids.collect()))
        })
        .collect();
    for range in ranges {
        let found = range["commit"]["oid"]
            .as_str()
            .and_then(|oid| parents.get(oid));
        if let Some(found) = found {
            range["commit"]["parents"] = json!(found);
        }
    }
    Ok(())
}

/// `git blame --porcelain` as runs: a commit's facts come with its first line alone.
fn ranges(porcelain: &str) -> Vec<Value> {
    let mut commits: HashMap<String, Value> = HashMap::new();
    let mut runs: Vec<(String, u64, u64)> = Vec::new();
    let mut oid = String::new();
    for line in porcelain.split('\n') {
        // The text itself, which may read like a header.
        if line.starts_with('\t') {
            continue;
        }
        let (key, value) = line.split_once(' ').unwrap_or((line, ""));
        if key.len() >= 40 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
            oid = key.to_owned();
            let at = value.split(' ').nth(1).and_then(|n| n.parse().ok());
            let Some(at) = at else { continue };
            match runs.last_mut() {
                Some((last, _, end)) if *last == oid && *end + 1 == at => *end = at,
                _ => runs.push((oid.clone(), at, at)),
            }
            continue;
        }
        let commit = commits
            .entry(oid.clone())
            .or_insert_with(|| json!({"oid": oid}));
        match key {
            "author" => commit["author"] = json!(value),
            "author-time" => {
                let ms = value.parse::<i64>().unwrap_or_default() * 1000;
                commit["authoredAt"] = json!(crate::shared::state::iso(ms));
            }
            "summary" => commit["subject"] = json!(value),
            _ => {}
        }
    }
    runs.into_iter()
        .map(|(oid, line, end)| {
            let commit = commits.get(&oid).filter(|_| oid.bytes().any(|b| b != b'0'));
            json!({"line": line, "end": end, "commit": commit})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_one_commit_are_one_run_and_new_ones_have_none() {
        let (a, none) = ("a".repeat(40), "0".repeat(40));
        let porcelain = format!(
            "{a} 1 1 2\nauthor Ada\nauthor-time 0\nsummary Tides\n\tone\n{a} 2 2\n\tauthor Eve\n{none} 3 3 1\nauthor Not Committed Yet\n\tthree\n{a} 3 4 1\n\tfour\n"
        );
        let ada = json!({"oid": a, "author": "Ada", "authoredAt": "1970-01-01T00:00:00.000Z", "subject": "Tides"});
        assert_eq!(
            Value::Array(ranges(&porcelain)),
            json!([
                {"line": 1, "end": 2, "commit": ada},
                {"line": 3, "end": 3, "commit": null},
                {"line": 4, "end": 4, "commit": ada},
            ])
        );
    }
}
