//! removals/content-patterns.ts: clutter recognised by its text and place, not its markup.

use html_markdown::dom::Dom;

use crate::constants::sel;
use crate::utils::{count_words, js_len, prev_element, re, test, trimmed_text};

/// `CONTENT_DATE_PATTERN`.
pub fn content_date(text: &str) -> bool {
    test(
        re!(
            r"(?:(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\s+\d{1,2}|\d{1,2}(?:st|nd|rd|th)?\s+(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*|\d{4}[-/]\d{1,2}[-/]\d{1,2})",
            "i"
        ),
        text,
    )
}

/// `removeEyebrowLabel`: a short label just before the first heading.
pub fn remove_eyebrow_label(d: &mut Dom, main: usize) {
    let Some(heading) = sel!("h1")
        .first(d, main)
        .or_else(|| sel!("h2").first(d, main))
    else {
        return;
    };
    let mut current = heading;
    while let Some(p) = d.parent(current).filter(|&p| p != main && d.is_element(p)) {
        if prev_element(d, current).is_some() {
            break;
        }
        current = p;
    }
    let Some(prev) = prev_element(d, current) else {
        return;
    };
    let text = trimmed_text(d, prev);
    let words = count_words(&text);
    if !(1..=6).contains(&words)
        || js_len(&text) > 40
        || test(re!(r"[.!?]"), &text)
        || content_date(&text)
    {
        return;
    }
    let block = sel!(
        "img, picture, video, iframe, figure, table, pre, code, time, [datetime], h1, h2, h3, h4, h5, h6, ul, ol, blockquote"
    );
    if block.first(d, prev).is_some() {
        return;
    }
    d.remove(prev);
}
