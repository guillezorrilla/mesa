//! A note's text read as core reads it: its frontmatter between the fences, the body after it, and the
//! project it names. Frontmatter shared/formats/yaml.rs is unsure of is `None`.

use serde_json::{Value, json};

/// `parseNote`'s frontmatter: the YAML between the fences, `{}` with none (or an empty one);
/// `None` for YAML shared/formats/yaml.rs leaves to the original.
pub fn frontmatter(text: &str) -> Option<Value> {
    let (yaml, _) = fenced(text)?;
    // inventory.ts: frontmatter that does not parse reads as none.
    match crate::shared::formats::yaml::caught(yaml) {
        Ok(Value::Null) | Err(_) => Some(json!({})),
        Ok(value) => Some(value),
    }
}

/// `parseNote`: the frontmatter (`{}` for none or null) and the body after the fences; `None`
/// where its YAML throws, which is the original's to word.
pub fn note(text: &str) -> Option<(Value, &str)> {
    let (yaml, body) = fenced(text)?;
    match crate::shared::formats::yaml::parse(yaml)? {
        Value::Null => Some((json!({}), body)),
        value => Some((value, body)),
    }
}

/// A note's frontmatter YAML (empty for none, or only blank lines) and its body.
fn fenced(text: &str) -> Option<(&str, &str)> {
    Some(match fences(text) {
        None => ("", text),
        Some((yaml, body)) if yaml.chars().all(|c| matches!(c, ' ' | '\n' | '\r')) => ("", body),
        Some(found) => found,
    })
}

/// frontmatter.ts `parseNote`'s fences: the YAML between a `---` line (LF or CRLF) and the next
/// `\r?\n---\r?\n`, through the line break before it, and the body after; `None` without both
/// fences (the whole text is then the body).
pub(crate) fn fences(text: &str) -> Option<(&str, &str)> {
    let open = if text.starts_with("---\n") {
        4
    } else if text.starts_with("---\r\n") {
        5
    } else {
        return None;
    };
    // /\r?\n---\r?\n/ from the opening fence's end of line on: the first \n it can start at.
    let rest = &text[3..];
    let (at, close) = rest.match_indices('\n').find_map(|(at, _)| {
        let after = rest[at + 1..].strip_prefix("---")?;
        let close = if after.starts_with('\n') {
            1
        } else if after.starts_with("\r\n") {
            2
        } else {
            return None;
        };
        Some((at, close))
    })?;
    Some((
        &text[open..(3 + at + 1).max(open)],
        &text[3 + at + 4 + close..],
    ))
}

/// `parseNote` with CRLF fences too, as reader.ts `noteOf` reads a note: the frontmatter (any
/// YAML value, `{}` for none, null or YAML that throws) and the body. `None` for YAML shared/formats/yaml.rs
/// leaves to the original.
pub fn parse_note(text: &str) -> Option<(Value, &str)> {
    let Some((yaml, body)) = fences(text) else {
        return Some((json!({}), text));
    };
    if yaml.chars().all(|c| matches!(c, ' ' | '\n' | '\r')) {
        return Some((json!({}), body));
    }
    // noteOf: YAML that throws makes the whole note its body.
    match crate::shared::formats::yaml::caught(yaml) {
        Ok(Value::Null) => Some((json!({}), body)),
        Ok(value) => Some((crate::shared::formats::js_json::as_js(&value), body)),
        Err(_) => Some((json!({}), text)),
    }
}

/// `frontmatterOf`'s `project:` when a non-empty string: `Some(None)` without one, `None` for a
/// note the original reads.
pub(crate) fn project_of(text: &str) -> Option<Option<String>> {
    Some(project_in(&parse_note(text)?.0))
}

pub(super) fn project_in(frontmatter: &Value) -> Option<String> {
    let project = frontmatter.get("project").and_then(Value::as_str);
    project.filter(|p| !p.is_empty()).map(String::from)
}
