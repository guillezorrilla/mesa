//! The pages an agent shows before its first session, which only the person answers.

/// Whether the screen is a page the agent shows before a first session, or before one in a new folder: its looks,
/// its sign-in, its maker's notes and terms, or whether it trusts the folder. Read on 2026-12-24 off Claude Code
/// 2.1.358, Codex 0.180.0 and Antigravity 1.6.4, whose pages after a sign-in are known by their titles alone.
pub fn shows(agent: &str, tail: &str) -> bool {
    let lower = tail.to_lowercase();
    let pages: &[&[&str]] = match agent {
        "claude" => &[
            &["choose the text style", "/theme"],
            &["select login method"],
            &["security notes:", "press enter to continue"],
            &["no, exit", "yes, i trust this "],
        ],
        "codex" => &[
            &["trust this folder?", "trust and continue"],
            &["do you trust the contents of this directory?"],
        ],
        "antigravity" => &[
            &["select login method"],
            &["choose your color scheme"],
            &["terms of service & data use"],
            &["do you trust the contents of this project?"],
        ],
        _ => &[],
    };
    pages
        .iter()
        .any(|page| page.iter().all(|words| lower.contains(words)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn words_of_a_page_in_a_reply_are_not_the_page() {
        assert!(!super::shows(
            "claude",
            "The page lets you choose the text style"
        ));
    }
}
