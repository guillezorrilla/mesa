//! JS string indexing in Rust.
//!
//! JS strings are indexed in UTF-16 code units; Rust `str` in UTF-8 bytes. A port that returns
//! or consumes offsets must use these helpers, or non-ASCII text gets wrong results silently.

#![forbid(unsafe_code)]

/// The UTF-16 code units of `s`, as JS sees the string.
pub fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The string `units[start..end]` decodes to. Unlike JS `slice`, a cut surrogate pair becomes
/// U+FFFD. Use `slice_units` to keep the original code units.
pub fn slice(units: &[u16], start: usize, end: usize) -> String {
    String::from_utf16_lossy(slice_units(units, start, end))
}

/// JS `slice` on code units, exactly: `units[start..end]`, clamped to the string, a lone
/// surrogate kept.
pub fn slice_units(units: &[u16], start: usize, end: usize) -> &[u16] {
    let end = end.min(units.len());
    let start = start.min(end);
    &units[start..end]
}

/// JS `haystack.indexOf(needle, from)`, in UTF-16 code units.
pub fn index_of(haystack: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    let from = from.min(haystack.len());
    if needle.is_empty() {
        return Some(from);
    }
    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_js_indexing() {
        let s = units("a👍b");
        assert_eq!(s.len(), 4);
        assert_eq!(index_of(&s, &units("b"), 0), Some(3));
        assert_eq!(slice(&s, 3, 4), "b");
        // A cut surrogate pair: JS keeps the half, `slice_units` too, `slice` cannot.
        assert_eq!(slice_units(&units("😀"), 0, 1), &[0xD83D]);
        assert_eq!(slice(&units("😀"), 0, 1), "\u{FFFD}");
    }
}
