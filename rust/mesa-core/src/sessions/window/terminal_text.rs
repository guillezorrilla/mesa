//! sessions/window/terminal-text.ts: a pane's output as plain text.

/// terminal-text.ts `plainText`: ECMA-48 escape sequences dropped, a carriage return (and the
/// newline after it) one line break, and the control characters but tab and newline dropped.
pub fn plain_text(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut kept = String::with_capacity(raw.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\u{1b}'
            && let Some(end) = sequence(&chars, i)
        {
            i = end;
            continue;
        }
        kept.push(chars[i]);
        i += 1;
    }
    kept.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !matches!(*c, '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}'))
        .collect()
}

/// Where SEQUENCE's match at `at` (an escape) ends: a CSI, then a string sequence up to its
/// terminator, then a short escape; none when no alternative matches.
fn sequence(c: &[char], at: usize) -> Option<usize> {
    let within = |i: usize, lo: char, hi: char| c.get(i).is_some_and(|x| (lo..=hi).contains(x));
    let run = |mut i: usize, lo: char, hi: char| {
        while within(i, lo, hi) {
            i += 1;
        }
        i
    };
    if c.get(at + 1) == Some(&'[') {
        let i = run(run(at + 2, '0', '?'), ' ', '/');
        if within(i, '@', '~') {
            return Some(i + 1);
        }
    }
    if c.get(at + 1).is_some_and(|x| "]PX^_".contains(*x)) {
        let mut i = at + 2;
        while c
            .get(i)
            .is_some_and(|x| !matches!(*x, '\u{7}' | '\u{1b}' | '\n'))
        {
            i += 1;
        }
        return Some(match (c.get(i), c.get(i + 1)) {
            (Some('\u{7}'), _) => i + 1,
            (Some('\u{1b}'), Some('\\')) => i + 2,
            _ => i,
        });
    }
    let i = run(at + 1, ' ', '/');
    within(i, '0', '~').then_some(i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_drops_sequences_as_core_does() {
        let raw = "\u{1b}[1;31mred\u{1b}[0m x\r\ny\rz\u{1b}]0;title\u{7}t\u{1b}(Bq\u{1b}[?zw\u{1b}Pdcs\u{1b}\\e\u{1}";
        assert_eq!(plain_text(raw), "red x\ny\nztqwe");
    }
}
