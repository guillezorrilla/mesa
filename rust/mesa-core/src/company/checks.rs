//! Whether what a step was told is true: the storage takes a file, a sign-in comes back, the record's place
//! takes a line, the library can be read. What Mesa cannot find out from here the docs say.

use serde_json::{Value, json};

use super::draft::{Draft, Secrets};
use super::parts::Part;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::setup::invitation::Invitation;
use crate::library::setup::join::{By, enter};
use crate::shared::text::listed::listed;

/// Tries `part` for real: what was found, and one sentence of it. Nothing on this Mac changes.
pub(super) fn tried(call: &Call, draft: &Draft, part: Part) -> Result<(Value, String), Failure> {
    let with = match part {
        Part::SignIn => Secrets::Real,
        _ => Secrets::Told,
    };
    let managed = draft.looked_at(call, &[part], with)?;
    Ok(match part {
        Part::Rules => (json!({}), "The rules are right.".into()),
        Part::Sharing => {
            if managed.sets("sharing.bucket") {
                crate::sessions::share::bucket::check::trial(call, &managed)?;
            }
            (json!({}), "Sharing is set up.".into())
        }
        Part::SignIn => {
            let show = crate::signin::command::browser(call);
            let (person, company) = crate::signin::trial(&managed, show)?;
            let who = person.as_deref().unwrap_or("someone with no address");
            let text = format!("It works. You signed in as {who}, and Mesa kept nothing of it.");
            (json!({"person": person, "company": company}), text)
        }
        Part::Record => {
            crate::audit::sending::sink::trial(call, &managed)?;
            let to = crate::audit::sending::sink::address(&managed);
            let text = "It works. The place for the record can be written to.".to_owned();
            (json!({"to": to}), text)
        }
        Part::Library => library(call, managed.only("library.invitation"))?,
        Part::Server => {
            let url = managed.only("broker.url").as_str().unwrap_or_default();
            let about = super::right::asked(url)?;
            let text = server(&about);
            (json!({"server": about}), text)
        }
    })
}

/// Which parts of the company's own server are set up.
fn server(about: &Value) -> String {
    let sources = about["sources"].as_array().into_iter().flatten();
    let names: Vec<&str> = sources.filter_map(|s| s["label"].as_str()).collect();
    let tools = match names.is_empty() {
        true => "none yet".to_owned(),
        false => listed(&names),
    };
    let shares = match about["shareMaxBytes"].as_u64() {
        Some(most) => format!("up to {} KB each", most / 1000),
        None => "not set up".into(),
    };
    let phone = match about["phone"] == true {
        true => "works, but its notifications do not arrive",
        false => "not set up",
    };
    format!(
        "It works. This is a Mesa server.\n  Shared sessions: {shares}\n  Ticket tools: {tools}\n  The phone: {phone}"
    )
}

fn library(call: &Call, link: &Value) -> Result<(Value, String), Failure> {
    let link = link.as_str().unwrap_or_default();
    let invitation = Invitation::read(link).map_err(Failure::usage)?;
    let at = crate::library::host::place(&invitation.url).map_err(Failure::usage)?;
    let host = at.host.name();
    let (found, _) = enter(call, &invitation, By::Looking)?;
    let unread = |refusal: crate::library::host::Refusal| {
        Failure::new(
            "no_access",
            format!("{host} did not answer: {}", refusal.said),
        )
    };
    let repository = &found["repository"];
    if !at.is_private().map_err(unread)? {
        let why = format!(
            "Anyone can read {}. Make it private at {host} first.",
            repository.as_str().unwrap_or_default()
        );
        return Err(Failure::usage(why).with(json!({"reason": "public"})));
    }
    // Who may not see the rules is told so, and goes on.
    let asks = at.asks_approval().ok().flatten();
    let approval = match asks {
        Some(true) => "A second person approves each change.",
        Some(false) => "Nobody has to approve a change there yet.",
        None => "Mesa could not see whether a change needs an approval there.",
    };
    let name = &found["name"];
    let text = format!(
        "It works. This is {}'s library. {approval}",
        name.as_str().unwrap_or_default()
    );
    let data = json!({"name": name, "repository": repository, "skills": found["skills"],
        "asksApproval": asks, "rulesPage": at.rules_page(), "access": at.access_page()});
    Ok((data, text))
}
