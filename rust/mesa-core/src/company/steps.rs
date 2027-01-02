//! Where a setup stands: every part answered, looked over, and sent. An answer changed later has to be
//! looked over and sent again, so each is kept with the answers it was of.

use serde_json::{Value, json};

use super::draft::{Draft, Secrets};
use super::hand_over;
use super::parts::Part;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::text::listed::listed;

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

/// What is left once the file of these answers was made; none before that.
pub(super) fn after_file(call: &Call, draft: &Draft) -> Option<String> {
    let now = answers(call, draft);
    if draft.made != now {
        return None;
    }
    if let Some(part) = Part::GUIDE.iter().find(|p| !answered(call, draft, **p)) {
        let id = part.id();
        return Some(format!(
            "The file is made. Next: mesa company set {id}, or mesa company later {id}"
        ));
    }
    if !is_checked(call, draft) {
        return Some(
            "The file is made. Next: mesa company checked, once you looked it over".into(),
        );
    }
    let left = SENT.iter().find(|to| draft.sent.get(**to) != Some(&now));
    Some(left.map_or("It is all set up.".into(), |to| {
        format!("The file is made. Next: mesa company message {to}, then mesa company sent {to}")
    }))
}

/// All the answers, to tell whether one changed.
pub(super) fn answers(call: &Call, draft: &Draft) -> Value {
    let mut tree = draft.tree(call, &draft.parts, Secrets::Told).ok();
    // What device management fills in follows the product, which is picked after the look.
    let org = tree.as_mut().and_then(|tree| tree["org"].as_object_mut());
    org.map(|org| org.shift_remove("person"));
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

/// The answer of a part in a few words.
fn said(draft: &Draft, part: Part) -> Option<String> {
    let answers = draft.of(part);
    let text = |key: &str| answers.get(key).and_then(Value::as_str);
    Some(match part {
        Part::Rules => {
            let agents = match answers.get("agents.allowed").and_then(Value::as_array) {
                None => "All agents".to_owned(),
                Some(agents) => {
                    let agents = agents.iter().filter_map(Value::as_str);
                    let names: Vec<&str> = agents.map(crate::agents::command::label).collect();
                    listed(&names)
                }
            };
            let asks = match super::parts::asks(|key| draft.settings.get(key)) {
                true => "they ask first",
                false => "they may act alone",
            };
            format!("{agents}, {asks}")
        }
        Part::Library => library(draft)?.repository(),
        Part::Sharing => match (answers.get("sharing.enabled"), text("sharing.audience")) {
            (Some(Value::Bool(false)), _) => "Off".into(),
            (_, Some(_)) => "Only your people".into(),
            _ => "Anyone with the link".into(),
        },
        Part::SignIn => match text("signIn.provider")? {
            "google" => "Google".into(),
            "microsoft" => "Microsoft".into(),
            _ => "Your own provider".into(),
        },
        Part::Record => "On".into(),
        Part::Server if !draft.has(part) => "Mesa's".into(),
        Part::Server => text("broker.url")?.trim_start_matches("https://").into(),
    })
}

/// Where the library of the setup is.
pub(super) fn library(draft: &Draft) -> Option<crate::library::host::Place> {
    let link = draft.settings.get("library.invitation")?.as_str()?;
    let invitation = crate::library::setup::invitation::Invitation::read(link).ok()?;
    crate::library::host::place(&invitation.url).ok()
}

/// Each step in its order, with how it stands and what was answered.
pub(super) fn all(call: &Call, draft: &Draft) -> Value {
    let named = !draft.name.is_empty();
    let step = |id: &str, title: &str, state: &str, answer: Option<String>| {
        let answer = answer.filter(|_| state == "done");
        json!({"id": id, "title": title, "state": state, "answer": answer})
    };
    let name = Some(draft.name.clone());
    let mut steps = vec![step("company", "Your company", word(named, true), name)];
    for part in Part::GUIDE {
        let state = match draft.later.contains(&part) {
            // Mesa's server is an answer, and nothing is left out by it.
            true if part != Part::Server => "not-now",
            _ => word(answered(call, draft, part), named),
        };
        steps.push(step(part.id(), part.title(), state, said(draft, part)));
    }
    let (ready, checked) = (all_answered(call, draft), is_checked(call, draft));
    let looked = Some("Checked".to_owned());
    steps.push(step("check", "Look it over", word(checked, ready), looked));
    let now = answers(call, draft);
    let titles = ["Turn it on for your Macs", "Invite your people"];
    for (to, title) in SENT.into_iter().zip(titles) {
        let done = draft.sent.get(to) == Some(&now);
        let sent = match to == "macs" && !super::message::locks(draft) {
            true => "Not needed",
            false => "Message copied",
        };
        steps.push(step(
            to,
            title,
            word(checked && done, checked),
            Some(sent.into()),
        ));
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
