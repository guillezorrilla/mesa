//! lib/slug.ts: the one slug spelling (`slugify`), cut to a length (`truncatedSlug`), and as
//! words for a name (`wordSlug`).

/// `slugify`: lowercase, each run of other characters one dash, none at either end.
pub fn slugify(text: &str) -> String {
    let mut slug = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.ends_with('-') || slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.strip_prefix('-').unwrap_or(&slug);
    slug.strip_suffix('-').unwrap_or(slug).to_string()
}

/// `truncatedSlug`: the slug cut to `max` characters, without a dash at its end.
pub fn truncated(text: &str, max: usize) -> String {
    let slug = slugify(text);
    let cut = &slug[..slug.len().min(max)];
    cut.strip_suffix('-').unwrap_or(cut).to_string()
}

/// `wordSlug`: accents folded to their letters (NFKD, then every `\p{M}` dropped), its slug cut
/// at a word within `max`, or within its one word when that alone is longer.
pub fn word_slug(text: &str, max: usize) -> Option<String> {
    use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};
    let marks = icu_properties::CodePointMapData::<GeneralCategory>::new();
    let folded: String = icu_normalizer::DecomposingNormalizerBorrowed::new_nfkd()
        .normalize(text)
        .chars()
        .filter(|c| !GeneralCategoryGroup::Mark.contains(marks.get(*c)))
        .collect();
    let slug = slugify(&folded);
    if slug.len() <= max {
        return Some(slug);
    }
    let at = slug[..=max].rfind('-').filter(|at| *at > 0).unwrap_or(max);
    Some(slug[..at].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_as_lib_slug_does() {
        assert_eq!(slugify("  Tide -- table (Draft) "), "tide-table-draft");
        assert_eq!(word_slug(&"word ".repeat(30), 80).unwrap().len(), 79);
        assert_eq!(truncated("ab-cd", 3), "ab");
        assert_eq!(
            word_slug("Caf\u{e9} \u{130}stanbul \u{fb01}", 30).unwrap(),
            "cafe-istanbul-fi"
        );
    }

    /// The fuzz twin: `SLUG_TWIN=<cases.jsonl>`, each `[text, max, core's wordSlug]`.
    #[test]
    #[ignore]
    fn twin_against_core() {
        let path = std::env::var("SLUG_TWIN").unwrap();
        let (mut ok, mut bad) = (0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (text, max, slug): (String, usize, String) = serde_json::from_str(line).unwrap();
            if word_slug(&text, max).as_deref() == Some(slug.as_str()) {
                ok += 1;
            } else {
                bad.push(format!(
                    "{text:?} {max}: rust {:?} core {slug:?}",
                    word_slug(&text, max)
                ));
            }
        }
        eprintln!("{}", serde_json::json!({"ok": ok, "bad": bad.len()}));
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(20)]);
    }
}
