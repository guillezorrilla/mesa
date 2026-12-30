//! Where the repository defines what the lines asked about name, and what uses what they define.
//! Read with git from the project's checkout, so nothing is fetched and no file with keys is read.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::git::command::{commit_oid, offline, origin_default};
use crate::git::patch_files::PatchFile;
use crate::git::test_file::test_file;
use crate::prs::ask::lines::block;
use crate::prs::ask::names::{BEFORE, DEFINES, VALUES, defines, endings, imported, names};
use crate::sessions::run::headless::key_like;

/// The most definitions quoted of one name, and lines of a definition.
const EACH: usize = 2;
const LINES: usize = 25;
/// The most characters of all definitions, and of those only the first ones name.
const CHARS: usize = 8_000;
const DEEPER: usize = 3_000;
/// With less room than this no more files are read for one.
const LEAST: usize = 100;
/// A name defined in more places says nothing of which is meant.
const COMMON: usize = 6;
/// The most uses listed, how many of them with the lines around, and how many before and after.
const USES: usize = 12;
const QUOTED: usize = 6;
const AROUND: (usize, usize) = (2, 5);
/// The most lines git gives of one file for the uses.
const PER_FILE: &str = "--max-count=50";
/// How long git may look, in seconds.
const SECONDS: u64 = 10;
/// A longer line is generated.
const WIDE: usize = 300;

/// Said in place of what git did not find in time, so the agent does not take it for nothing.
const UNREAD: &str = "(some of these could not be read)\n";

/// How many folders `a` and `b` share from the root.
fn near(a: &str, b: &str) -> usize {
    let shared = a.split('/').zip(b.split('/'));
    shared.take_while(|(a, b)| a == b).count()
}

struct Hit {
    path: String,
    line: usize,
    text: String,
}

/// The checkout's code nearest the pull request: its `head` when it is here, else the base, with
/// the base's name.
fn commit(checkout: &str, head: &str) -> Option<(String, Option<String>)> {
    let sha = head.len() >= 7 && head.bytes().all(|b| b.is_ascii_hexdigit());
    let here = ["cat-file", "-e", &format!("{head}^{{commit}}")];
    if sha && offline(checkout, &here, 5).is_some_and(|ran| ran.ok) {
        return Some((head.to_owned(), None));
    }
    let default = origin_default(checkout).ok().flatten();
    let name = default.unwrap_or_else(|| "HEAD".into());
    Some((commit_oid(checkout, &name)?.ok()?, Some(name)))
}

/// What is looked in: the checkout at a commit, for the file the question is on.
struct Code<'a> {
    checkout: &'a str,
    at: &'a str,
    path: &'a str,
    /// What of that file is quoted already.
    shown: &'a str,
    /// The files read so far, by path.
    texts: Mutex<HashMap<String, Arc<str>>>,
}

impl Code<'_> {
    /// The lines that `look`, git grep's own words, finds in the languages of the file; none when
    /// git cannot say.
    fn grep(&self, look: &[&str]) -> Option<Vec<Hit>> {
        let like = endings(self.path).into_iter().map(|e| format!("*.{e}"));
        let like: Vec<String> = like.collect();
        let mut args = [&["grep", "-nIz"], look, &[self.at, "--"]].concat();
        args.extend(like.iter().map(String::as_str));
        let ran = offline(self.checkout, &args, SECONDS)?;
        // 1 is that no line matches.
        if !matches!(ran.code, Some(0 | 1)) {
            return None;
        }
        let hit = |row: &str| {
            let mut parts = row.splitn(3, '\0');
            let path = parts.next()?.strip_prefix(self.at)?.strip_prefix(':')?;
            let line = parts.next()?.parse().ok()?;
            let text = parts.next()?;
            (text.len() <= WIDE && !key_like(path)).then(|| Hit {
                path: path.to_owned(),
                line,
                text: text.to_owned(),
            })
        };
        Some(ran.stdout.lines().filter_map(hit).collect())
    }

    /// The lines that may define one of `names`, for `defines` to tell.
    fn defining(&self, names: &[&str]) -> Option<Vec<Hit>> {
        if names.is_empty() {
            return Some(Vec::new());
        }
        let any = names.join("|");
        let words = [&DEFINES[..], &VALUES, &["mut"]].concat().join("|");
        let worded = format!("({words})!?[[:space:]]+({any})([^A-Za-z0-9_]|$)");
        let typed = format!("({}|func).*[^A-Za-z0-9_]({any})[(]", BEFORE.join("|"));
        self.grep(&["-E", "-e", &worded, "-e", &typed])
    }

    fn quoted(&self, hit: &Hit) -> bool {
        hit.path == self.path && self.shown.contains(hit.text.trim())
    }

    /// The file of `hit`; none when git cannot read it.
    fn file(&self, hit: &Hit) -> Option<Arc<str>> {
        let texts = || self.texts.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(text) = texts().get(&hit.path) {
            return Some(text.clone());
        }
        let blob = format!("{}:{}", self.at, hit.path);
        let ran = offline(self.checkout, &["show", &blob], 5)?;
        let text: Arc<str> = ran.ok.then_some(ran.stdout)?.into();
        texts().insert(hit.path.clone(), text.clone());
        Some(text)
    }

    /// Where each of `names` is defined, the likeliest first, in at most `chars`; none when git
    /// cannot say.
    fn definitions(&self, names: &[&str], each: usize, chars: usize) -> Option<String> {
        let mut out = String::new();
        let mut hits = self.defining(names)?;
        // A file with no ending is looked for in all of them.
        hits.retain(|hit| endings(&hit.path) == endings(self.path));
        for name in names {
            let mut found: Vec<(usize, &Hit)> = hits
                .iter()
                .filter(|hit| defines(&hit.text, name))
                .map(|hit| (imported(self.shown, name, &hit.path), hit))
                .collect();
            found.sort_by_key(|(said, hit)| {
                let near = near(&hit.path, self.path);
                (test_file(&hit.path), Reverse((*said, near)))
            });
            // The one imported is the one meant.
            let most = found.iter().map(|(said, _)| *said).max();
            if let Some(most) = most.filter(|most| *most > 0) {
                found.retain(|(said, _)| *said == most);
            }
            let known = |(said, hit): &(usize, &Hit)| *said > 0 || hit.path == self.path;
            if found.len() > COMMON && !found.first().is_some_and(known) {
                continue;
            }
            for (_, hit) in found.iter().filter(|(_, hit)| !self.quoted(hit)).take(each) {
                if out.len() + LEAST > chars {
                    return Some(out);
                }
                let Some(text) = self.file(hit) else { continue };
                let rows: Vec<&str> = text.lines().skip(hit.line - 1).collect();
                if rows.is_empty() {
                    continue;
                }
                // A long one is cut to its start.
                let (_, last) = block(&rows, 0, 0, usize::MAX);
                let body = rows[..=last.min(LINES - 1)].join("\n");
                let text = format!("{}:{}\n{body}\n\n", hit.path, hit.line);
                if out.len() + text.len() <= chars {
                    out.push_str(&text);
                }
            }
        }
        Some(out)
    }

    /// The definitions of `names` in at most `chars`, then of what those name in turn, which is
    /// often what settles it.
    fn chain(&self, names: &[&str], chars: usize) -> String {
        let Some(first) = self.definitions(names, EACH, chars) else {
            return UNREAD.into();
        };
        let mut deeper = self::names(&first);
        deeper
            .retain(|name| !names.contains(name) && !first.lines().any(|line| defines(line, name)));
        let deeper = self.definitions(&deeper, 1, DEEPER);
        first + deeper.as_deref().unwrap_or(UNREAD)
    }

    /// The lines that use one of `names`, the nearest first with what is around them; none when git
    /// cannot say.
    fn uses(&self, names: &[&str]) -> Option<String> {
        if names.is_empty() {
            return Some(String::new());
        }
        let look = names.iter().flat_map(|name| ["-e", name]);
        let look: Vec<&str> = ["-wF", PER_FILE].into_iter().chain(look).collect();
        let mut hits = self.grep(&look)?;
        hits.retain(|hit| !names.iter().any(|name| defines(&hit.text, name)) && !self.quoted(hit));
        hits.sort_by_key(|hit| (test_file(&hit.path), Reverse(near(&hit.path, self.path))));
        let quote = |(i, hit): (usize, &Hit)| {
            let place = format!("{}:{}", hit.path, hit.line);
            let text = (i < QUOTED).then(|| self.file(hit)).flatten();
            let Some(text) = text else {
                return format!("{place} {}\n", hit.text.trim());
            };
            let first = (hit.line - 1).saturating_sub(AROUND.0);
            let rows: Vec<&str> = text
                .lines()
                .skip(first)
                .take(hit.line - first + AROUND.1)
                .collect();
            format!("{place}\n{}\n\n", rows.join("\n"))
        };
        Some(hits.iter().take(USES).enumerate().map(quote).collect())
    }
}

/// What the pull request itself adds in files other than `path` that defines one of `names`.
fn added(files: &[PatchFile], path: &str, names: &[&str]) -> String {
    let mut out = String::new();
    for file in files.iter().filter(|file| file.path != path) {
        for name in names {
            let adds = |row: &String| row.strip_prefix('+').is_some_and(|row| defines(row, name));
            let Some(first) = file.lines.iter().position(adds) else {
                continue;
            };
            let body = file.lines[first..].iter().take(LINES);
            let body: Vec<&str> = body
                .map(String::as_str)
                .take_while(|row| !row.starts_with("@@"))
                .collect();
            let text = format!("{}\n{}\n\n", file.path, body.join("\n"));
            if out.len() + text.len() <= CHARS {
                out.push_str(&text);
            }
        }
    }
    out
}

/// What `code`, the lines asked about in `path`, names: each part under its title, empty when there
/// is none. `shown` is quoted already.
pub(super) fn look_up(
    checkout: &str,
    head: &str,
    path: &str,
    (code, shown): (&str, &str),
    files: &[PatchFile],
) -> Vec<(String, String)> {
    let names = names(code);
    // A project can be a folder of its repository, and paths here are the repository's.
    let top = offline(checkout, &["rev-parse", "--show-toplevel"], 5).filter(|ran| ran.ok);
    let top = top.map(|ran| ran.stdout.trim_end().to_owned());
    let checkout = top.as_deref().unwrap_or(checkout);
    let commit = commit(checkout, head);
    // The head has them in its own files.
    let added = match &commit {
        Some((_, None)) => String::new(),
        _ => added(files, path, &names),
    };
    let room = CHARS.saturating_sub(added.len());
    let title = "Where this pull request defines names on these lines, in other files";
    let mut parts = vec![(title.to_owned(), added)];
    let Some((at, base)) = commit else {
        return parts;
    };
    let of = base.map_or("as the pull request has it".to_owned(), |name| {
        format!("as {name} has it, without this pull request's changes")
    });
    let at = Code {
        checkout,
        at: &at,
        path,
        shown,
        texts: Mutex::default(),
    };
    let defined = names.iter().copied();
    let defined: Vec<&str> = defined
        .filter(|name| code.lines().any(|line| defines(line, name)))
        .collect();
    let (definitions, uses) = std::thread::scope(|s| {
        let uses = s.spawn(|| at.uses(&defined));
        let definitions = at.chain(&names, room);
        (definitions, uses.join().ok().flatten())
    });
    parts.push((
        format!("Where the names on these lines are defined, {of}"),
        definitions,
    ));
    parts.push((
        format!("What uses the names these lines define, {of}"),
        uses.unwrap_or_else(|| UNREAD.into()),
    ));
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_pull_request_defines_in_other_files_is_quoted() {
        let patch = "diff --git a/bell.rs b/bell.rs\n--- a/bell.rs\n+++ b/bell.rs\n@@ -1,1 +1,3 @@\n //\n+fn bell() {\n+}\n@@ -9,1 +11,1 @@\n far\n";
        let files = crate::git::patch_files::patch_files(patch);
        let said = added(&files, "tide.rs", &["bell", "ring"]);
        assert_eq!(said, "bell.rs\n+fn bell() {\n+}\n\n");
        assert_eq!(added(&files, "bell.rs", &["bell"]), "");
    }
}
