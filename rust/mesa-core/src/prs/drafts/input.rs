//! The draft a command asks for: its words and place, checked before any provider is asked.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::drafts::place::place;

/// DRAFT_BAR: the least score a ranked finding needs to become a draft.
pub const DRAFT_BAR: f64 = 7.0;

/// A draft to leave (reader.ts `DraftInput`).
#[derive(Default)]
pub struct DraftInput<'a> {
    pub text: &'a str,
    pub path: Option<&'a str>,
    /// The line, or the last one of a range.
    pub line: Option<f64>,
    /// The first line of a range.
    pub from: Option<f64>,
    /// Whether the lines are of the old version.
    pub old: bool,
    pub reply_to: Option<&'a str>,
}

impl<'a> DraftInput<'a> {
    /// The draft `d` left again with `text`; a reply sits where its thread does.
    pub(crate) fn again(d: &'a Value, text: &'a str, reply_to: Option<&'a str>) -> Self {
        let place = if reply_to.is_some() { &Value::Null } else { d };
        Self {
            text,
            path: place["path"].as_str(),
            line: place["line"].as_f64(),
            from: place["from"].as_f64(),
            old: place["side"] == "old",
            reply_to,
        }
    }

    pub(crate) fn side(&self) -> &'static str {
        if self.old { "old" } else { "new" }
    }

    /// Where it goes, as people read it.
    pub(crate) fn place(&self) -> String {
        place(
            &json!({"path": self.path, "line": self.line, "from": self.from, "side": self.side()}),
        )
    }
}

/// A flag that is a whole number, none without one.
pub(crate) fn whole(call: &Call, flag: &str) -> Result<Option<f64>, Failure> {
    let Some(v) = call.values.value(flag).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    match crate::cli::checks::whole_number(v) {
        true => Ok(Some(crate::prs::reach::number(v))),
        false => Err(Failure::usage(format!(
            "--{flag} must be a whole number, not {v}"
        ))),
    }
}

/// `text` at the place the call's flags name.
pub(crate) fn placed<'a>(call: &'a Call, text: &'a str) -> Result<DraftInput<'a>, Failure> {
    let (line, from) = (whole(call, "line")?, whole(call, "from")?);
    let side = call.values.value("side").unwrap_or_default();
    if !["", "new", "old"].contains(&side) {
        return Err(Failure::usage(format!(
            "--side must be new or old, not {side}"
        )));
    }
    Ok(DraftInput {
        text,
        path: call.values.value("path").filter(|p| !p.is_empty()),
        line,
        from,
        old: side == "old",
        reply_to: call.values.value("reply-to").filter(|r| !r.is_empty()),
    })
}

/// service.ts `draft`'s checks on the draft itself, before any provider call.
pub(crate) fn check(input: &DraftInput, score: Option<f64>) -> Result<(), Failure> {
    let usage = |m: &str| Err(Failure::new("usage", m));
    if crate::shared::formats::schema::js_trim(input.text).is_empty() {
        return usage("a draft needs --text");
    }
    if score.is_some_and(|s| !(1.0..=10.0).contains(&s)) {
        return usage("--score must be a whole number from 1 to 10");
    }
    if input.reply_to.is_some() && (input.path.is_some() || input.line.is_some()) {
        return usage("a reply sits in its thread: pass --reply-to or --path and --line");
    }
    if input.path.is_some() != input.line.is_some() {
        return usage("an inline draft needs both --path and --line");
    }
    if input.line.is_some_and(|l| l < 1.0) {
        return usage("--line must be a positive whole number");
    }
    if input.line.is_none() && (input.from.is_some() || input.old) {
        return usage("--from and --side go with --path and --line");
    }
    if input.from.is_some_and(|f| f < 1.0) {
        return usage("--from must be a positive whole number");
    }
    if input.from >= input.line && input.from.is_some() {
        return usage("--from is the first line of a range: pass one before --line");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_is_checked_before_any_call() {
        let input = |text, path, line, reply_to| DraftInput {
            text,
            path,
            line,
            reply_to,
            ..Default::default()
        };
        let says = |i: DraftInput| check(&i, None).err().map(|f| f.message);
        assert_eq!(
            says(input(" ", None, None, None)).as_deref(),
            Some("a draft needs --text")
        );
        assert!(
            says(input("x", Some("a"), Some(1.0), Some("t")))
                .is_some_and(|m| m.starts_with("a reply sits"))
        );
        assert!(
            says(input("x", Some("a"), None, None))
                .is_some_and(|m| m.starts_with("an inline draft"))
        );
        assert_eq!(
            says(input("x", Some("a"), Some(0.0), None)).as_deref(),
            Some("--line must be a positive whole number")
        );
        assert!(says(input("x", None, None, Some("t"))).is_none());
    }
}
