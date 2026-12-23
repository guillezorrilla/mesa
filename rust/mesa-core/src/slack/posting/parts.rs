//! An answer cut into the messages Slack shows whole.

use crate::slack::posting::escape::escaped;

/// The most characters of one message: Slack's own advice, its escapes counted.
pub(crate) const LONGEST: usize = 4000;
/// Room for the number of a part, `(12/34) `.
const NUMBER: usize = 12;

/// `text` ready to post, whole, or in numbered parts cut at paragraph ends where it can be.
pub(crate) fn parts(text: &str) -> Vec<String> {
    let whole = escaped(text.trim());
    if whole.chars().count() <= LONGEST {
        return vec![whole];
    }
    let mut parts: Vec<String> = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let cut = cut(rest);
        let part = rest[..cut].trim_end();
        // Slack takes no empty message.
        if !part.is_empty() {
            parts.push(escaped(part));
        }
        rest = rest[cut..].trim_start_matches('\n');
    }
    let of = parts.len();
    let numbered = parts.iter().enumerate();
    numbered
        .map(|(i, part)| format!("({}/{of}) {part}", i + 1))
        .collect()
}

/// Where the first part of `text` ends: after the last paragraph that fits, else the last line, else
/// the last word, else where it is full.
fn cut(text: &str) -> usize {
    let mut room = LONGEST - NUMBER;
    let mut full = text.len();
    for (at, c) in text.char_indices() {
        let takes = match c {
            '&' => 5,
            '<' | '>' => 4,
            _ => 1,
        };
        if takes > room {
            full = at;
            break;
        }
        room -= takes;
    }
    if full == text.len() {
        return full;
    }
    let end = |mark: &str| text[..full].rfind(mark).filter(|at| *at > 0);
    end("\n\n")
        .or_else(|| end("\n"))
        .or_else(|| end(" ").map(|at| at + 1))
        .unwrap_or(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_answer_is_cut_at_its_paragraphs_and_loses_nothing() {
        let paragraph = |c: &str| c.repeat(2900);
        let text = [paragraph("a"), paragraph("b"), paragraph("&")].join("\n\n");
        let parts = parts(&text);
        assert!(
            parts.iter().all(|p| p.chars().count() <= LONGEST),
            "{parts:?}"
        );
        assert!(parts[0].starts_with("(1/6) aaa") && parts[1].starts_with("(2/6) bbb"));
        let said: String = parts.iter().map(|p| &p[6..]).collect();
        assert_eq!(said.matches("&amp;").count(), 2900);
        assert_eq!(said.matches(['a', 'b']).count(), 2900 * 3);
        assert_eq!(super::parts("  <!channel> hi "), ["&lt;!channel&gt; hi"]);
        let words = super::parts(&"tide ".repeat(1000));
        assert!(words.len() == 2 && words[0].ends_with("tide"), "{words:?}");
        assert_eq!(super::parts(&"é".repeat(4001)).len(), 2);
        let blank = super::parts(&format!("{}\n\n  \n\n{0}", "a".repeat(3986)));
        assert!(
            blank.len() == 2 && blank[1].starts_with("(2/2) "),
            "{blank:?}"
        );
    }
}
