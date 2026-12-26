//! The shell commands Mesa lets a session run unasked (claude_rules.rs `unasked`), and whether one is among
//! them, for an agent that takes no such rule itself: Antigravity, whose requests the host answers.

#[derive(Clone, Default)]
pub struct Unasked {
    /// With any words after them.
    pub commands: Vec<&'static str>,
    /// Only as written.
    pub exact: Vec<&'static str>,
}

impl Unasked {
    /// Whether `command` runs one of these and nothing else: one line of plain and quoted words,
    /// with nothing for the shell to expand, chain or redirect.
    pub(crate) fn allows(&self, command: &str) -> bool {
        let command = command.trim_matches(|c: char| c.is_ascii_whitespace());
        let named = self.commands.iter().any(|a| {
            command
                .strip_prefix(a)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        });
        self.exact.contains(&command) || named && plain(command)
    }
}

fn plain(command: &str) -> bool {
    let mut quote = None;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (_, c) if c.is_control() && !(quote.is_some() && matches!(c, '\n' | '\t')) => {
                return false;
            }
            // Shells differ on a backslash in single quotes.
            (Some('\''), '\\') => return false,
            (Some('\''), _) => {}
            (Some(_), '$' | '`') => return false,
            // An interactive shell puts a line of its history there.
            (Some(_), '!') if !matches!(chars.peek(), None | Some(' ' | '"')) => return false,
            (Some(_), '\\') => {
                if chars.next().is_none_or(char::is_control) {
                    return false;
                }
            }
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, c) if c.is_alphanumeric() || " _@%+=:,./-".contains(c) => {}
            (None, _) => return false,
        }
    }
    quote.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lone_allowed_command_runs_unasked() {
        let unasked = Unasked {
            commands: vec!["mesa report", "pwd"],
            exact: vec!["mesa usage"],
        };
        let runs = |command: &str| unasked.allows(command);
        for yes in [
            "pwd",
            " mesa usage\n",
            "mesa report done \"All counted! None left!\"",
            "mesa report done 'Two\nlines'",
            "mesa report done \"Counted 3 (it's all); \\\"none\\\" missing\"",
            "mesa report question 'Costs $3?' --details notes/a.md",
        ] {
            assert!(runs(yes), "{yes}");
        }
        for no in [
            "mesa reports deny x",
            "mesa send x hi",
            "pwd; rm -r x",
            "pwd && rm x",
            "pwd\nrm x",
            "pwd | sh",
            "pwd > x",
            "pwd $(rm x)",
            "mesa report done \"$(rm x)\"",
            "mesa report done \"`rm x`\"",
            "mesa report done 'open",
            "X=1 pwd",
            "mesa usage --json",
            "mesa report done \"!rm\"",
            "mesa report done 'a\\' b",
            "mesa report done 'a\rb'",
            "pwd\u{a0}",
        ] {
            assert!(!runs(no), "{no}");
        }
    }
}
