//! Whether a shell command only reads: what a session may run while its plan has no go, and all that
//! one of a bot in mode `read` may.

/// Programs that write no file whatever they are given, but for what `WRITES` names.
const PROGRAMS: &[&str] = &[
    "basename", "cat", "cd", "cut", "date", "df", "dirname", "du", "echo", "egrep", "false",
    "find", "grep", "head", "jq", "ls", "nl", "printf", "pwd", "readlink", "realpath", "rg",
    "sleep", "stat", "tail", "test", "tr", "true", "uname", "wc", "which", "[",
];
const GIT: &[&str] = &[
    "blame",
    "cat-file",
    "describe",
    "diff",
    "grep",
    "log",
    "ls-files",
    "ls-tree",
    "merge-base",
    "rev-list",
    "rev-parse",
    "shortlog",
    "show",
    "status",
];
const GH: &[&str] = &[
    "issue list",
    "issue view",
    "pr checks",
    "pr diff",
    "pr list",
    "pr status",
    "pr view",
    "repo view",
    "run list",
    "run view",
    "search",
];
/// Mesa's own commands that change no project's files.
const MESA: &[&str] = &[
    "advisor",
    "bots",
    "decisions",
    "git blame",
    "git branches",
    "git compare",
    "git diff",
    "git graph",
    "git log",
    "git status",
    "help",
    "progress",
    "prs diff",
    "prs file",
    "prs show",
    "report",
    "reports",
    "search",
    "sessions",
    "show",
    "skills list",
    "tasks",
    "usage",
    "vault",
    // Its worker sends a plan of its own.
    "worker",
];
/// Words that make one of them write a file or run another program.
const WRITES: &[&str] = &[
    "-delete",
    "-exec",
    "-execdir",
    "-fls",
    "-fprint",
    "-fprint0",
    "-fprintf",
    "-ok",
    "-okdir",
    "--hostname-bin",
    "--pre",
];
/// The same as the start of a word: git takes a long option cut short, and a value set right behind.
const WRITES_FROM: &[&str] = &["--ext-", "--op", "--out", "-O"];

/// Each command of `text`, split where the shell would; none when it redirects into a file,
/// substitutes, or opens a subshell. A quoted heredoc's text is left out.
pub(crate) fn commands(text: &str) -> Option<Vec<String>> {
    let mut text = text.to_owned();
    for harmless in ["2>&1", "2>/dev/null", "&>/dev/null", ">/dev/null"] {
        text = without(&text, &format!(" {harmless}"));
    }
    let chars: Vec<char> = text.chars().collect();
    let mut all = vec![String::new()];
    let mut heredoc: Option<String> = None;
    let mut quote = None;
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        at += 1;
        let next = chars.get(at).copied();
        match quote {
            Some('\'') => {
                if c == '\'' {
                    quote = None;
                }
            }
            Some(_) => match c {
                '"' => quote = None,
                '`' => return None,
                '$' if expands(next) => return None,
                '\\' => at += 1,
                _ => {}
            },
            None => match c {
                '\'' | '"' => quote = Some(c),
                '\\' if next == Some('\n') => {
                    at += 1;
                    continue;
                }
                // Each makes the shell read other words than these.
                '\\' | '{' => return None,
                '#' if all.last()?.chars().last().is_none_or(char::is_whitespace) => return None,
                '$' if expands(next) => return None,
                '`' | '(' | ')' | '>' => return None,
                '<' => {
                    let (end, after) = delimiter(&chars, at)?;
                    heredoc = Some(end);
                    at = after;
                    continue;
                }
                ';' | '&' | '|' | '\n' | '\r' => {
                    if c == '\n'
                        && let Some(end) = heredoc.take()
                    {
                        at = past(&chars, at, &end)?;
                    }
                    all.push(String::new());
                    continue;
                }
                _ => {}
            },
        }
        all.last_mut()?.push(c);
    }
    (quote.is_none() && heredoc.is_none()).then_some(all)
}

/// `text` without the redirect `harmless`, where its word ends there.
fn without(text: &str, harmless: &str) -> String {
    let mut parts = text.split(harmless);
    let mut kept = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let ends = part.chars().next();
        let ends = ends.is_none_or(|c| c.is_whitespace() || ";|&".contains(c));
        kept.push_str(if ends { " " } else { harmless });
        kept.push_str(part);
    }
    kept
}

/// Whether a `$` before `next` expands to something.
fn expands(next: Option<char>) -> bool {
    next.is_some_and(|c| c.is_alphanumeric() || "_({'\"@*#?!-$".contains(c)) && next != Some('"')
}

/// The quoted delimiter of a heredoc whose first `<` is before `at`, and where it ends.
fn delimiter(chars: &[char], at: usize) -> Option<(String, usize)> {
    let rest: String = chars.get(at..)?.iter().collect();
    let word = rest.strip_prefix('<')?;
    let word = word.strip_prefix('-').unwrap_or(word);
    let quote = word.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let (end, _) = word[1..].split_once(quote)?;
    let plain = !end.is_empty() && end.chars().all(|c| c.is_alphanumeric() || c == '_');
    let used = rest.len() - word.len() + end.len() + 2;
    plain.then(|| (end.to_owned(), at + used))
}

/// Where the line after the heredoc's `end` starts; none when it never ends.
fn past(chars: &[char], mut at: usize, end: &str) -> Option<usize> {
    while at < chars.len() {
        let line: String = chars[at..].iter().take_while(|c| **c != '\n').collect();
        at = (at + line.chars().count() + 1).min(chars.len());
        if line.trim_start_matches('\t') == end {
            return Some(at);
        }
    }
    None
}

/// Whether every command of `text` only reads.
pub(crate) fn only(text: &str) -> bool {
    every(text, |rest| {
        // The listing alone: its subcommands change the registry.
        ["projects", "projects --json"].contains(&rest) || starts(rest, MESA)
    })
}

/// `only` for a bot in mode `read`, whose Mesa commands are those it is allowed (agents/claude_rules.rs).
pub(crate) fn only_unasked(text: &str) -> bool {
    every(text, |rest| {
        crate::agents::claude_rules::mesa_reads(&format!("mesa {rest}"))
    })
}

fn every(text: &str, mesa: impl Fn(&str) -> bool) -> bool {
    commands(text).is_some_and(|all| all.iter().all(|command| reads(command, &mesa)))
}

fn starts(given: &str, known: &[&str]) -> bool {
    let is = |k: &&str| given == *k || given.starts_with(&format!("{k} "));
    known.iter().any(is)
}

fn reads(command: &str, mesa: impl Fn(&str) -> bool) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    let Some((program, rest)) = words.split_first() else {
        return true;
    };
    let bare = |word: &str| word.replace(['\'', '"', '\\'], "");
    let writes = rest.iter().any(|word| {
        let word = bare(word);
        WRITES.contains(&word.split('=').next().unwrap_or_default())
            || WRITES_FROM.iter().any(|from| word.starts_with(from))
            // `git grep -nO<pager>`: short options in one word.
            || *program == "git"
                && rest.contains(&"grep")
                && !word.starts_with("--")
                && word.starts_with('-')
                && word.contains('O')
    });
    match *program {
        "mesa" => mesa(&rest.join(" ")),
        _ if writes => false,
        "git" => {
            let mut rest = rest;
            while let ["-C", _, after @ ..] | ["--no-pager", after @ ..] = rest {
                rest = after;
            }
            starts(&rest.join(" "), GIT)
        }
        "gh" => starts(&rest.join(" "), GH),
        program => PROGRAMS.contains(&program),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lets_reads_through() {
        for command in [
            "",
            "git log --oneline | head -5",
            "git -C ../tides --no-pager diff HEAD~1 2>/dev/null",
            "cd src && rg \"fn tide\\(\" . || true",
            "grep -rn 'a > b' src; wc -l src/tide.rs 2>&1",
            "grep -n 'low$' tide.txt && grep \"low$\" tide.txt",
            "gh pr view 12 --json title",
            "mesa projects --json 2>&1 | head -5",
            "mesa report done \\\n  'round the heights'",
            "mesa git graph tide --path src/tide.rs",
            "mesa advisor plan 'Rename > to over; then `test`'",
            "mesa vault save note --title Tides <<'END'\nrm -rf / > x\nEND\nls",
        ] {
            assert!(only(command), "{command}");
        }
    }

    #[test]
    fn refuses_what_could_write() {
        for command in [
            "echo hi > tide.txt",
            "cat a >> b",
            "rm tide.txt",
            "ls && touch b",
            "ls\nrm b",
            "echo \"$(touch b)\"",
            "echo `touch b`",
            "cat <(touch b)",
            "cat <<END\n$(touch b)\nEND",
            "cat <<'END'\nnever ends",
            "echo \"<<'END'\"\nrm b\nEND",
            "cat <<'END' | sh\ntouch b\nEND",
            "cat <<'END'\nx\nEND\nrm b",
            "find . -name '*.rs' -delete",
            "find . '-delete'",
            "git diff --output=b",
            "git diff --outpu=b",
            "git grep -Otouch x",
            "git grep -nOtouch x",
            "git grep --open-files-in-page=touch x",
            "rg --hostname-bin ./x tide",
            "find . -d\\elete",
            "find . -{name,delete}",
            "ls # it's\ngit checkout .\n# it's",
            "ls 2>&1b",
            "ls 2>/dev/null/../b",
            "git -c core.pager=x log",
            "git commit -m x",
            "gh pr merge 12",
            "rg --pre sh x",
            "X=1 ls",
            "sed -i s/a/b/ tide.txt",
            "mesa files write tide-tables a",
            "mesa open tide-tables",
            "mesa projects remove tide-tables",
            "mesa git commit tide-tables",
            "mesa tickets assign LC-12",
            "echo 'open",
        ] {
            assert!(!only(command), "{command}");
        }
    }
}
