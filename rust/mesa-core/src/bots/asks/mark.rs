//! The mark of a comment a bot wrote. It is posted with the person's own account, so nothing else
//! tells it from theirs. Plain words, since they are the one thing every tracker keeps: an HTML
//! comment is dropped or shown by some.

/// The last line of a bot's comment.
pub(crate) const MARK: &str = "(from a Mesa bot)";

/// What a bot and each of its workers are told of it.
pub(crate) fn told() -> String {
    format!(
        "End each comment you post directly on a ticket or a pull request with a line of its own: {MARK}. It tells Mesa the comment is not the person's, so it asks no bot. Omit this marker and any bot signature from private review drafts left for the person to publish."
    )
}

/// Whether a bot wrote `text`: a line ends with the mark, but for a quoted one.
/// shortcut: ClickUp's plain text does not show what is quoted, so a person's ask there that quotes a
/// whole marked comment is taken as a bot's; read its rich text if someone misses one.
pub(crate) fn is_marked(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        !line.starts_with('>') && line.trim_end_matches(['*', '_']).ends_with(MARK)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_its_own_marks_and_a_quote_does_not() {
        for bots in [
            "@mesa scout done\n\n(from a Mesa bot)",
            "Done.\r\n_(from a Mesa bot)_\r\n\r\nGenerated with a tool",
            "Done. (from a Mesa bot)",
        ] {
            assert!(is_marked(bots), "{bots}");
        }
        for persons in [
            "@mesa scout why?\n\n> Done.\n> (from a Mesa bot)",
            "@mesa scout drop \"(from a Mesa bot)\" from your comments",
            "@mesa scout look",
        ] {
            assert!(!is_marked(persons), "{persons}");
        }
        assert!(told().contains(MARK));
    }
}
