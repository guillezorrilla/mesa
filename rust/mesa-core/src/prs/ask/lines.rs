//! The lines a question is about, quoted with their numbers.

use serde_json::Value;

type Lines = std::ops::RangeInclusive<usize>;

/// `lines` of `text` and up to `around` more on each side, each after its number.
pub(crate) fn numbered(text: &str, lines: &Lines, around: usize) -> String {
    let first = lines.start().saturating_sub(around).max(1);
    let wanted = text.lines().enumerate().skip(first - 1);
    wanted
        .take_while(|(i, _)| *i < lines.end() + around)
        .map(|(i, line)| format!("{} {line}\n", i + 1))
        .collect()
}

/// `lines` of the old version, which only the changes of its file show.
pub(crate) fn of_old(changes: &str, lines: &Lines) -> String {
    let rows = crate::git::command::diff_rows(changes).unwrap_or_default();
    let old = rows.iter().filter_map(|row| {
        let n = row["oldLine"].as_u64()? as usize;
        let text = row["left"].as_str()?;
        lines.contains(&n).then(|| format!("{n} {text}\n"))
    });
    old.collect()
}

pub(crate) fn overlaps(thread: &Value, lines: &Lines) -> bool {
    let Some(last) = thread["line"].as_u64() else {
        return false;
    };
    let first = thread["from"].as_u64().unwrap_or(last);
    first as usize <= *lines.end() && last as usize >= *lines.start()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_quoted_with_their_numbers() {
        assert_eq!(numbered("a\nb\nc\nd", &(2..=3), 0), "2 b\n3 c\n");
        assert_eq!(numbered("a\nb\nc\nd", &(2..=2), 1), "1 a\n2 b\n3 c\n");
        assert_eq!(numbered("a", &(4..=4), 0), "");
        let patch = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n a\n-b\n+B\n";
        assert_eq!(of_old(patch, &(2..=2)), "2 b\n");
    }
}
