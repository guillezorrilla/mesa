//! git/recipes.ts's `dataFence`: text fenced as data for a model, its fence longer than any run of
//! backticks inside.

/// `dataFence(kind, text)`.
pub fn data_fence(kind: &str, text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat((longest + 1).max(3));
    let body = if text.is_empty() || text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    };
    format!("{fence}{kind}\n{body}{fence}")
}
