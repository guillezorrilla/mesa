//! Where a setup stands: every part answered, looked over, and sent. An answer changed later has to be
//! looked over and sent again, so each is kept with the answers it was of.

use serde_json::{Value, json};

use super::draft::{Draft, Secrets};
use super::hand_over;
use super::parts::Part;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// Whom a setup goes to: whoever looks after the Macs, and everyone.
pub(super) const SENT: [&str; 2] = ["macs", "people"];

/// How one step stands.
fn word(done: bool, open: bool) -> &'static str {
    match (open, done) {
        (false, _) => "locked",
        (_, true) => "done",
        _ => "to-do",
    }
}

/// All the answers, to tell whether one changed.
fn answers(call: &Call, draft: &Draft) -> Value {
    let tree = draft.tree(call, &draft.parts, Secrets::Told).ok();
    json!({"settings": tree, "later": draft.later})
}

pub(super) fn answered(call: &Call, draft: &Draft, part: Part) -> bool {
    match draft.has(part) {
        true => hand_over::done(call, draft, part),
        false => draft.later.contains(&part),
    }
}

fn all_answered(call: &Call, draft: &Draft) -> bool {
    !draft.name.is_empty() && Part::ALL.iter().all(|part| answered(call, draft, *part))
}

pub(super) fn is_checked(call: &Call, draft: &Draft) -> bool {
    all_answered(call, draft) && draft.checked == answers(call, draft)
}

/// Each step in its order, with how it stands.
pub(super) fn all(call: &Call, draft: &Draft) -> Value {
    let named = !draft.name.is_empty();
    let mut steps = vec![json!({"id": "company", "state": word(named, true)})];
    for part in Part::GUIDE {
        let state = match draft.later.contains(&part) {
            true => "not-now",
            false => word(answered(call, draft, part), named),
        };
        steps.push(json!({"id": part.id(), "state": state}));
    }
    let (ready, checked) = (all_answered(call, draft), is_checked(call, draft));
    steps.push(json!({"id": "check", "state": word(checked, ready)}));
    let now = answers(call, draft);
    for to in SENT {
        let done = draft.sent.get(to) == Some(&now);
        steps.push(json!({"id": to, "state": word(checked && done, checked)}));
    }
    Value::Array(steps)
}

/// The answers looked over as they are now.
pub(super) fn check(call: &Call, draft: &mut Draft) -> Result<(), Failure> {
    if let Some(part) = Part::GUIDE.iter().find(|p| !answered(call, draft, **p)) {
        let why = format!(
            "{} has no answer yet: mesa company set {part}, or mesa company later {part}",
            part.title(),
            part = part.id()
        );
        return Err(Failure::usage(why).with(json!({"part": part.id(), "reason": "unanswered"})));
    }
    hand_over::whole(call, draft)?;
    draft.checked = answers(call, draft);
    Ok(())
}

pub(super) fn send(call: &Call, draft: &mut Draft, to: &str) -> Result<(), Failure> {
    let to = to_whom(to)?;
    if !is_checked(call, draft) {
        return Err(unchecked());
    }
    draft.sent.insert(to.into(), answers(call, draft));
    Ok(())
}

pub(super) fn to_whom(to: &str) -> Result<&'static str, Failure> {
    let known = SENT.into_iter().find(|one| *one == to);
    known.ok_or_else(|| Failure::usage(format!("it goes to one of {}", SENT.join(", "))))
}

pub(super) fn unchecked() -> Failure {
    Failure::usage("Look it over first: mesa company preview, then mesa company checked")
        .with(json!({"reason": "unchecked"}))
}
