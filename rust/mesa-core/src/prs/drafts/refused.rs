//! A provider's refusal of a draft, in words that say what to do.

use crate::prs::drafts::input::DraftInput;
use crate::prs::reach::failure::{ReadFailure, brief};

/// Whether a CLI's failure is about the place: the provider judged the request, or names it. A
/// sign-in or network failure is not, nor is a run that said nothing (its text is the command).
/// shortcut: read from the words, as neither CLI gives a code; add a word when one is missed.
fn about_place(detail: &str) -> bool {
    const WORDS: [&str; 9] = [
        "line", "lines", "path", "diff", "inline", "hunk", "position", "400", "422",
    ];
    !detail.starts_with("Command failed")
        && detail
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| WORDS.contains(&word))
}

/// A provider's refusal of the place an inline draft names, said as one; another failure as it is.
pub(crate) fn not_taken(
    provider: &str,
    input: &DraftInput,
    (reason, detail): ReadFailure,
) -> ReadFailure {
    let judged = match reason {
        "refused" => true,
        "failed" => detail.as_deref().is_some_and(about_place),
        _ => false,
    };
    if input.path.is_none() || !judged {
        return (reason, detail);
    }
    let place = input.place();
    let why = detail.and_then(|d| brief(&d)).map(|d| format!(": {d}"));
    let why = why.unwrap_or_default();
    (
        "refused",
        Some(format!(
            "{provider} did not take a comment on {place}{why}; comment on lines its diff shows"
        )),
    )
}

/// Refused: `id` is posted, another person's, or of another pull request.
pub(crate) fn not_mine(id: &str, number: f64) -> ReadFailure {
    let n = crate::shared::formats::js_json::number_text(number);
    let message = format!("{id} is not a pending draft of yours on #{n}");
    ("refused", Some(message))
}
