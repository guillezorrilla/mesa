//! What a company note is: which files of a library are notes, and what one must be before a library holds it.

/// What a company note's path starts with where the person's own are found too.
pub const PREFIX: &str = "org:";
const BYTES: usize = 512 * 1024;
const FIELDS_BYTES: usize = 8 * 1024;

/// The library's path of the note `name`.
pub fn path(name: &str) -> String {
    format!("vault/{name}")
}

/// The path in the company's vault of the note whose file `path` is. What Obsidian keeps there is none.
pub fn name(path: &str) -> Option<&str> {
    let name = path.strip_prefix("vault/")?;
    let hidden = name.split('/').any(|part| part.starts_with('.'));
    (name.ends_with(".md") && !hidden).then_some(name)
}

/// Why `text` cannot be a note of a library.
pub fn refusal(text: &str) -> Option<&'static str> {
    if text.len() > BYTES {
        return Some("is larger than 512 KB");
    }
    // Every search reads them, so none may take long to read.
    let fields = crate::vault::reading::note::fences(text).map_or("", |(yaml, _)| yaml);
    let nested = fields.chars().filter(|c| "[{*".contains(*c)).count() > 200;
    let deep = |line: &str| line.len() - line.trim_start_matches([' ', '-', '?', '\t']).len() > 100;
    if fields.len() > FIELDS_BYTES || nested || fields.lines().any(deep) {
        return Some("has properties that are too large or too deep");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_markdown_in_the_vault_folder_is_a_note() {
        assert_eq!(name("vault/wiki/marée.md"), Some("wiki/marée.md"));
        for other in [
            "vault/.obsidian/notes.md",
            "vault/wiki/.hidden.md",
            "vault/wiki/chart.png",
            "vault",
            "docs/vault/a.md",
            "skills/tide/SKILL.md",
        ] {
            assert_eq!(name(other), None, "{other}");
        }
    }

    #[test]
    fn a_note_that_would_stop_a_search_is_refused() {
        assert_eq!(refusal("---\ntags: [a, b]\n---\n# Tides\n"), None);
        assert!(refusal(&"a".repeat(BYTES + 1)).is_some());
        for bad in ["[".repeat(5000), "- ".repeat(3000), "a: b\n".repeat(5000)] {
            assert!(refusal(&format!("---\nx: 1\n{bad}\n---\nbody\n")).is_some());
        }
    }
}
