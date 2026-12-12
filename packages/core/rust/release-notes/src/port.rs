//! The Rust port of `src/release/notes.ts`: CHANGELOG.md's version sections as plain notes.

#![forbid(unsafe_code)]

use serde_json::json;

/// JS `\s` and what `trim` removes: WhiteSpace and LineTerminator. Not Rust's `is_whitespace`,
/// which takes U+0085 and leaves U+FEFF.
fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// Where a multiline `^` matches: after a LineTerminator.
fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `text.split(/^(?=<prefix>)/m)`: a piece starts at each line that starts with `prefix`.
fn split_at_lines<'a>(text: &'a str, prefix: &str) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        let next = i + c.len_utf8();
        if is_line_end(c) && text[next..].starts_with(prefix) {
            parts.push(&text[start..next]);
            start = next;
        }
    }
    parts.push(&text[start..]);
    parts
}

/// `/^## (\S+) - (\d{4}-\d{2}-\d{2})/`: the version and the date.
fn heading(part: &str) -> Option<(&str, &str)> {
    let rest = part.strip_prefix("## ")?;
    let end = rest.find(is_space).unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    let (version, after) = rest.split_at(end);
    let date = after.strip_prefix(" - ")?.get(..10)?;
    let shape = date.bytes().enumerate().all(|(i, b)| match i {
        4 | 7 => b == b'-',
        _ => b.is_ascii_digit(),
    });
    shape.then_some((version, date))
}

/// The group a `### ` heading's name files its notes under, as `GROUPS` maps it.
enum Group {
    Into(usize),
    Skip,
    /// A key of `Object.prototype`: `GROUPS` finds it, and `notes[list].push` then throws.
    Throws,
}

fn group(name: &str) -> Group {
    match name {
        "Added" | "Features" => Group::Into(0),
        "Changed" | "Performance" | "Breaking changes" => Group::Into(1),
        "Fixed" | "Fixes" => Group::Into(2),
        "constructor"
        | "__defineGetter__"
        | "__defineSetter__"
        | "hasOwnProperty"
        | "__lookupGetter__"
        | "__lookupSetter__"
        | "isPrototypeOf"
        | "propertyIsEnumerable"
        | "toString"
        | "valueOf"
        | "__proto__"
        | "toLocaleString" => Group::Throws,
        _ => Group::Skip,
    }
}

/// `group.slice(4, group.indexOf('\n')).trim()`. With no newline JS cuts the last UTF-16 unit; when
/// that halves an astral character the name holds a lone surrogate, which names no group.
fn group_name(group: &str) -> Option<&str> {
    let name = match group.find('\n') {
        Some(nl) => &group[4..nl],
        None => {
            let body = &group[4..];
            match body.chars().next_back() {
                Some(last) if last.len_utf16() == 2 => return None,
                Some(last) => &body[..body.len() - last.len_utf8()],
                None => body,
            }
        }
    };
    Some(name.trim_matches(is_space))
}

/// `/^\(#\d+(?:, #\d+)*\)$/`.
fn is_reference(s: &str) -> bool {
    let Some(inner) = s.strip_prefix("(#").and_then(|s| s.strip_suffix(')')) else {
        return false;
    };
    inner
        .split(", #")
        .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// `text` without its trailing `(#123)` or `(#1, #2)` references, one at a time.
fn without_references(text: &str) -> &str {
    let mut rest = text.trim_end_matches(is_space);
    while let Some(open) = rest.rfind("(#") {
        if !is_reference(&rest[open..]) {
            break;
        }
        rest = rest[..open].trim_end_matches(is_space);
    }
    rest
}

/// One `\*\*[^*]+\*\*` at `at`: where it ends.
fn label(s: &str, at: usize) -> Option<usize> {
    let rest = s[at..].strip_prefix("**")?;
    let inner = rest.find('*').unwrap_or(rest.len());
    (inner > 0 && rest[inner..].starts_with("**")).then_some(at + 2 + inner + 2)
}

/// Where `/^(?:\*\*[^*]+\*\*(?:, )?)+: /` ends. Each label fixes where the next may start, so the
/// regex's backtracking walks one chain and keeps the deepest `: ` on it.
fn labels_end(s: &str) -> Option<usize> {
    let mut at = 0;
    let mut found = None;
    while let Some(end) = label(s, at) {
        at = if s[end..].starts_with(", ") {
            end + 2
        } else {
            end
        };
        if s[at..].starts_with(": ") {
            found = Some(at + 2);
        }
    }
    found
}

/// A bullet as plain text: no `(#123)` references, no older `**area**: ` labels, a capital first.
fn plain(line: &str) -> String {
    let text = without_references(&line[2..]);
    let text = &text[labels_end(text).unwrap_or(0)..];
    let mut chars = text.chars();
    match chars.next() {
        // charAt(0) is one UTF-16 unit: an astral first character stays as it is.
        Some(c) if c.len_utf16() == 1 => c.to_uppercase().chain(chars).collect(),
        _ => text.to_string(),
    }
}

/// Port of `parseChangelog` (`src/release/notes.ts:55`): every version section, newest first.
pub fn parse_changelog(changelog: String) -> Result<Vec<serde_json::Value>, String> {
    let mut sections = Vec::new();
    for part in split_at_lines(&changelog, "## ") {
        let Some((version, date)) = heading(part) else {
            continue;
        };
        let mut lists: [Vec<String>; 3] = Default::default();
        for g in split_at_lines(part, "### ").into_iter().skip(1) {
            let bullets = g.split('\n').filter(|line| line.starts_with("- "));
            match group_name(g).map(group) {
                Some(Group::Into(i)) => lists[i].extend(bullets.map(plain)),
                Some(Group::Throws) if bullets.count() > 0 => {
                    return Err(
                        "TypeError: Cannot read properties of undefined (reading 'push')".into(),
                    );
                }
                _ => {}
            }
        }
        let [added, changed, fixed] = lists;
        sections.push(json!({ "version": version, "date": date, "added": added, "changed": changed, "fixed": fixed }));
    }
    Ok(sections)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn reads_a_version_section() {
        let notes = parse_changelog(
            "## 1.2.0 - 2026-01-02\n### Added\n- **app**: a thing (#1, #2)\n### Other\n- skip\n"
                .into(),
        )
        .unwrap();
        let empty: Vec<Value> = vec![];
        assert_eq!(
            notes,
            vec![
                json!({ "version": "1.2.0", "date": "2026-01-02", "added": ["A thing"], "changed": empty, "fixed": empty })
            ]
        );
    }

    #[test]
    fn throws_on_a_prototype_heading_with_notes() {
        assert!(parse_changelog("## 1 - 2026-01-01\n### toString\n- x\n".into()).is_err());
    }
}
