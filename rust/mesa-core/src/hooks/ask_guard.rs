//! `hook ask-guard` (logs/ask-guard.ts): one read-only Cloud Logs read through, anything else a
//! block.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};

/// `hook ask-guard`: one read-only Cloud Logs read, or a usage error (exit 2, a block).
pub(crate) fn ask_guard(call: &Call, payload: &str) -> Option<ExitCode> {
    // hookCommand: the Bash command a PreToolUse payload carries; empty when it carries none.
    // A payload JSON cannot hold as read here (a lone surrogate) carries no command: a block.
    let command = match crate::shared::js_json::parse(payload).flatten() {
        Some(v) => v["tool_input"]["command"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        None => String::new(),
    };
    Some(if allowed(&command) {
        say_data(call.json, &json!({"allowed": true}), "")
    } else {
        usage_error(
            call.json,
            "an Ask may run only one mesa logs gcp, errors or counts read, with nothing chained, substituted or redirected",
        )
    })
}

/// `askCommandAllowed`: it starts with a Cloud Logs read, and has no unquoted separator,
/// redirection, substitution or escape, and no substitution in double quotes.
pub(crate) fn allowed(command: &str) -> bool {
    let text = crate::shared::schema::js_trim(command);
    let reads = ["mesa logs gcp", "mesa logs errors", "mesa logs counts"];
    if !reads
        .iter()
        .any(|r| text == *r || text.starts_with(&format!("{r} ")))
    {
        return false;
    }
    let mut quote = None;
    for c in text.chars() {
        match quote {
            Some('\'') => {
                if c == '\'' {
                    quote = None;
                }
            }
            Some(_) => {
                if c == '"' {
                    quote = None;
                } else if matches!(c, '`' | '$' | '\\') {
                    return false;
                }
            }
            None if c == '\'' || c == '"' => quote = Some(c),
            None => {
                if matches!(
                    c,
                    ';' | '&' | '|' | '<' | '>' | '`' | '$' | '(' | ')' | '\n' | '\r' | '\\'
                ) {
                    return false;
                }
            }
        }
    }
    quote.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_guard_lets_through_one_read() {
        assert!(allowed("  mesa logs gcp --since 1h 'a;b'"));
        assert!(allowed("mesa logs errors"));
        assert!(!allowed("mesa logs gcpx"));
        assert!(!allowed("mesa logs gcp; rm -rf x"));
        assert!(!allowed("mesa logs gcp \"$(x)\""));
        assert!(!allowed("mesa logs gcp 'open"));
    }
}
