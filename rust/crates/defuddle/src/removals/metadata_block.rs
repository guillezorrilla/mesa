//! removals/metadata-block.ts `removeMetadataBlock`: a dated block just after the content's h1.

use html_markdown::dom::Dom;

use crate::constants::sel;
use crate::utils::{js_len, next_element, re, test, trimmed_text};

pub fn remove_metadata_block(d: &mut Dom, main: usize) {
    let date = re!(
        r"\b(?:(?:Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|Jun(?:e)?|Jul(?:y)?|Aug(?:ust)?|Sep(?:t(?:ember)?)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)\s+\d{1,2}[\s,]+\d{4}|\d{1,2}(?:st|nd|rd|th)?\s+(?:Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|Jun(?:e)?|Jul(?:y)?|Aug(?:ust)?|Sep(?:t(?:ember)?)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)\s+\d{4}|\d{4}[-/]\d{1,2}[-/]\d{1,2})\b",
        "i"
    );
    let Some(h1) = sel!("h1").first(d, main) else {
        return;
    };
    let mut sibling = next_element(d, h1);
    for _ in 0..3 {
        let Some(s) = sibling else { break };
        let next = next_element(d, s);
        let text = trimmed_text(d, s);
        let n = js_len(&text);
        if n > 0 && n < 300 {
            let has_date = test(date, &text)
                || sel!("p, time")
                    .all(d, s)
                    .iter()
                    .any(|&e| test(date, &trimmed_text(d, e)));
            if has_date {
                d.remove(s);
                break;
            }
        }
        sibling = next;
    }
}
