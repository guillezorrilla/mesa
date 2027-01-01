//! The text of a bot's note: its purpose and its memory under their headings. A change of one
//! section leaves the rest, which a person may have added to.

use std::ops::Range;

use crate::shared::formats::schema::js_trim;

const PURPOSE: &str = "Purpose";
pub(crate) const MEMORY: &str = "Memory";

/// The note of the bot `name` before anything is written in it.
pub(crate) fn blank(name: &str) -> String {
    format!("# {name}\n\n## {PURPOSE}\n\n## {MEMORY}\n")
}

/// Where the text under `## <heading>` runs: to the next heading of its level or above.
fn section(body: &str, heading: &str) -> Option<Range<usize>> {
    let mut at = 0;
    let mut start = None;
    for line in body.split_inclusive('\n') {
        let text = line.trim_end();
        match start {
            None if text
                .strip_prefix("## ")
                .is_some_and(|h| h.trim() == heading) =>
            {
                start = Some(at + line.len());
            }
            Some(from) if is_heading(text) => return Some(from..at),
            _ => {}
        }
        at += line.len();
    }
    start.map(|from| from..at)
}

/// Whether `line` ends the section above it.
pub(crate) fn is_heading(line: &str) -> bool {
    line.starts_with("# ") || line.starts_with("## ")
}

/// The text under `## <heading>`, trimmed; empty when the note has none.
fn text_of<'a>(body: &'a str, heading: &str) -> &'a str {
    section(body, heading).map_or("", |range| js_trim(&body[range]))
}

/// `text` put under `## <heading>`, which is added at the end of a note without it.
fn set_section(body: &mut String, heading: &str, text: &str) {
    let range = section(body, heading).unwrap_or_else(|| {
        if !body.is_empty() && !body.ends_with("\n\n") {
            body.push_str(if body.ends_with('\n') { "\n" } else { "\n\n" });
        }
        body.push_str(&format!("## {heading}\n"));
        body.len()..body.len()
    });
    let text = if text.is_empty() {
        String::new()
    } else {
        format!("\n{text}\n")
    };
    let gap = if range.end == body.len() { "" } else { "\n" };
    body.replace_range(range, &format!("{text}{gap}"));
}

pub(crate) fn purpose(body: &str) -> &str {
    text_of(body, PURPOSE)
}

pub(crate) fn set_purpose(body: &mut String, text: &str) {
    set_section(body, PURPOSE, text);
}

/// The memory's lines, oldest first: each bullet under its heading.
pub(crate) fn memory(body: &str) -> Vec<&str> {
    text_of(body, MEMORY)
        .lines()
        .filter_map(|line| line.strip_prefix("- "))
        .collect()
}

/// `fact` as a line of the memory, with today before it.
pub(crate) fn dated(fact: &str) -> String {
    format!("{}: {fact}", crate::shared::local_time::today())
}

/// What a line of the memory says, without its date.
pub(crate) fn fact(line: &str) -> &str {
    parts(line).1
}

/// A line's date, none for one a person wrote without, and what it says.
pub(crate) fn parts(line: &str) -> (Option<&str>, &str) {
    let day = |day: &str| {
        let is = |(at, c): (usize, char)| match at {
            4 | 7 => c == '-',
            _ => c.is_ascii_digit(),
        };
        day.len() == 10 && day.chars().enumerate().all(is)
    };
    match line.split_once(": ") {
        Some((before, fact)) if day(before) => (Some(before), fact),
        _ => (None, line),
    }
}

/// `line` added as the memory's last.
pub(crate) fn add_memory(body: &mut String, line: &str) {
    let kept = text_of(body, MEMORY);
    let text = if kept.is_empty() {
        format!("- {line}")
    } else {
        format!("{kept}\n- {line}")
    };
    set_section(body, MEMORY, &text);
}

/// The text under `## <heading>` in pieces that make it again when joined by a line end: each bullet
/// with the indented lines under it, and every other line by itself.
pub(crate) fn pieces(body: &str, heading: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for line in text_of(body, heading).lines() {
        match all.last_mut() {
            Some(last) if last.starts_with("- ") && line.starts_with([' ', '\t']) => {
                last.push('\n');
                last.push_str(line);
            }
            _ => all.push(line.to_owned()),
        }
    }
    all
}

pub(crate) fn set_pieces(body: &mut String, heading: &str, pieces: &[String]) {
    set_section(body, heading, js_trim(&pieces.join("\n")));
}

/// The memory's line `number`, from 1 as `memory` lists them, taken out with the indented lines a
/// person wrote under it; none when there is no such line.
pub(crate) fn remove_memory(body: &mut String, number: usize) -> Option<String> {
    let mut pieces = pieces(body, MEMORY);
    let mut facts = (0..pieces.len()).filter(|at| pieces[*at].starts_with("- "));
    let at = facts.nth(number.checked_sub(1)?)?;
    let gone = pieces.remove(at);
    set_pieces(body, MEMORY, &pieces);
    Some(gone.lines().next()?.trim_start_matches("- ").to_owned())
}

/// The note's title line, when it is still the bot's old name, in its new one.
pub(crate) fn retitle(body: &mut String, old: &str, new: &str) {
    let title = format!("# {old}");
    let line = body.lines().next().unwrap_or_default();
    if line.trim_end() == title {
        body.replace_range(..line.len(), &format!("# {new}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_one_section_and_keeps_the_rest() {
        let mut body = "# scout\n\n## Purpose\n\n## Memory\n".to_owned();
        assert_eq!(purpose(&body), "");
        set_purpose(&mut body, "Watch the tides.\n\nBe brief.");
        assert_eq!(
            body,
            "# scout\n\n## Purpose\n\nWatch the tides.\n\nBe brief.\n\n## Memory\n"
        );
        assert_eq!(purpose(&body), "Watch the tides.\n\nBe brief.");
        body.push_str("\n- 2026-01-01: metres\n\n## Mine\n\nkept\n");
        set_purpose(&mut body, "");
        assert_eq!(
            body,
            "# scout\n\n## Purpose\n\n## Memory\n\n- 2026-01-01: metres\n\n## Mine\n\nkept\n"
        );
    }

    #[test]
    fn adds_and_removes_one_memory_line() {
        let mut body = "# scout\n\n## Purpose\n\n## Memory\n".to_owned();
        for line in ["a: one", "b: two", "c: three"] {
            add_memory(&mut body, line);
        }
        assert!(
            body.ends_with("## Memory\n\n- a: one\n- b: two\n- c: three\n"),
            "{body}"
        );
        body = body.replace("- b: two\n", "- b: two\n  more on two\n") + "\n## Mine\n";
        assert_eq!(remove_memory(&mut body, 2).as_deref(), Some("b: two"));
        assert_eq!(memory(&body), ["a: one", "c: three"]);
        assert!(body.ends_with("- c: three\n\n## Mine\n") && !body.contains("more on two"));
        assert_eq!(remove_memory(&mut body, 3), None);
        assert_eq!(remove_memory(&mut body, 0), None);
    }

    #[test]
    fn a_line_of_the_memory_says_its_fact_without_its_date() {
        assert_eq!(fact(&dated("Tides: in feet")), "Tides: in feet");
        assert_eq!(fact("Tides: in feet"), "Tides: in feet");
    }

    #[test]
    fn adds_the_section_a_person_removed() {
        let mut body = "my notes".to_owned();
        set_purpose(&mut body, "Watch.");
        assert_eq!(body, "my notes\n\n## Purpose\n\nWatch.\n");
    }
}
