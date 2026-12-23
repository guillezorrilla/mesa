//! A vault another computer sent, laid out in a folder of this one to read. That computer is not trusted
//! with this one: only notes and attachments are laid out, under plain names, and none can be run. A file
//! that was changed or made here is never written over.

use std::collections::{HashMap, HashSet};

use super::kept_git::KeptGit;
use crate::cli::output::Failure;

/// What Obsidian opens, and plain text. Not what a shell, git, an editor or the Finder runs or obeys.
const KINDS: [&str; 30] = [
    "md", "markdown", "canvas", "base", "txt", "csv", "pdf", "png", "jpg", "jpeg", "gif", "webp",
    "bmp", "avif", "heic", "svg", "mp3", "m4a", "wav", "ogg", "flac", "3gp", "mp4", "mov", "mkv",
    "webm", "ogv", "tsv", "markdn", "mdown",
];

/// A file of the other computer: what git calls its content, and its path.
type Files = Vec<(String, String)>;

/// Whether `path` is a note or an attachment under a name that hides nothing.
fn plain(path: &str) -> bool {
    // Characters a name shows nothing of, some of which a disk leaves out.
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let kind = path
        .rsplit_once('.')
        .map(|(_, kind)| kind.to_ascii_lowercase());
    kind.is_some_and(|kind| KINDS.contains(&kind.as_str()))
        && !path.contains(hidden)
        && path
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'))
}

/// The files of `tree`, as `git ls-tree -r -z` says them, that are laid out; or why none is.
fn files(tree: &str) -> Result<Files, String> {
    let mut seen = HashSet::new();
    let mut all = Vec::new();
    for entry in tree.split('\0') {
        let Some((what, path)) = entry.split_once('\t') else {
            continue;
        };
        let what: Vec<&str> = what.split(' ').collect();
        let [mode, "blob", content] = what[..] else {
            continue;
        };
        // A link is a file of another mode.
        if !mode.starts_with("100") || !plain(path) {
            continue;
        }
        if !seen.insert(path.to_lowercase()) {
            return Err(format!(
                "Two notes on the machine differ only by capitals, which a Mac cannot keep: {path}. Rename one there."
            ));
        }
        all.push((content.to_owned(), path.to_owned()));
    }
    Ok(all)
}

/// `files` as git's index takes them: plain files, none that can be run.
fn entries<'a>(files: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    files
        .map(|(content, path)| format!("100644 {content}\t{path}\0"))
        .collect()
}

const TAKE: [&str; 4] = ["update-index", "-z", "--add", "--index-info"];

/// The files changed or made in the folder, and those taken out of it. What an app keeps for itself (the
/// Finder, Obsidian) has a dot before its name and is neither: nothing is ever laid out there.
fn touched(git: &KeptGit) -> Result<(Vec<String>, Vec<String>), Failure> {
    // It fails when a file differs, which is asked next.
    let _ = git.run(&["update-index", "-q", "--refresh"]);
    let (mut changed, mut gone) = (Vec::new(), Vec::new());
    let said = git.run(&["diff-files", "-z", "--name-status", "--no-renames"])?;
    let mut words = said.split('\0');
    while let (Some(state), Some(path)) = (words.next(), words.next()) {
        match state {
            "D" => gone.push(path.to_owned()),
            _ => changed.push(path.to_owned()),
        }
    }
    // Asked without the ignore files, so none is passed over.
    let made = git.run(&["ls-files", "-z", "--others"])?;
    let own = |path: &&str| !path.is_empty() && !path.split('/').any(|part| part.starts_with('.'));
    changed.extend(made.split('\0').filter(own).map(str::to_owned));
    Ok((changed, gone))
}

/// Lays `from` out in git's folder, or names the files changed there, and then writes nothing. `Err` is why
/// it cannot be done, for a person.
pub fn lay_out(git: &KeptGit, from: &str) -> Result<Vec<String>, String> {
    let why =
        |failure: Failure| format!("The copy could not be brought in step: {}", failure.message);
    let tree = git.run(&["ls-tree", "-r", "-z", from]).map_err(why)?;
    let sent = files(&tree)?;
    in_step(git, &sent).map_err(why)
}

fn in_step(git: &KeptGit, sent: &Files) -> Result<Vec<String>, Failure> {
    let next = KeptGit {
        index: git.dir.join("next"),
        ..git.clone()
    };
    let _ = std::fs::remove_file(&next.index);
    let all = entries(
        sent.iter()
            .map(|(content, path)| (content.as_str(), path.as_str())),
    );
    next.run_with(&TAKE, all.as_bytes())?;
    let new = next.run(&["write-tree"])?;

    let (mut changed, gone) = touched(git)?;
    // One that is what was sent is no edit: an earlier run laid it out and did not get to say so.
    let sent: HashMap<&str, &str> = sent
        .iter()
        .map(|(c, path)| (path.as_str(), c.as_str()))
        .collect();
    let is_file = |path: &str| {
        std::fs::symlink_metadata(git.folder.join(path)).is_ok_and(|found| found.is_file())
    };
    let maybe: Vec<&str> = changed
        .iter()
        .map(String::as_str)
        .filter(|path| sent.contains_key(path) && is_file(path))
        .collect();
    if !maybe.is_empty() {
        let hash = ["hash-object", "--no-filters", "--stdin-paths"];
        let here = git.run_with(&hash, format!("{}\n", maybe.join("\n")).as_bytes())?;
        let same: Vec<(&str, &str)> = here
            .lines()
            .zip(maybe)
            .filter(|(content, path)| sent.get(path) == Some(content))
            .collect();
        git.run_with(&TAKE, entries(same.iter().copied()).as_bytes())?;
        let same: HashSet<String> = same.iter().map(|(_, path)| (*path).to_owned()).collect();
        changed.retain(|path| !same.contains(path));
        let _ = git.run(&["update-index", "-q", "--refresh"]);
    }
    if !changed.is_empty() {
        return Ok(changed);
    }
    for some in gone.chunks(200) {
        let mut words = vec!["checkout-index", "-q", "-u", "--"];
        words.extend(some.iter().map(String::as_str));
        git.run(&words)?;
    }
    let old = git.run(&["write-tree"])?;
    // Refuses by itself a file that was changed or made since, one an ignore file names too.
    git.run(&["read-tree", "-m", "-u", old.trim(), new.trim()])?;
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::{files, plain};

    #[test]
    fn only_notes_and_attachments_under_plain_names_are_laid_out() {
        for good in [
            "log.md",
            "wiki/Harbor lights.md",
            "raw/a.b.PNG",
            "Olá/mar é.md",
        ] {
            assert!(plain(good), "{good}");
        }
        for bad in [
            ".obsidian/plugins/x/main.js",
            ".ob\u{17f}idian/plugins/x/main.md",
            "\u{200b}.obsidian/a.md",
            "box/HEAD",
            "box/config",
            "open-me.command",
            "a.app/Contents/run",
            ".envrc",
            ".claude/a.md",
            "a\nb.md",
            "a//b.md",
            "page.html",
        ] {
            assert!(!plain(bad), "{bad}");
        }
    }

    #[test]
    fn links_and_repositories_are_left_out_and_two_names_a_mac_has_as_one_are_refused() {
        let tree =
            "120000 blob a1\tlink.md\x00160000 commit b2\tkit.md\x00100755 blob c3\tlog.md\0";
        assert_eq!(files(tree), Ok(vec![("c3".into(), "log.md".into())]));
        assert!(files("100644 blob a\tTides.md\x00100644 blob b\ttides.md\0").is_err());
    }
}
