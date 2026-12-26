//! skills/keep-sections.ts: the vault's keep blocks, `<!-- keep -->` before and after a block a
//! rewrite leaves alone.

use crate::cli::output::Failure;

/// `KEEP_MARKER`.
pub const KEEP_MARKER: &str = "<!-- keep -->";

/// Where each `ANY_MARKER` (`<!--\s*\/?keep\b`) starts in `text`.
fn markers(text: &str) -> Vec<usize> {
    text.match_indices("<!--")
        .filter(|(at, _)| {
            let rest =
                text[at + 4..].trim_start_matches(crate::shared::formats::schema::is_js_space);
            let rest = rest.strip_prefix('/').unwrap_or(rest);
            rest.strip_prefix("keep").is_some_and(|after| {
                !after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            })
        })
        .map(|(at, _)| at)
        .collect()
}

/// `ANY_MARKER.test(text)`: whether `text` holds a keep marker, well formed or not.
pub fn has_marker(text: &str) -> bool {
    !markers(text).is_empty()
}

/// `keptBlocks`: the blocks between paired markers, markers included, in order; a malformed or
/// unmatched marker is invalid_config naming `path`.
pub fn kept_blocks<'a>(text: &'a str, path: &str) -> Result<Vec<&'a str>, Failure> {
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
        .map(|p| &text[p[0]..p[1] + KEEP_MARKER.len()])
        .collect())
}

/// `keepSections`: `generated` trimmed, then every paired block of `previous`, in order.
pub fn keep_sections(generated: &str, previous: &str, path: &str) -> Result<String, Failure> {
    let blocks = kept_blocks(previous, path)?;
    if has_marker(generated) {
        return Err(Failure::new(
            "invalid_config",
            "agent output contains a keep marker",
        ));
    }
    let mut parts = vec![crate::shared::formats::schema::js_trim(generated)];
    parts.extend(blocks);
    Ok(format!("{}\n", parts.join("\n\n")))
}

/// `restoreKept`: `generated` holding exactly the keep blocks of `previous`: one it kept stays
/// where it is, one it dropped or changed goes at the end, one of its own making is taken out.
pub fn restore_kept(generated: &str, previous: &str, path: &str) -> Result<String, Failure> {
    let kept = kept_blocks(previous, path)?;
    let mut text = generated.to_owned();
    for block in kept_blocks(generated, "the agent output")? {
        if !kept.contains(&block) {
            text = squeezed(&text.replacen(block, "", 1));
        }
    }
    let dropped = kept.iter().filter(|b| !text.contains(**b)).copied();
    let parts: Vec<&str> = std::iter::once(crate::shared::formats::schema::js_trim(&text))
        .chain(dropped)
        .collect();
    Ok(format!("{}\n", parts.join("\n\n")))
}

/// `.replace(/\n{3,}/g, '\n\n')`.
fn squeezed(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = 0;
    for c in text.chars() {
        if c == '\n' {
            run += 1;
            if run <= 2 {
                out.push(c);
            }
        } else {
            run = 0;
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_blocks_and_refuses_bad_markers() {
        let text = "a\n<!-- keep -->\nmine\n<!-- keep -->\nb";
        assert_eq!(
            kept_blocks(text, "n.md").unwrap(),
            vec!["<!-- keep -->\nmine\n<!-- keep -->"]
        );
        let bad = kept_blocks("<!--keep-->", "n.md").unwrap_err();
        assert_eq!(
            bad.message,
            "n.md has an invalid keep marker; use <!-- keep -->"
        );
        let odd = kept_blocks("<!-- keep --> x", "n.md").unwrap_err();
        assert_eq!(odd.message, "n.md has an unmatched <!-- keep --> marker");
        assert!(!has_marker("<!-- keeper -->"));
        assert!(has_marker("<!-- /keep"));
    }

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

    #[test]
    fn restores_kept_blocks_and_drops_invented_ones() {
        let previous = "old\n\n<!-- keep -->\nmine\n<!-- keep -->\n";
        let generated = "new\n\n<!-- keep -->\ninvented\n<!-- keep -->\n\n\ntail";
        assert_eq!(
            restore_kept(generated, previous, "n.md").unwrap(),
            "new\n\ntail\n\n<!-- keep -->\nmine\n<!-- keep -->\n"
        );
        let kept = "new\n\n<!-- keep -->\nmine\n<!-- keep -->\n\nend";
        assert_eq!(
            restore_kept(kept, previous, "n.md").unwrap(),
            "new\n\n<!-- keep -->\nmine\n<!-- keep -->\n\nend\n"
        );
    }
}
