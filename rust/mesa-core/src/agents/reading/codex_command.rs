//! A Codex command as a person would type it: out of the shell Codex runs it in ("/bin/zsh -lc"), and
//! out of the JavaScript its newer models call their tools from ("exec").

use crate::agents::reading::codex_turns::{codex_kind, patch_edits};
use crate::agents::reading::turns::{Step, first_line_of, tool};

/// Whether "program -flag" is a shell told to run the command after it.
fn runs_shell(program: &str, flag: &str) -> bool {
    let name = program.rsplit('/').next().unwrap_or(program);
    matches!(name, "bash" | "zsh" | "sh") && matches!(flag, "-lc" | "-c")
}

/// The command of an argv.
pub fn of_words(words: &[&str]) -> String {
    match words {
        [program, flag, command] if runs_shell(program, flag) => (*command).to_owned(),
        _ => words.join(" "),
    }
}

/// The command of a line the app server quotes for a shell; one that is no such line as it is.
pub fn of_line(line: &str) -> String {
    let mut parts = line.trim().splitn(3, ' ');
    if let (Some(program), Some(flag), Some(rest)) = (parts.next(), parts.next(), parts.next())
        && runs_shell(program, flag)
        && let Some(command) = one_word(rest)
    {
        return command;
    }
    line.to_owned()
}

/// "quoted" as the one word a POSIX shell reads it as; none when it is more words, or left open.
fn one_word(quoted: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = quoted.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => loop {
                match chars.next()? {
                    '\'' => break,
                    c => out.push(c),
                }
            },
            '"' => loop {
                match chars.next()? {
                    '"' => break,
                    '\\' => match chars.next()? {
                        c @ ('"' | '\\' | '$' | '`') => out.push(c),
                        '\n' => {}
                        c => out.extend(['\\', c]),
                    },
                    c => out.push(c),
                }
            },
            '\\' => out.push(chars.next()?),
            c if c.is_whitespace() => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

/// A piece of a script: a string, a name, or any other character.
#[derive(PartialEq)]
enum Token {
    Text(String),
    Name(String),
    Mark(char),
}

/// A string literal's words, from after its opening "quote".
fn literal(chars: &mut std::iter::Peekable<std::str::Chars>, quote: char, raw: bool) -> String {
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == quote {
            break;
        }
        if c != '\\' || raw {
            out.push(c);
            continue;
        }
        let hex = |chars: &mut std::iter::Peekable<std::str::Chars>, n: usize| {
            let digits: String = std::iter::from_fn(|| chars.next_if(char::is_ascii_hexdigit))
                .take(n)
                .collect();
            u32::from_str_radix(&digits, 16)
                .ok()
                .and_then(char::from_u32)
                .unwrap_or(char::REPLACEMENT_CHARACTER)
        };
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('x') => out.push(hex(chars, 2)),
            // shortcut: a character written as two \u halves reads as two marks; pair them if one shows up.
            Some('u') => out.push(hex(chars, 4)),
            Some('\n') | None => {}
            Some(c) => out.push(c),
        }
    }
    out
}

fn tokens(code: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' | '\'' | '`' => {
                let raw = c == '`' && out.last() == Some(&Token::Name("raw".into()));
                out.push(Token::Text(literal(&mut chars, c, raw)));
            }
            '/' if chars.peek() == Some(&'/') => while chars.next_if(|c| *c != '\n').is_some() {},
            c if c.is_alphanumeric() || c == '_' || c == '$' => {
                let mut name = String::from(c);
                while let Some(c) = chars.next_if(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
                {
                    name.push(c);
                }
                out.push(Token::Name(name));
            }
            c if c.is_whitespace() => {}
            c => out.push(Token::Mark(c)),
        }
    }
    out
}

/// What a script does, one step for each tool it calls (the first by the call's own "id", as a
/// patch's edits are); a script that calls none is a step that says it ran.
pub(super) fn script_steps(id: &str, code: &str) -> Option<Vec<Step>> {
    let tokens = tokens(code);
    let called = |at: usize| match tokens.get(at..at + 4)? {
        [
            Token::Name(tools),
            Token::Mark('.'),
            Token::Name(name),
            Token::Mark('('),
        ] if tools == "tools" => Some(name.as_str()),
        _ => None,
    };
    let calls: Vec<(usize, &str)> = (0..tokens.len())
        .filter_map(|at| Some((at, called(at)?)))
        .collect();
    let mut steps = Vec::new();
    for (nth, (at, name)) in calls.iter().enumerate() {
        let end = calls.get(nth + 1).map_or(tokens.len(), |next| next.0);
        let given = &tokens[at + 4..end];
        let patch = || {
            // A patch may be named before the call that applies it.
            tokens.iter().find_map(|t| match t {
                Token::Text(text) if text.starts_with("*** Begin Patch") => Some(text),
                _ => None,
            })
        };
        let command = given.windows(3).enumerate().find_map(|(index, w)| match w {
            [
                Token::Text(key) | Token::Name(key),
                Token::Mark(':'),
                Token::Text(command),
            ] if key == "cmd" || key == "command" => Some((
                command,
                matches!(given.get(index + 3), Some(Token::Mark('}' | ','))),
            )),
            _ => None,
        });
        if *name == "apply_patch"
            && let Some(patch) = patch()
        {
            steps.extend(patch_edits(id, patch)?);
        } else if let Some((command, literal)) = command {
            let mut step = tool(id, "command", "shell", first_line_of(command), "running");
            step.inspect.single_command = literal
                && *name == "exec_command"
                && calls.len() == 1
                && !command.contains(['\n', '\r']);
            steps.push(step);
        } else {
            steps.push(tool(id, codex_kind(name), name, String::new(), "running"));
        }
    }
    if steps.is_empty() {
        steps.push(tool(id, "script", "exec", String::new(), "running"));
    }
    if let Some(first) = steps.first_mut() {
        first.inspect.input = crate::agents::reading::turns::keep(code);
    }
    for (nth, step) in steps.iter_mut().enumerate().skip(1) {
        step.id = format!("{id}:{nth}");
    }
    Some(steps)
}

/// What a script printed, without the lines Codex puts over it, and whether it failed.
pub(super) fn script_output(output: &str) -> (&str, bool) {
    let failed = output.starts_with("Script failed\n");
    if !failed && !output.starts_with("Script completed\n") {
        return (output, false);
    }
    let printed = output.split_once("Output:\n").map_or("", |(_, rest)| rest);
    (printed.trim_start_matches('\n'), failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::reading::turns::StepKind;

    fn lines(code: &str) -> Vec<(String, String, String)> {
        let steps = script_steps("c", code).unwrap();
        let line = |s: Step| match s.kind {
            StepKind::Tool { name, target, .. } => (s.id, name, target),
            StepKind::Edit { path, .. } => (s.id, "edit".into(), path),
            StepKind::Thought { text } => (s.id, "thought".into(), text),
        };
        steps.into_iter().map(line).collect()
    }

    #[test]
    fn a_command_is_what_its_shell_runs() {
        assert_eq!(
            of_line(r#"/bin/zsh -lc "touch tide.txt && ls""#),
            "touch tide.txt && ls"
        );
        assert_eq!(
            of_line(r#"/bin/zsh -lc 'echo "a"'"'"'b"'"#),
            r#"echo "a"'b""#
        );
        assert_eq!(of_line("/bin/bash -lc ls"), "ls");
        assert_eq!(
            of_line(r#"/bin/zsh -lc "echo \"\$HOME\"""#),
            r#"echo "$HOME""#
        );
        for as_is in [
            "git status",
            "zsh -lc a b",
            "zsh -lc 'open",
            "zsh deploy.sh now",
        ] {
            assert_eq!(of_line(as_is), as_is);
        }
        assert_eq!(of_words(&["/bin/zsh", "-lc", "ls"]), "ls");
        assert_eq!(of_words(&["git", "status", "-s"]), "git status -s");
    }

    #[test]
    fn a_script_is_the_tools_it_calls() {
        let one = |line: &str| vec![("c".to_owned(), "shell".to_owned(), line.to_owned())];
        let code = r#"const r = await tools.exec_command({cmd:"rg -n \"tide\" log.md",workdir:"/w"}); text(r.output)"#;
        assert_eq!(lines(code), one(r#"rg -n "tide" log.md"#));
        let quoted = r#"// don't stop
await tools.exec_command({ "workdir": '/w', 'cmd': 'echo "tools.exec_command("' })"#;
        assert_eq!(lines(quoted), one(r#"echo "tools.exec_command(""#));
        let two =
            "await Promise.all([tools.exec_command({cmd:`ls`}), tools.view_image({path:'a.png'})])";
        let read: Vec<_> = lines(two).into_iter().map(|l| (l.0, l.1)).collect();
        assert_eq!(
            read,
            [
                ("c".into(), "shell".into()),
                ("c:1".into(), "view_image".into())
            ]
        );
        let patch = r#"const p = "*** Begin Patch\n*** Update File: a.md\n+x\n*** Add File: b.md\n+y\n*** End Patch"; await tools.apply_patch(p)"#;
        let paths: Vec<_> = lines(patch).into_iter().map(|l| (l.0, l.2)).collect();
        assert_eq!(
            paths,
            [("c".into(), "a.md".into()), ("c:1".into(), "b.md".into())]
        );
        assert_eq!(lines("text(1 + 1)")[0].1, "exec");
        // A command it works out as it runs has no words to show.
        assert_eq!(lines("tools.exec_command({cmd: made})")[0].2, "");
    }

    #[test]
    fn a_scripts_output_is_what_it_printed() {
        let over = "Wall time 0.4 seconds\nOutput:\n\nthree";
        assert_eq!(
            script_output(&format!("Script completed\n{over}")),
            ("three", false)
        );
        assert_eq!(
            script_output(&format!("Script failed\n{over}")),
            ("three", true)
        );
        assert_eq!(script_output("three"), ("three", false));
    }
}
