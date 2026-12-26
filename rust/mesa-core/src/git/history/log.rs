//! A checkout's commits: the graph of its local branches a page at a time, the commits that touched
//! one file through its renames, and those a search finds by message, author or path.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::git::command::{checked_branch, git, git_within};

/// How many commits one read gives; `--skip` asks for those after.
const PAGE: usize = 100;
/// A commit's fields, NUL between them: what `commit_of` reads.
const FORMAT: &str = "%H%x00%P%x00%s%x00%an%x00%aI%x00%D";

/// The commits one read is of.
#[derive(Default)]
pub struct Of<'a> {
    /// A local branch; none: all of them.
    pub branch: Option<&'a str>,
    /// Only those that changed this file.
    pub path: Option<&'a str>,
    /// How many of the newest to pass over.
    pub skip: usize,
}

/// `readGitGraph`: git's graph columns and a page of commits, and whether more follow, or core's
/// refusal of the branch, its code and message.
pub fn graph(checkout: Value, of: &Of) -> Option<Result<Value, (&'static str, String)>> {
    let path = checkout["path"].as_str()?.to_owned();
    let named;
    let references = match of.branch {
        None => every_branch(&path)?,
        Some(b) => {
            if let Err(message) = checked_branch(&path, b).ok()? {
                return Some(Err(("usage", message)));
            }
            let reference = format!("refs/heads/{b}");
            if git(&path, &["show-ref", "--verify", "--quiet", &reference])?.is_err() {
                return Some(Err((
                    "not_found",
                    format!("local branch {b} is unavailable"),
                )));
            }
            named = reference;
            vec![named.as_str()]
        }
    };
    // One more than a page says whether another follows.
    let (count, skip) = (
        format!("--max-count={}", PAGE + 1),
        format!("--skip={}", of.skip),
    );
    let format = format!("--format={FORMAT}");
    let mut args = vec![
        "--literal-pathspecs",
        "log",
        "--graph",
        "--color=never",
        "--topo-order",
        &count,
        &skip,
        &format,
    ];
    args.extend(references);
    args.push("--");
    args.extend(of.path);
    let out = git_within(&path, &args, 15)?.ok()?;
    let mut rows: Vec<Value> = out
        .trim_end()
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(|line| match commit_mark(line) {
            Some(at) => json!({"graph": &line[..at], "commit": commit_of(&line[at..])}),
            None => json!({"graph": line}),
        })
        .collect();
    let mut commits = rows.iter().filter(|r| r.get("commit").is_some()).count();
    let more = commits > PAGE;
    if more && let Some(last) = rows.iter().rposition(|r| r.get("commit").is_some()) {
        rows.truncate(last);
        commits = PAGE;
    }
    let mut out = json!({"checkout": checkout});
    if let Some(b) = of.branch {
        out["branch"] = json!(b);
    }
    out["rows"] = json!(rows);
    out["commits"] = json!(commits);
    out["more"] = json!(more);
    Some(Ok(out))
}

/// Whether the checkout has a commit yet; `None` when git did not answer.
fn born(cwd: &str) -> Option<bool> {
    Some(git(cwd, &["rev-parse", "--verify", "--quiet", "HEAD"])?.is_ok())
}

/// What names every local branch's commits, and those made on none: a detached HEAD's own. `None`
/// when git did not answer.
fn every_branch(cwd: &str) -> Option<Vec<&'static str>> {
    Some(if born(cwd)? {
        vec!["--branches", "HEAD"]
    } else {
        vec!["--branches"]
    })
}

/// `mesa git log`: the commits that touched `--path`, each with the file's name then, those that
/// `--search` finds, or the checkout's own.
pub fn answer(call: &Call, checkout: Value) -> Result<ExitCode, Failure> {
    let cwd = checkout["path"].as_str().unwrap_or_default().to_owned();
    let (path, search) = (call.values.value("path"), call.values.value("search"));
    let skip = skip(call)?;
    let mut commits = match (path, search) {
        (Some(_), Some(_)) => {
            return Err(Failure::new("usage", "pass --path or --search, not both"));
        }
        (Some(path), None) => {
            let path = git_path::port::literal_path(path.to_owned())
                .map_err(|why| Failure::new("usage", why))?;
            // --follow takes one plain path, which :(literal) is to git.
            // With it git counts --skip over commits that did not touch the file, so they are
            // passed over here.
            let follow = ["--follow", "--name-only"];
            let mut all = read_most(&cwd, &follow, &["HEAD"], &[&path], 0, skip + PAGE + 1)?;
            all.drain(..skip.min(all.len()));
            all
        }
        (None, Some(text)) if !text.trim().is_empty() => found(&cwd, text.trim(), skip)?,
        _ => read_most(&cwd, &[], &["HEAD"], &[], skip, PAGE + 1)?,
    };
    let more = commits.len() > PAGE;
    commits.truncate(PAGE);
    let lines: Vec<String> = commits
        .iter()
        .map(|c| {
            let s = |key: &str| c[key].as_str().unwrap_or_default().to_owned();
            format!(
                "{} {} {}: {}",
                s("oid").get(..7).unwrap_or_default(),
                s("authoredAt").get(..10).unwrap_or_default(),
                s("author"),
                s("subject")
            )
        })
        .collect();
    let text = if lines.is_empty() {
        "no commits".to_owned()
    } else {
        lines.join("\n")
    };
    let data = json!({"checkout": checkout, "commits": commits, "more": more});
    Ok(say_data(call.json, &data, &text))
}

/// `--skip`, a whole number.
pub fn skip(call: &Call) -> Result<usize, Failure> {
    let Some(value) = call.values.value("skip") else {
        return Ok(0);
    };
    crate::sessions::record::lookups::whole(value)
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| {
            Failure::new(
                "usage",
                format!("--skip must be a whole number, not {value}"),
            )
        })
}

/// The commits of any local branch whose message, author or changed paths hold `text`, case aside,
/// newest first. Git takes only all of these at once, so each is asked for alone.
fn found(cwd: &str, text: &str, skip: usize) -> Result<Vec<Value>, Failure> {
    let holds = |option: &str| format!("{option}={text}");
    let (message, author) = (holds("--grep"), holds("--author"));
    let mut paths = String::from(":(icase)*");
    for c in text.chars() {
        if matches!(c, '*' | '?' | '[' | '\\') {
            paths.push('\\');
        }
        paths.push(c);
    }
    paths.push('*');
    let words = ["--regexp-ignore-case", "--fixed-strings"];
    let every =
        every_branch(cwd).ok_or_else(|| Failure::internal("git did not answer within 5 s"))?;
    let mut commits: Vec<Value> = Vec::new();
    for (options, paths) in [
        (vec![words[0], words[1], &message], vec![]),
        (vec![words[0], words[1], &author], vec![]),
        (vec![], vec![paths.as_str()]),
    ] {
        // Those passed over are among the first of each, so all of them are read again.
        for commit in read_most(cwd, &options, &every, &paths, 0, skip + PAGE + 1)? {
            if commits.iter().all(|c| c["oid"] != commit["oid"]) {
                commits.push(commit);
            }
        }
    }
    // In git's own order, which each of the three was cut in, so the next page starts where this ends.
    let mut args = vec!["log", "--no-walk=sorted", "--format=%H"];
    args.extend(commits.iter().filter_map(|c| c["oid"].as_str()));
    if !commits.is_empty() {
        let sorted = crate::git::command::must(cwd, &args, "cannot read the log", 30)?;
        let order: std::collections::HashMap<&str, usize> = sorted
            .lines()
            .enumerate()
            .map(|(at, oid)| (oid, at))
            .collect();
        let place = |c: &Value| c["oid"].as_str().and_then(|oid| order.get(oid)).copied();
        commits.sort_by_key(place);
    }
    Ok(commits.into_iter().skip(skip).collect())
}

/// At most `most` commits of `git log`, past the first `skip`.
fn read_most(
    cwd: &str,
    options: &[&str],
    of: &[&str],
    paths: &[&str],
    skip: usize,
    most: usize,
) -> Result<Vec<Value>, Failure> {
    let (count, skip) = (format!("--max-count={most}"), format!("--skip={skip}"));
    // Each commit starts with a byte no field holds, as the names of its files follow it.
    let format = format!("--format=%x01{FORMAT}");
    let mut args = vec!["-c", "core.quotePath=false", "log", "--color=never"];
    args.extend([count.as_str(), &skip, &format]);
    args.extend(options);
    args.extend(of);
    args.push("--");
    args.extend(paths);
    let ran = crate::git::command::command(cwd, &args, 30)?;
    if !ran.ok {
        // A repository with no commit yet has none to list.
        if born(cwd) == Some(false) {
            return Ok(Vec::new());
        }
        let why = format!("cannot read the log: {}", ran.detail().unwrap_or_default());
        return Err(Failure::new("usage", why));
    }
    Ok(ran
        .stdout
        .split('\u{1}')
        .filter(|entry| !entry.trim().is_empty())
        .map(|entry| {
            let (fields, files) = entry.split_once('\n').unwrap_or((entry, ""));
            let mut commit = commit_of(fields);
            if let Some(path) = files.lines().find(|l| !l.is_empty()) {
                commit["path"] = json!(path);
            }
            commit
        })
        .collect())
}

/// One commit from its fields in `FORMAT`.
fn commit_of(line: &str) -> Value {
    let mut fields = line.split('\0');
    let mut next = || fields.next().unwrap_or_default();
    let (oid, parents, subject, author, at, refs) =
        (next(), next(), next(), next(), next(), next());
    let split = |text: &str, by: &str| -> Vec<String> {
        if text.is_empty() {
            Vec::new()
        } else {
            text.split(by).map(str::to_owned).collect()
        }
    };
    json!({
        "oid": oid,
        "parents": split(parents, " "),
        "subject": subject,
        "author": author,
        "authoredAt": at,
        "refs": split(refs, ", "),
    })
}

/// Where `/[0-9a-f]{40,64}\0/` first matches in `line`: an object id ending at a NUL.
fn commit_mark(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    (0..b.len()).find(|&i| {
        let run = b[i..]
            .iter()
            .take_while(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
            .count();
        (40..=64).contains(&run) && b.get(i + run) == Some(&0)
    })
}

#[cfg(test)]
mod tests {
    use super::commit_mark;

    #[test]
    fn a_commit_mark_is_a_full_object_id_before_a_nul() {
        let oid = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(commit_mark(&format!("* {oid}\0x")), Some(2));
        assert_eq!(commit_mark(&format!("| {oid}")), None);
        // As the regex does: the first start whose run to the NUL is at most 64 digits.
        assert_eq!(commit_mark(&format!("* {oid}{oid}{oid}\0")), Some(58));
        assert_eq!(commit_mark("|\\"), None);
    }
}
