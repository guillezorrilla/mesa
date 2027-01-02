//! Which files a shell command that only reads may name. Claude Code holds its shell to its own rules for files; where
//! nothing does, each word that is a file is looked at here, as a command that only reads can still read anything.

use std::path::{Path, PathBuf};

use crate::bots::advisor::reads::{commands, only_unasked};

/// Words that have `git grep` or `git diff` read what git does not keep, which is where keys are. Git takes them cut short.
const PAST_GIT: [&str; 3] = ["--no-i", "--no-e", "--unt"];
/// Each `cd` doubles them.
const MOST_BASES: usize = 16;

/// Whether `text`, run in `cwd`, only reads, and only files that `readable` takes: a word, and the folder it is said in.
pub(super) fn may(text: &str, cwd: &Path, readable: impl Fn(&Path, &str) -> bool) -> bool {
    // Each folder a word can be meant in: a `cd` may not have been run.
    let mut bases = vec![cwd.to_owned()];
    only_unasked(text)
        && commands(text).is_some_and(|all| all.iter().all(|one| reads(one, &mut bases, &readable)))
}

fn reads(command: &str, bases: &mut Vec<PathBuf>, readable: &impl Fn(&Path, &str) -> bool) -> bool {
    let Some(words) = shlex::split(command) else {
        return false;
    };
    let Some((program, words)) = words.split_first() else {
        return true;
    };
    let named = |from: &str| words.iter().any(|word| word.starts_with(from));
    let good = match program.as_str() {
        // They read no file of the folder.
        "mesa" | "gh" => return true,
        // It searches whole folders, with the keys in them.
        "rg" => false,
        "grep" | "egrep" => !words.iter().any(|word| recurses(word)),
        "git" => !PAST_GIT.iter().any(|past| named(past)),
        // With no folder it goes home, and with `-` where it was.
        "cd" => words.len() == 1 && !named("-"),
        _ => true,
    };
    if !good || expands(command) {
        return false;
    }
    let moved = match (program.as_str(), words) {
        ("cd", [to]) => Some(to),
        ("git", words) => words.iter().skip_while(|word| *word != "-C").nth(1),
        _ => None,
    };
    if let Some(to) = moved {
        let more: Vec<PathBuf> = bases.iter().map(|base| base.join(to)).collect();
        bases.extend(more);
    }
    let mut files = words.iter().flat_map(|word| files(word));
    bases.len() <= MOST_BASES && files.all(|file| bases.iter().all(|base| readable(base, file)))
}

/// What `word` can name a file as: itself, the value of an option, and one set right behind a short option.
fn files(word: &str) -> impl Iterator<Item = &str> {
    let value = word.split_once('=').map(|(_, value)| value);
    let behind = word
        .strip_prefix('-')
        .filter(|rest| !rest.starts_with('-'))
        .and_then(|rest| rest.get(1..));
    [Some(word), value, behind]
        .into_iter()
        .flatten()
        .filter(|file| !file.is_empty())
}

/// Whether `word` has grep search a folder.
fn recurses(word: &str) -> bool {
    match word.strip_prefix("--") {
        Some(long) => ["r", "de", "di"].iter().any(|from| long.starts_with(from)),
        None => word.starts_with('-') && word.contains(['r', 'R', 'd']),
    }
}

/// Whether the shell would read other files than the words name: a pattern, or a home.
fn expands(command: &str) -> bool {
    let (mut quote, mut before) = (None, ' ');
    for c in command.chars() {
        match quote {
            Some(end) if c == end => quote = None,
            Some(_) => {}
            None if c == '\'' || c == '"' => quote = Some(c),
            None if "*?[".contains(c)
                || (c == '~' && (before.is_whitespace() || before == '=')) =>
            {
                return true;
            }
            None => {}
        }
        before = c;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_reads_only_what_it_may() {
        let base = std::env::temp_dir().join(format!(
            "mesa-shell-{}",
            crate::shared::state::uuid().unwrap()
        ));
        let cove = base.join("cove");
        std::fs::create_dir_all(cove.join("src")).unwrap();
        for file in ["cove/tides.md", "cove/src/a.rs", "far.md"] {
            std::fs::write(base.join(file), "x").unwrap();
        }
        let root = cove.canonicalize().unwrap();
        let may = |text: &str| {
            may(text, &cove, |from, word| {
                let real = from.join(word).canonicalize();
                !word.contains(".env") && real.is_ok_and(|real| real.starts_with(&root))
                    || !from.join(word).exists() && !word.contains(".env")
            })
        };
        let far = base.join("far.md").display().to_string();
        for yes in [
            "cat tides.md | head -5",
            "cd src && cat a.rs",
            "git log --oneline HEAD~1",
            "git -C src grep -n 'tide.*'",
            "grep -n \"a b\" tides.md src/a.rs",
            "find . -name '*.rs'",
            "ls src 2>/dev/null",
            "mesa tickets show COVE-7",
        ] {
            assert!(may(yes), "{yes}");
        }
        for no in [
            &format!("cat {far}"),
            &format!("grep -f{far} tides.md"),
            &format!("git diff --no-index tides.md {far}"),
            "cat ../far.md",
            "cat .env",
            "cat .e*",
            "cat ~/a",
            "cd .. && cat far.md",
            "cd src && cat ../../far.md",
            "git -C .. show HEAD",
            "cd",
            "cd - && ls",
            "grep -rn tide .",
            "grep --recursive tide .",
            "rg tide",
            "git grep --untracked tide",
            "git grep --no-ind tide",
            "touch a",
        ] {
            assert!(!may(no), "{no}");
        }
        std::fs::remove_dir_all(base).unwrap();
    }
}
