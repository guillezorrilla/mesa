//! The argument checks a command's `run` makes before it calls core, each refused as the CLI's
//! command throws it: a usage error, with nothing read or written first.

use std::process::ExitCode;

use crate::dispatch::Call;
use crate::output::usage_error;

/// The usage error `call` gets before anything else runs, or `None` when its checks pass.
pub fn refuse(call: &Call) -> Option<ExitCode> {
    let given = |flag: &str| call.values.given(flag);
    // JS truthiness of an optional argument: absent or empty is false.
    let truthy = |arg: &str| call.one(arg).is_some_and(|v| !v.is_empty());
    let message: String = match call.name.as_str() {
        "notifications clear" | "notifications read" if given("all") == truthy("id") => {
            "give one inbox item id or --all".into()
        }
        "progress" if given("clear") == call.one("text").is_some() => {
            "pass either the text or --clear".into()
        }
        "rename" if given("auto") == call.one("name").is_some() => {
            "pass either a name or --auto".into()
        }
        "resume" if given("all") == truthy("session") => "name a session, or pass --all".into(),
        "resume" if given("interrupted") && !given("all") => "--interrupted needs --all".into(),
        "projects set" if given("unset") == call.one("value").is_some() => {
            "give a value, or --unset to remove the override".into()
        }
        "tickets fields set" if !call.rest("ids").is_empty() == given("clear") => {
            "name the fields by id, or pass --clear".into()
        }
        "tickets prompt" if truthy("name") == given("clear") => {
            "name a saved prompt, or pass --clear".into()
        }
        "logs counts" if !given("project") => {
            "name the metric's GCP project: --project <id>".into()
        }
        "vault context" | "vault goals" if truthy("project") == given("general") => {
            "pass a project or --general, not both".into()
        }
        "worktrees apply" | "worktrees preview" => {
            let action = call.values.value("action")?;
            if ["remove", "recycle", "trash", "cleanup"].contains(&action) {
                return None;
            }
            "action must be remove, recycle, trash, or cleanup".into()
        }
        "decisions advise" => {
            let site = call.one("site")?;
            if site == "next-step" || site == "evidence" {
                return None;
            }
            format!("advise next-step or evidence, not {site}")
        }
        "sessions view" => {
            let view = call.one("view")?;
            if view == "terminal" || view == "structured" {
                return None;
            }
            "view must be terminal or structured".into()
        }
        "skills set" => {
            let enabled = call.values.value("enabled")?;
            if enabled == "true" || enabled == "false" {
                return None;
            }
            "--enabled must be true or false".into()
        }
        "review notes add" => {
            let digits = |v: &str| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit());
            let line = call.values.value("line")?;
            let end = call.values.value("end");
            if !digits(line) {
                "--line must be a whole number".into()
            } else if end.is_some_and(|e| !digits(e)) {
                "--end must be a whole number".into()
            } else {
                return None;
            }
        }
        "resize" => [("cols", call.one("cols")?), ("rows", call.one("rows")?)]
            .into_iter()
            .find(|(_, v)| !whole_number(v))
            .map(|(name, v)| format!("{name} must be a whole number, not {v}"))?,
        "prs diff" => {
            let number = call.one("number")?;
            if whole_number(number) {
                return None;
            }
            format!("number must be a whole number, not {number}")
        }
        _ => return None,
    };
    Some(usage_error(call.json, &message))
}

/// `wholeNumber` in the CLI's input/flags.ts: digits once trimmed, and a safe integer.
fn whole_number(value: &str) -> bool {
    let t = crate::schema::js_trim(value);
    !t.is_empty()
        && t.bytes().all(|b| b.is_ascii_digit())
        && t.parse::<f64>().is_ok_and(|n| n <= 9_007_199_254_740_991.0)
}

#[cfg(test)]
mod tests {
    use super::whole_number;

    #[test]
    fn whole_numbers_are_trimmed_digits_within_the_safe_range() {
        assert!(whole_number(" 120 "));
        assert!(whole_number("007"));
        assert!(whole_number("9007199254740991"));
        assert!(!whole_number("9007199254740992"));
        assert!(!whole_number("x"));
        assert!(!whole_number("-1"));
        assert!(!whole_number("1.5"));
        assert!(!whole_number(""));
    }
}
