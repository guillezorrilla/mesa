//! The two messages an admin copies: one with the file, for whoever looks after the company's Macs, and one
//! with the link, for everyone.

use serde_json::{Value, json};

use super::draft::Draft;
use super::hand_over;
use super::parts::Part;
use super::products;
use crate::library::invitation::{Invitation, PAGE};
use crate::profile::managed::Managed;

fn macs(draft: &Draft, managed: &Managed) -> String {
    let (product, steps) = products::steps(draft.product.as_deref());
    let to = match product {
        Some(product) => format!("to our Macs with {product}"),
        None => "to the app that manages our Macs".into(),
    };
    let steps = steps.iter().enumerate();
    let steps: Vec<String> = steps
        .map(|(i, step)| format!("{}. {step}", i + 1))
        .collect();
    let secret = match hand_over::secrets(managed) {
        Some(_) => "\n\nThe file holds a key. Keep it private, and delete your copy after.",
        None => "",
    };
    let name = &draft.name;
    format!(
        "Hi! We are setting up Mesa at {name}. Could you add this file {to}?\n\n{}\n\n{}{secret}\n\nTo check, open Mesa on that Mac: Settings, Organization should say {name}.",
        hand_over::file_name(draft),
        steps.join("\n"),
    )
}

fn link(managed: &Managed) -> String {
    let invitation = managed.only("library.invitation").as_str();
    let invitation = invitation.and_then(|link| Invitation::read(link).ok());
    invitation.map_or(PAGE.to_owned(), |invitation| invitation.page())
}

fn people(draft: &Draft, managed: &Managed) -> String {
    let more = match locks(draft) {
        true => format!("It shows you what {} set and what it can see.", draft.name),
        false => "Mesa asks before you join, and you can leave at any time.".into(),
    };
    format!(
        "Hi all! We now use Mesa to run our coding agents. Set it up here:\n\n{}\n\n{more}",
        link(managed)
    )
}

/// Whether the setup is more than a library, which needs no file.
pub(super) fn locks(draft: &Draft) -> bool {
    draft.parts.iter().any(|part| *part != Part::Library)
}

/// Both, as the setup is now; the first only where the Macs need something.
pub(super) fn all(draft: &Draft, managed: &Managed) -> Value {
    json!({
        "macs": locks(draft).then(|| macs(draft, managed)),
        "people": people(draft, managed),
        "link": link(managed),
    })
}
