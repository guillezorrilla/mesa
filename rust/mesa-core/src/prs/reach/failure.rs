//! A read that failed: why, and what the provider's CLI said (cli-read.ts `unwrap`).

use serde_json::Value;

use crate::cli::output::Failure;

/// Why a read failed (`failed`, `invalid-data`, `timeout`, `limited`) and what the CLI said.
pub type ReadFailure = (&'static str, Option<String>);

/// `runJson`'s read of one CLI: its stdout as JSON, else `failed` with what it said (execFile's
/// message when it said nothing) or `invalid-data`.
pub fn json_of(ran: crate::shared::process::Ran) -> Result<Value, ReadFailure> {
    match crate::shared::formats::js_json::parse(&stdout_of(ran)?) {
        Some(Some(raw)) => Ok(raw),
        _ => Err(("invalid-data", None)),
    }
}

/// One CLI's stdout as it is, else `failed` with what it said.
pub fn stdout_of(ran: crate::shared::process::Ran) -> Result<String, ReadFailure> {
    if ran.ok {
        Ok(ran.stdout)
    } else {
        Err(("failed", ran.detail().and_then(words)))
    }
}

/// What a CLI `said` of its failure: of JSON, the message in it alone.
fn words(said: &str) -> Option<String> {
    if !said.starts_with(['{', '[']) {
        return Some(said.to_owned());
    }
    let raw = crate::shared::formats::js_json::parse(said)??;
    let message = ["/error/message", "/message", "/errors/0/message"]
        .iter()
        .find_map(|at| raw.pointer(at)?.as_str());
    message.map(str::to_owned)
}

/// The most of what a CLI said that a person is shown.
const MOST: usize = 200;

/// What a CLI said, short enough to show a person: one line, without the codes twg puts under it. None
/// when it said nothing, as execFile then names the whole command.
pub(crate) fn brief(detail: Option<String>) -> Option<String> {
    let said = detail?;
    let lines = said.lines().filter(|line| !line.starts_with("  "));
    let said = lines.collect::<Vec<_>>().join(" ");
    let said = crate::shared::text::untrusted::short(&said, MOST)?;
    (!said.is_empty() && !said.starts_with("Command failed")).then_some(said)
}

/// `unwrap`: a read's value, or its failure naming the CLI and where to fix it. `refused` is what
/// was asked, not the CLI: its detail is the whole message.
pub fn unwrap<T>(cli: &str, read: Result<T, ReadFailure>) -> Result<T, Failure> {
    read.map_err(|(reason, detail)| {
        if reason == "refused" {
            return Failure::usage(detail.unwrap_or_default());
        }
        let detail = brief(detail).map(|d| format!(": {d}"));
        let detail = detail.unwrap_or_default();
        Failure::internal(format!("{cli} {reason}{detail}; see mesa prs setup"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_is_one_short_line_and_never_json() {
        let shown = |said: &str| brief(words(said));
        let said = "Error: Resource not found.\n  Code:        TWG_TOOL\n  HTTP status: 404";
        assert_eq!(shown(said).as_deref(), Some("Error: Resource not found."));
        let json = "{\n  \"ok\": false,\n  \"error\": {\"message\": \"Resource not found.\"}\n}";
        assert_eq!(shown(json).as_deref(), Some("Resource not found."));
        assert_eq!(shown("{\"items\": [], \"partial\": true}"), None);
        // One that was cut on its way.
        assert_eq!(shown("{\"items\": [{\"ok\""), None);
        assert_eq!(shown("Command failed: gh api graphql -f query=query"), None);
        assert_eq!(shown(&"tide ".repeat(100)).map(|s| s.len()), Some(MOST));
    }
}
