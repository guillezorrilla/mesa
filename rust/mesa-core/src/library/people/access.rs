//! `mesa library access` and what changes it: who may open the library's repository. At Bitbucket its own
//! page does that, as twg cannot.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::host::access::{May, NAMELESS, person};
use crate::library::host::{Host, Place as At, Refusal};
use crate::library::place::Place;
use crate::library::way::Way;

/// Whom a word names.
enum Who<'a> {
    Person(&'a str),
    Team(&'a str),
    Email(&'a str),
    /// An invitation by email that nobody took yet, by its id.
    Invited(u64),
}

impl Who<'_> {
    fn read(word: &str) -> Result<Who<'_>, Failure> {
        let word = word.trim();
        let plain = |text: &str| {
            let fits = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
            !text.is_empty() && !text.starts_with('-') && text.bytes().all(fits)
        };
        let found = if let Some(slug) = word.strip_prefix("team:") {
            plain(slug).then_some(Who::Team(slug))
        } else if let Some(id) = word.strip_prefix("invitation:") {
            id.parse().ok().map(Who::Invited)
        } else if let Some((name, site)) = word.split_once('@') {
            let ends = site.contains('.') && !site.starts_with('.') && !site.ends_with('.');
            let one =
                word.len() < 255 && !word.contains(|c: char| c.is_whitespace() || c.is_control());
            (one && ends && !name.is_empty() && !site.contains('@')).then_some(Who::Email(word))
        } else {
            plain(word).then_some(Who::Person(word))
        };
        found
            .ok_or_else(|| wrong("Type a GitHub name, a team (team:<name>) or a whole work email."))
    }
}

fn wrong(why: &str) -> Failure {
    Failure::usage(why).with(json!({"field": "who"}))
}

fn refused(refusal: Refusal) -> Failure {
    let why = match refusal.status {
        Some(403 | 404) => format!(
            "GitHub did not let you do that. You need to manage this repository there. It said: {}",
            refusal.said
        ),
        _ => format!("GitHub did not do it: {}", refusal.said),
    };
    Failure::new("host_refused", why)
}

pub fn answer(call: &Call) -> Result<(Value, String), Failure> {
    let state = Place::here(call).require()?;
    let at = crate::library::host::place(&state.url).map_err(Failure::usage)?;
    if state.way == Way::Signed {
        return Err(Failure::usage(
            "This library has signed approvals, and its people are in mesa library people.",
        ));
    }
    let page = at.access_page();
    if at.host == Host::Bitbucket {
        let said = format!("Bitbucket lets people in on its own page: {page}");
        if call.name != "library access" {
            return Err(Failure::usage(said));
        }
        let data = json!({"host": at.host.name(), "page": page, "people": []});
        return Ok((data, said));
    }
    match call.name.as_str() {
        "library find-people" => find(&at, call.arg("text")),
        "library give-access" => give(call, &at),
        "library end-access" => end(call, &at),
        _ => {
            let people = at.given().map_err(refused)?;
            let line = |p: &Value| {
                let text = |key: &str| p[key].as_str().unwrap_or_default().to_owned();
                let wait = if p["invited"] == true {
                    ", invited"
                } else {
                    ""
                };
                format!(
                    "  {} ({}): {}{wait}",
                    text("name"),
                    text("who"),
                    text("can")
                )
            };
            let lines: Vec<String> = people.iter().map(line).collect();
            let text = format!("{}\n{}", at.repository(), lines.join("\n"));
            let data = json!({"host": at.host.name(), "page": page, "people": people,
                "organization": at.is_organisation().map_err(refused)?.then_some(&at.owner)});
            Ok((data, text))
        }
    }
}

fn find(at: &At, text: &str) -> Result<(Value, String), Failure> {
    let text = text.trim();
    let mut found = Vec::new();
    if !text.is_empty() && !text.contains('@') {
        if at.is_organisation().map_err(refused)? {
            found = at.people_like(text).map_err(refused)?;
        } else if let Ok(account) = at.host.named(text) {
            found.push(person(&account.login, &Value::Null));
        }
    }
    let lines = found.iter().map(|w| format!("  {} ({})", w.name, w.who));
    let lines: Vec<String> = lines.collect();
    let said = match lines.is_empty() {
        true => "Nobody by that name. Try their work email.".to_owned(),
        false => lines.join("\n"),
    };
    let rows: Vec<Value> = found.iter().map(|w| w.row()).collect();
    Ok((json!({"people": rows}), said))
}

fn give(call: &Call, at: &At) -> Result<(Value, String), Failure> {
    let who = Who::read(call.arg("who"))?;
    let may = match call.values.value("can") {
        None | Some("use") => May::Use,
        Some("change") => May::Change,
        Some(_) => return Err(Failure::usage("--can is use or change")),
    };
    let name = match who {
        Who::Email(email) => return invite(call, at, email, may),
        Who::Invited(_) => return Err(wrong("That is an invitation already.")),
        Who::Team(slug) => {
            at.let_team_in(slug, may).map_err(refused)?;
            format!("The team {slug}")
        }
        Who::Person(login) => {
            // Someone from outside could cost a seat, which nobody said yes to here.
            if at.is_organisation().map_err(refused)? && !at.is_member(login).map_err(refused)? {
                return Err(wrong(&format!(
                    "{login} is not in {} on GitHub. Type their work email, and GitHub invites them.",
                    at.owner
                )));
            }
            at.let_in(login, may).map_err(refused)?;
            login.to_owned()
        }
    };
    noted(call, at, "library.access_given", json!({"can": may.word()}));
    let text = match may {
        May::Use => format!("{name} can use the library."),
        May::Change => format!("{name} can use the library and suggest changes."),
    };
    Ok((
        json!({"given": true, "who": call.arg("who"), "can": may.word()}),
        text,
    ))
}

/// Someone who is not at GitHub with the company yet. It can cost a seat, so without `--yes` it is only
/// said what would happen.
fn invite(call: &Call, at: &At, email: &str, may: May) -> Result<(Value, String), Failure> {
    let org = &at.owner;
    if !at.is_organisation().map_err(refused)? {
        return Err(wrong(
            "Type their GitHub name: only an organization can invite by email.",
        ));
    }
    if may == May::Change {
        return Err(wrong(
            "Someone new can only use the skills at first. Let them suggest changes once they joined.",
        ));
    }
    if !at.members_may_read().map_err(refused)? {
        return Err(wrong(&format!(
            "In {org} new people can open no repository by themselves. Invite them to {org} on GitHub, then add them here by name."
        )));
    }
    let means = format!(
        "GitHub sends {email} an invitation to join {org}. GitHub may charge for one more person, and only an owner of {org} can send it."
    );
    if !call.values.given("yes") {
        let data = json!({"given": false, "email": email, "means": means});
        return Ok((
            data,
            format!("{means}\nTo send it, run it again with --yes."),
        ));
    }
    at.invite_email(email).map_err(|refusal| {
        let why = match refusal.status {
            Some(403 | 404) => format!("Only an owner of {org} on GitHub can invite someone by email. Ask one of them. Nothing was sent."),
            _ => format!("GitHub sent no invitation to {email}. It said: {}", refusal.said),
        };
        Failure::new("host_refused", why).with(json!({"field": "who"}))
    })?;
    noted(call, at, "library.person_invited", json!({}));
    let data = json!({"given": true, "who": email, "can": "use", "invited": true});
    Ok((data, format!("GitHub sent {email} an invitation to {org}.")))
}

fn end(call: &Call, at: &At) -> Result<(Value, String), Failure> {
    let word = call.arg("who");
    let who = Who::read(word)?;
    let mut invitation_ended = false;
    let done = match &who {
        Who::Team(slug) => at.keep_team_out(slug),
        Who::Person(login) => at.keep_login_out(login, &mut invitation_ended),
        Who::Invited(id) => at.uninvite_email(*id),
        Who::Email(_) => {
            return Err(wrong(
                "Take back an invitation by its id: mesa library access shows it.",
            ));
        }
    };
    if let Err(refusal) = done {
        let mut failed = refused(refusal);
        if invitation_ended {
            let data = json!({"only": "invitation", "sure": false});
            noted(call, at, "library.access_ended", data);
            failed.message = format!(
                "{word}'s invitation ended, but ending their access failed. {}",
                failed.message
            );
        }
        return Err(failed);
    }
    let sure = match who {
        Who::Person(login) => uninvited(at, login),
        _ => Ok(()),
    };
    let data = match &sure {
        Ok(()) => json!({}),
        Err(_) => json!({"sure": false}),
    };
    noted(call, at, "library.access_ended", data);
    sure?;
    let text = format!(
        "{word} was taken off the list. Someone may still get in by a team, by the organization's own settings, or by an invitation to the organization."
    );
    Ok((json!({"ended": true, "who": word}), text))
}

/// Refuses to call `login` off the list while an invitation of theirs is open, or may be.
fn uninvited(at: &At, login: &str) -> Result<(), Failure> {
    let why = match at.is_invited(login) {
        Ok(Some(false)) => return Ok(()),
        Ok(Some(true)) => "their invitation is still open".to_owned(),
        Ok(None) => NAMELESS.into(),
        Err(refusal) => format!(
            "Mesa could not read whether an invitation of theirs is open: {}",
            refusal.said
        ),
    };
    let page = at.access_page();
    let message = format!(
        "GitHub was asked to end {login}'s access, but {why}. They may still get in: look at {page}"
    );
    Err(Failure::new("host_refused", message))
}

/// No name and no address goes into the Audit log.
fn noted(call: &Call, at: &At, action: &'static str, data: Value) {
    crate::library::audit::done(call, action, &at.repository(), data);
}
