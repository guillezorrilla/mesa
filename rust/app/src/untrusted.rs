//! lib/untrusted-text.ts: text that reaches an agent, as Mesa types it.

/// What `typeable` drops (\p{Cc}, \p{Cf} and the fillers that show as nothing, but newline and
/// tab), as node 26's ICU lists them.
const DROPPED: [(u32, u32); 30] = [
    (0x0, 0x8),
    (0xb, 0x1f),
    (0x7f, 0x9f),
    (0xad, 0xad),
    (0x34f, 0x34f),
    (0x600, 0x605),
    (0x61c, 0x61c),
    (0x6dd, 0x6dd),
    (0x70f, 0x70f),
    (0x890, 0x891),
    (0x8e2, 0x8e2),
    (0x115f, 0x1160),
    (0x17b4, 0x17b5),
    (0x180b, 0x180f),
    (0x200b, 0x200f),
    (0x202a, 0x202e),
    (0x2060, 0x2064),
    (0x2066, 0x206f),
    (0x3164, 0x3164),
    (0xfeff, 0xfeff),
    (0xffa0, 0xffa0),
    (0xfff0, 0xfffb),
    (0x110bd, 0x110bd),
    (0x110cd, 0x110cd),
    (0x13430, 0x1343f),
    (0x1bca0, 0x1bca3),
    (0x1d173, 0x1d17a),
    (0xe0001, 0xe0001),
    (0xe0020, 0xe007f),
    (0xe0100, 0xe01ef),
];

/// `typeable`: a CRLF, lone CR, VT, FF, NEL or line or paragraph separator one newline, then
/// the format and control characters but newline and tab dropped.
pub fn typeable(text: &str) -> String {
    let lines = text.replace("\r\n", "\n").replace(
        ['\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'],
        "\n",
    );
    lines
        .chars()
        .filter(|c| {
            let c = *c as u32;
            c == 0xa || c == 0x9 || !DROPPED.iter().any(|(lo, hi)| (*lo..=*hi).contains(&c))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typeable_keeps_what_an_agent_reads() {
        assert_eq!(
            typeable("a\r\nb\rc\u{2028}d\te\u{1b}[31m\u{200b}f\u{e0100}"),
            "a\nb\nc\nd\te[31mf"
        );
    }
}
