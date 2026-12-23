//! `mesa audit verify <folder>`: whether the lines a company collected are the ones each Mac wrote, by
//! their numbers and hashes. It needs nothing of the Mac they came from.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::shared::hash::sha256;

/// A line and where it is.
struct Found {
    file: String,
    line: usize,
    hash: String,
    /// Null for one that is no line of a log.
    read: Value,
}

impl Found {
    fn number(&self) -> Option<u64> {
        self.read["seq"].as_u64().filter(|n| *n > 0)
    }

    fn log(&self) -> Option<&str> {
        self.read["log"].as_str()
    }
}

/// What is wrong at line `seq` of `log`: `changed`, `removed` or `put_in`.
fn wrong(what: &str, log: Option<&str>, seq: Option<u64>, at: Option<&Found>) -> Value {
    json!({"what": what, "log": log, "seq": seq, "file": at.map(|f| &f.file), "line": at.map(|f| f.line)})
}

/// Every `.jsonl` file in `folder` and the folders in it, in order of their names; no symlink.
fn files(folder: &Path, into: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(folder)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let (kind, path) = (entry.file_type()?, entry.path());
        if kind.is_dir() {
            files(&path, into)?;
        } else if kind.is_file() && path.extension().is_some_and(|e| e == "jsonl") {
            into.push(path);
        }
    }
    Ok(())
}

/// The lines in `folder`, each file's in its order.
fn found(folder: &Path) -> std::io::Result<Vec<Found>> {
    let mut paths = Vec::new();
    files(folder, &mut paths)?;
    let mut all = Vec::new();
    for path in paths {
        let bytes = std::fs::read(&path)?;
        let name = path.strip_prefix(folder).unwrap_or(&path);
        let lines = bytes.split(|b| *b == b'\n').enumerate();
        for (at, line) in lines.filter(|(_, line)| !line.is_empty()) {
            all.push(Found {
                file: name.display().to_string(),
                line: at + 1,
                hash: sha256(line),
                read: serde_json::from_slice(line).unwrap_or_default(),
            });
        }
    }
    Ok(all)
}

/// One log's lines by number: those that say they are it, one of each.
type Lines<'a> = BTreeMap<u64, Vec<&'a Found>>;

/// The lines that belong at each number, and what is wrong up to there. Of two that claim a number
/// the one whose hash the next line holds belongs.
fn walked<'a>(
    log: &str,
    lines: &Lines<'a>,
    broken: &HashMap<(&str, usize), &'a Found>,
) -> (Vec<&'a Found>, Vec<Value>) {
    let (mut own, mut problems): (Vec<&Found>, Vec<Value>) = (Vec::new(), Vec::new());
    let mut expected = 1;
    for (&seq, same) in lines {
        if seq > expected {
            // One that no longer reads, in its place, was changed and not taken out.
            let before = own.last();
            let spoiled = before.and_then(|b: &&Found| broken.get(&(b.file.as_str(), b.line + 1)));
            problems.push(match spoiled {
                Some(line) => wrong("changed", Some(log), Some(expected), Some(line)),
                None => wrong("removed", Some(log), Some(expected), before.copied()),
            });
        }
        let next = lines.get(&(seq + 1));
        let vouched = |f: &&Found| {
            next.is_some_and(|next| next.iter().any(|n| n.read["prev"] == f.hash.as_str()))
        };
        let follows = |f: &&Found| own.last().is_none_or(|b| f.read["prev"] == b.hash.as_str());
        let belongs = same.iter().copied().find(|f| vouched(f));
        let belongs = belongs
            .or(same.iter().copied().find(|f| follows(f)))
            .unwrap_or(same[0]);
        for other in same.iter().filter(|f| f.hash != belongs.hash) {
            problems.push(wrong("put_in", Some(log), Some(seq), Some(other)));
        }
        if next.is_some() && !vouched(&belongs) {
            problems.push(wrong("changed", Some(log), Some(seq), Some(belongs)));
        }
        own.push(belongs);
        expected = seq + 1;
    }
    (own, problems)
}

/// What is wrong with the end of the log that `line`, the first of another, says it follows.
fn ending(line: &Found, logs: &BTreeMap<&str, Vec<&Found>>) -> Option<Value> {
    let before = &line.read["data"]["before"];
    let (log, seq) = (before["log"].as_str()?, before["seq"].as_u64()?);
    let own = logs.get(log)?;
    match own.iter().find(|f| f.number() == Some(seq)) {
        Some(last) if before["hash"] == last.hash.as_str() => None,
        Some(last) => Some(wrong("changed", Some(log), Some(seq), Some(last))),
        None => {
            let last = own.last().filter(|f| f.number() < Some(seq))?;
            let next = last.number()? + 1;
            Some(wrong("removed", Some(log), Some(next), Some(last)))
        }
    }
}

pub fn run(folder: &str) -> Result<Value, Failure> {
    let read = found(Path::new(folder)).map_err(|e| Failure::usage(format!("{folder}: {e}")))?;
    if read.is_empty() {
        let message = format!("{folder} has no line of an audit log in it");
        return Err(Failure::new("not_found", message));
    }
    let mut logs: BTreeMap<&str, Lines> = BTreeMap::new();
    let mut order: Vec<&str> = Vec::new();
    let mut broken: HashMap<(&str, usize), &Found> = HashMap::new();
    let mut repeated = 0;
    for line in &read {
        let (Some(log), Some(seq)) = (line.log(), line.number()) else {
            broken.insert((&line.file, line.line), line);
            continue;
        };
        if !logs.contains_key(log) {
            order.push(log);
        }
        let same = logs.entry(log).or_default().entry(seq).or_default();
        // A batch that arrived twice is no fault.
        match same.iter().any(|f| f.hash == line.hash) {
            true => repeated += 1,
            false => same.push(line),
        }
    }
    let mut problems = Vec::new();
    let mut own = BTreeMap::new();
    for log in &order {
        let (lines, found) = walked(log, &logs[log], &broken);
        problems.extend(found);
        own.insert(*log, lines);
    }
    problems.extend(own.values().filter_map(|lines| ending(lines[0], &own)));
    let told = |line: &&Found| {
        let changed =
            |p: &Value| p["what"] == "changed" && p["file"] == *line.file && p["line"] == line.line;
        problems.iter().any(changed)
    };
    let strangers: Vec<Value> = read
        .iter()
        .filter(|line| broken.contains_key(&(line.file.as_str(), line.line)) && !told(line))
        .map(|line| wrong("put_in", None, None, Some(line)))
        .collect();
    problems.extend(strangers);
    let described = |log: &&str| {
        let (lines, first) = (&own[log], own[log][0]);
        // INFALLIBLE: a log is here for a line it has.
        let last = lines.last().expect("a line");
        json!({"log": log, "mac": first.read["mac"], "profile": first.read["profile"], "lines": lines.len(),
            "started": first.read["reason"], "before": first.read["data"]["before"]["log"],
            "last": {"seq": last.number(), "at": last.read["logged"], "hash": last.hash}})
    };
    let logs: Vec<Value> = order.iter().map(described).collect();
    Ok(
        json!({"intact": problems.is_empty(), "first": problems.first(), "problems": problems.len(),
        "repeated": repeated, "logs": logs}),
    )
}

/// `run`'s answer in words.
pub fn described(said: &Value) -> String {
    let text = |value: &Value| value.as_str().map_or(value.to_string(), str::to_owned);
    let logs = said["logs"].as_array().into_iter().flatten();
    let mut lines: Vec<String> = logs
        .map(|log| {
            let (last, name) = (&log["last"], text(&log["log"]));
            format!(
                "{name}  {} {}  {} lines, the last {} at {}",
                text(&log["mac"]),
                text(&log["profile"]),
                log["lines"],
                last["seq"],
                text(&last["at"])
            )
        })
        .collect();
    let first = &said["first"];
    lines.push(if first.is_null() {
        "Every line is as it was written. Lines missing after the last of a log cannot be seen here."
            .to_owned()
    } else {
        let place = match first["file"].as_str() {
            Some(file) if first["what"] == "removed" => format!(", after {file}:{}", first["line"]),
            Some(file) => format!(", {file}:{}", first["line"]),
            None => String::new(),
        };
        let of = match first["log"].as_str() {
            Some(log) => format!("line {} of {log}", first["seq"]),
            None => "a line of no log".to_owned(),
        };
        let what = text(&first["what"]).replace('_', " ");
        format!("! {} wrong; the first: {of} was {what}{place}", said["problems"])
    });
    lines.join("\n")
}
