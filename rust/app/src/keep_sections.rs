//! skills/keep-sections.ts: the blocks between paired `<!-- keep -->` markers a rewrite of a vault
//! note leaves alone, kept as `keepSections` and `restoreKept` keep them.

use crate::output::Failure;

/// KEEP_MARKER.
pub const KEEP_MARKER: &str = "<!-- keep -->";

/// The byte offsets of every `/<!--\s*\/?keep\b/g` match in `text`.
fn markers(text: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("<!--").map(|i| i + from) {
        let rest = text[at + 4..].trim_start_matches(crate::schema::is_js_space);
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        let word = rest.strip_prefix("keep");
        if word.is_some_and(|w| !w.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')) {
            found.push(at);
            from = text.len() - word.unwrap_or_default().len();
        } else {
            from = at + 1;
        }
    }
    found
}

/// Whether `text` holds any keep marker (`ANY_MARKER.test`).
pub fn any_marker(text: &str) -> bool {
    !markers(text).is_empty()
}

/// `keptBlocks`: the paired blocks of `text`, markers included; invalid_config naming `path`.
pub fn kept_blocks(text: &str, path: &str) -> Result<Vec<String>, Failure> {
    let at = markers(text);
    if at.iter().any(|i| !text[*i..].starts_with(KEEP_MARKER)) {
        let message = format!("{path} has an invalid keep marker; use {KEEP_MARKER}");
        return Err(Failure::new("invalid_config", message));
    }
    if !at.len().is_multiple_of(2) {
        let message = format!("{path} has an unmatched {KEEP_MARKER} marker");
        return Err(Failure::new("invalid_config", message));
    }
    Ok(at
        .chunks(2)
        .map(|pair| text[pair[0]..pair[1] + KEEP_MARKER.len()].to_string())
        .collect())
}

/// `keepSections`: `generated` trimmed, then every paired block of `previous`, in order.
pub fn keep_sections(generated: &str, previous: &str, path: &str) -> Result<String, Failure> {
    let blocks = kept_blocks(previous, path)?;
    if any_marker(generated) {
        return Err(Failure::new(
            "invalid_config",
            "agent output contains a keep marker",
        ));
    }
    let mut parts = vec![crate::schema::js_trim(generated).to_string()];
    parts.extend(blocks);
    Ok(format!("{}\n", parts.join("\n\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_blocks_as_core_does() {
        let previous = "old\n<!-- keep -->\nmine\n<!-- keep -->\nend";
        assert_eq!(
            keep_sections(" new ", previous, "p").unwrap(),
            "new\n\n<!-- keep -->\nmine\n<!-- keep -->\n"
        );
        assert!(keep_sections("x <!--/keep", "", "p").is_err());
        assert!(kept_blocks("<!-- keeper --> <!--keep", "p").is_err());
        assert_eq!(kept_blocks("<!-- keeper -->", "p").unwrap().len(), 0);
    }
}
