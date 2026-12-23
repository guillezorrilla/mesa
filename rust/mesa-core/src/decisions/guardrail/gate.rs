//! The guardrail in front of an external action (decisions/guardrail.ts `passGuardrail`, through
//! faro.ts `guardrail.gate` with a recorder): it goes on when allowed, past an ask with `--yes` or
//! a person's yes at the terminal, and past a block or an ask with `--force`; otherwise it is
//! guardrail_blocked. A stop or an override goes to the Decision log (decisions/log.ts `append`),
//! and the Decision to the action's receipt (receipts/write.rs `decision_entries`).

use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

use serde_json::{Map, json};

use crate::cli::dispatch::Call;
use crate::decisions::guardrail::Check;
use crate::shared::text::capitalize::capitalize;

/// What the gate let through, or its refusal.
pub enum Gate {
    /// Through, with the override that let it (`yes`, `confirmed`, `force`), none on an allow.
    Through(Option<&'static str>),
    /// guardrail_blocked, its message (the check is its details).
    Blocked(String),
}

/// `guardrail.gate(action, { yes: true })` with no recorder, as Mesa's own prompt goes: an ask
/// passes as `yes`, a block refuses; nothing goes to the Decision log.
pub fn pass_as_mesa(
    call: &Call,
    action: &str,
    text: &str,
    project: Option<&str>,
) -> Option<(Check, Gate)> {
    let check = crate::decisions::guardrail::check(call, text, project)?;
    let gate = match check.verdict.as_str() {
        "allow" => Gate::Through(None),
        "block" => Gate::Blocked(format!(
            "blocked: {}; pass --force to {action} it anyway",
            check.reason
        )),
        _ => Gate::Through(Some("yes")),
    };
    Some((check, gate))
}

/// `passGuardrail` for `action` on `target` with `text` in `project` (a person `asks`ed at the
/// terminal when one runs this): the check and how it went;
/// `None` when the check is the original's (before anything is written).
pub fn pass(
    call: &Call,
    action: &str,
    target: &str,
    text: &str,
    project: Option<&str>,
    asks: bool,
) -> Option<(Check, Gate)> {
    let (force, yes) = (call.values.given("force"), call.values.given("yes"));
    pass_with(call, action, target, text, project, [force, yes, asks])
}

/// `pass` with the overrides given as `[force, yes, asks]` rather than read from the call's flags,
/// as an automation passes its approval (automations/actions.ts).
pub fn pass_with(
    call: &Call,
    action: &str,
    target: &str,
    text: &str,
    project: Option<&str>,
    [force, yes, asks]: [bool; 3],
) -> Option<(Check, Gate)> {
    let check = crate::decisions::guardrail::check(call, text, project)?;
    if check.verdict == "allow" {
        return Some((check, Gate::Through(None)));
    }
    let reason = check.reason.clone();
    let log = |how: Option<&str>| log(call, action, target, project, &check, how);
    let gate = if force {
        log(Some("force"));
        Gate::Through(Some("force"))
    } else if check.verdict == "block" {
        log(None);
        Gate::Blocked(format!(
            "blocked: {reason}; pass --force to {action} it anyway"
        ))
    } else if yes {
        log(Some("yes"));
        Gate::Through(Some("yes"))
    } else if !asks || call.json || !std::io::stdin().is_terminal() {
        log(None);
        Gate::Blocked(format!(
            "the guardrail asks first: {reason}; pass --yes to {action} it"
        ))
    } else if confirm(&format!(
        "{}. {} it?",
        capitalize(&reason),
        capitalize(action)
    )) {
        log(Some("confirmed"));
        Gate::Through(Some("confirmed"))
    } else {
        log(None);
        Gate::Blocked(format!("declined: {reason}"))
    };
    Some((check, gate))
}

/// confirm.ts `terminalConfirm`: `<question> [y/N] ` on stderr, one line of stdin; y or yes is
/// yes, anything else, or no line, is no.
pub fn confirm(question: &str) -> bool {
    let _ = write!(std::io::stderr(), "{question} [y/N] ");
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .is_ok_and(|n| n > 0)
        && yes(&line)
}

/// The person's yes to `question`, asked after `said`: `--yes` is one. With `--json` or no terminal to ask
/// on it is refused with `needs`, and a no with `none`.
pub fn agreed(
    call: &Call,
    said: &str,
    question: &str,
    needs: &str,
    none: &str,
) -> Result<(), crate::cli::output::Failure> {
    if call.values.given("yes") {
        return Ok(());
    }
    if call.json || !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        return Err(crate::cli::output::Failure::usage(needs));
    }
    if !said.is_empty() {
        eprintln!("{said}\n");
    }
    match confirm(question) {
        true => Ok(()),
        false => Err(crate::cli::output::Failure::usage(none)),
    }
}

/// `/^y(es)?$/i` on the trimmed reply.
fn yes(reply: &str) -> bool {
    let reply = crate::shared::formats::schema::js_trim(reply).to_ascii_lowercase();
    reply == "y" || reply == "yes"
}

/// The Decision log line of a stop or an override (`logged`), best effort.
fn log(
    call: &Call,
    action: &str,
    target: &str,
    project: Option<&str>,
    check: &Check,
    how: Option<&str>,
) {
    let Some(dir) = crate::profile::context::path(call, "decisionLog") else {
        return;
    };
    let mut line = Map::new();
    line.insert("site".into(), json!("guardrail"));
    let session = crate::profile::context::is_session_id(target).then_some(target);
    line.insert("session".into(), json!(session));
    line.insert("project".into(), json!(project));
    line.insert(
        "question".into(),
        json!(format!("Is it safe to {action} this?")),
    );
    line.insert("rules".into(), json!(check.verdict));
    line.insert("answer".into(), json!(check.verdict));
    line.insert("by".into(), json!("rules"));
    let status = if how.is_some() {
        "overridden"
    } else {
        "blocked"
    };
    line.insert("status".into(), json!(status));
    line.insert("changed".into(), json!(true));
    line.insert(
        "probabilities".into(),
        check.decision["answers"][0]["probabilities"].clone(),
    );
    line.insert("reason".into(), json!(check.reason));
    if let Some(how) = how {
        line.insert("override".into(), json!(how));
    }
    crate::decisions::log::append(Path::new(&dir), line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yes_is_y_or_yes_in_any_case() {
        assert!(yes(" Yes\n") && yes("y\n") && !yes("yep\n") && !yes("\n"));
        assert_eq!(
            capitalize("project x has guardrail: strict"),
            "Project x has guardrail: strict"
        );
    }
}
