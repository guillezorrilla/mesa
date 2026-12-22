//! Whether a shell command is one Mesa lets a session run unasked (command.rs `unasked_commands`), for an
//! agent that takes no such rule itself: Antigravity, whose requests the host answers.

/// Whether `command` runs one of `allowed` and nothing else: one line of plain and quoted words, with
/// nothing for the shell to expand, chain or redirect.
pub(crate) fn runs_only(command: &str, allowed: &[&str]) -> bool {
    let command = command.trim();
    let named = allowed.iter().any(|a| {
        command
            .strip_prefix(a)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    });
    named && plain(command)
}

fn plain(command: &str) -> bool {
    let mut quote = None;
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('\''), _) => {}
            (Some(_), '$' | '`') => return false,
            (Some(_), '\\') => {
                if chars.next().is_none() {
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
        let runs = |command: &str| runs_only(command, &["mesa report", "pwd"]);
        for yes in [
            "pwd",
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
        ] {
            assert!(!runs(no), "{no}");
        }
    }
}
