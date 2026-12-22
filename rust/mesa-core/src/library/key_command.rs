//! `mesa library key` and `accept-key`: a person's key made and sent, and put into the list by someone who
//! compared its code with them.

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::desk::{Desk, failed};
use crate::library::people::Person;
use crate::library::roles::{PARTS, Role};
use crate::library::signature::Key;
use crate::library::staff::{Said, wanted};

/// `mesa library key`: this Mac's own, made and sent to the library's admins with `--new`.
pub fn own(call: &Call) -> Said {
    let own = crate::library::own_key::OwnKey::here(call);
    if !call.values.given("new") {
        let code = own.public()?.map(|k| k.code());
        let text = code.as_ref().map_or(
            "this Mac has no key for a library; make one with --new".into(),
            |code| format!("this Mac's key: {code}"),
        );
        return Ok((json!({"code": code}), text));
    }
    let key = own.made()?;
    // Before there is a library, its owner makes the first one.
    if crate::library::place::Place::here(call).joined()?.is_none() {
        return Ok((
            json!({"code": key.code(), "sent": false}),
            format!("this Mac's key: {}", key.code()),
        ));
    }
    let desk = Desk::open(call)?;
    let known = desk.mine().is_some_and(|p| p.key.as_ref() == Some(&key));
    if !known {
        desk.at.send_key(&desk.state.start, &key).map_err(failed)?;
    }
    let text = format!(
        "this Mac's key: {}\nAsk an admin to accept it, and read them this code.",
        key.code()
    );
    Ok((json!({"code": key.code(), "sent": !known}), text))
}

/// Refuses a yes to `person` without the code of `key`: it is one to the key too, which another may
/// have set.
pub fn same_key(call: &Call, person: &Person, key: Option<&Key>) -> Result<(), Failure> {
    let given = call.values.value("code").unwrap_or_default();
    match key.map(Key::code) {
        Some(code) if !code.eq_ignore_ascii_case(given) => {
            let message = format!(
                "ask {}, in person or by phone, for the code of their key, and give it with --code; the key here has the code {code}",
                person.login
            );
            Err(Failure::usage(message))
        }
        _ => Ok(()),
    }
}

/// Refuses a yes to another role than the one `person` has by now.
pub fn same_role(call: &Call, person: &Person) -> Result<(), Failure> {
    let word = call.values.value("role").unwrap_or_default();
    let seen = (!word.is_empty()).then(|| wanted(call, word)).transpose()?;
    if seen.is_some_and(|(role, parts)| role == person.role && parts == person.parts) {
        return Ok(());
    }
    let parts: Vec<&str> = person.parts.iter().map(|part| part.word()).collect();
    let limit = if person.role == Role::Approver && parts.len() < PARTS.len() {
        format!(" --parts {}", parts.join(","))
    } else {
        String::new()
    };
    let message = format!(
        "say which role you mean: {} has --role {}{limit} now",
        person.login,
        person.role.word()
    );
    Err(Failure::usage(message))
}

pub fn accept(call: &Call, desk: &Desk) -> Said {
    let person = desk.person(call.arg("login"))?;
    let sent = desk.at.sent_keys(&desk.state.start).map_err(failed)?;
    let sent = sent
        .into_iter()
        .find(|(id, key)| *id == person.id && person.key.as_ref() != Some(key));
    let Some((_, key)) = sent else {
        let message = format!(
            "{0} sent no new key; {0} makes one with mesa library key --new",
            person.login
        );
        return Err(Failure::new("not_found", message));
    };
    // The owner's doing it is a yes to the role as well.
    if person.id != desk.me.id {
        same_role(call, person)?;
    }
    same_key(call, person, Some(&key))?;
    desk.none_unsigned(call, person)?;
    let told = desk.change(
        call,
        desk.with(&person.id, |p| {
            Some(Person {
                key: Some(key),
                ..p
            })
        }),
    )?;
    Ok((json!({"told": told}), told.join("\n")))
}
