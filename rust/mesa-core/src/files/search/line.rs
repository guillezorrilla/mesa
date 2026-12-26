//! One line of `git grep`'s output, read as a hit: where it is, its text, and each match in it.

use serde_json::{Value, json};

/// The matches' colour, one no other part of the line has.
pub const COLOUR: &str = "#fe01fd";
const START: &str = "\x1b[38;2;254;1;253m";
const END: &str = "\x1b[m";
/// A minified file's line is megabytes long: past this, only what is around the first match is kept.
const LONGEST: usize = 400;
const BEFORE: usize = 80;

/// Whether `read` would read it.
pub fn is_hit(line: &[u8]) -> bool {
    line.iter().filter(|byte| **byte == 0).nth(2).is_some()
}

/// The path and the hit: `line`, `column` and `length` are the first match's place in the file, from
/// 1 and in UTF-16 units as an editor counts; `ranges` are each match's place in `text`.
pub fn read(line: &[u8]) -> Option<(String, Value)> {
    let mut parts = line.splitn(4, |byte| *byte == 0);
    let path = String::from_utf8_lossy(parts.next()?).into_owned();
    let number = |part: &[u8]| std::str::from_utf8(part).ok()?.parse::<u64>().ok();
    let line = number(parts.next()?)?;
    number(parts.next()?)?;
    let coloured = String::from_utf8_lossy(parts.next()?);
    let (text, matches) = matches(coloured.strip_suffix('\r').unwrap_or(&coloured));
    let units = |text: &str| text.encode_utf16().count();
    let first = matches.first().copied().unwrap_or([0, 0]);
    let column = units(&text[..first[0]]);
    let length = units(&text[first[0]..first[1]]);
    let (from, to) = window(&text, first[0]);
    let ranges: Vec<[usize; 2]> = matches
        .iter()
        .filter(|[start, _]| (from..to).contains(start))
        .map(|[start, end]| [start, end].map(|at| units(&text[from..(*at).min(to)])))
        .collect();
    let hit = json!({
        "line": line,
        "column": column + 1,
        "length": length,
        "text": text[from..to],
        "ranges": ranges,
    });
    Some((path, hit))
}

/// The text without its colours, and where each match is in it, in bytes.
fn matches(coloured: &str) -> (String, Vec<[usize; 2]>) {
    let (mut text, mut found) = (String::with_capacity(coloured.len()), Vec::new());
    let mut rest = coloured;
    while let Some((before, after)) = rest.split_once(START) {
        text.push_str(before);
        let (matched, after) = after.split_once(END).unwrap_or((after, ""));
        found.push([text.len(), text.len() + matched.len()]);
        text.push_str(matched);
        rest = after;
    }
    text.push_str(rest);
    (text, found)
}

/// The part of `text` a hit keeps, in bytes: all of it, or the characters around `first`.
fn window(text: &str, first: usize) -> (usize, usize) {
    if text.len() <= LONGEST {
        return (0, text.len());
    }
    let ends = |mut at: usize| {
        while !text.is_char_boundary(at) {
            at += 1;
        }
        at
    };
    let from = match first {
        at if at <= LONGEST - BEFORE => 0,
        at => ends(at - BEFORE),
    };
    (from, ends((from + LONGEST).min(text.len())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(text: &str) -> Value {
        read(format!("src/oak.ts\x007\x003\x00{text}").as_bytes())
            .unwrap()
            .1
    }

    #[test]
    fn every_match_of_a_line_has_its_place_in_utf16() {
        let line = format!("\u{1f333} {START}oak{END} and {START}Oak{END}\r");
        assert_eq!(
            hit(&line),
            json!({"line": 7, "column": 4, "length": 3, "text": "\u{1f333} oak and Oak",
                "ranges": [[3, 6], [11, 14]]})
        );
    }

    #[test]
    fn a_long_line_is_cut_around_its_match() {
        let far = "x".repeat(5000);
        let hit = hit(&format!("{far}{START}oak{END}{far}"));
        assert_eq!(
            (&hit["column"], &hit["ranges"]),
            (&json!(5001), &json!([[80, 83]]))
        );
        assert_eq!(hit["text"].as_str().unwrap().len(), LONGEST);
    }
}
