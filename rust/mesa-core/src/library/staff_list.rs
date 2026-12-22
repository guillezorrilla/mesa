//! `mesa library people`: the list as a person reads it.

use serde_json::{Value, json};

use crate::library::desk::Desk;
use crate::library::host_people::differences;
use crate::library::people::Person;
use crate::library::roles::{PARTS, Right, Role};
use crate::library::staff::Said;

/// Everyone, what this person may do with each, and where the host does not agree.
pub fn people(desk: &Desk) -> Said {
    // For who can set it right; the others see the roles.
    let mine = desk.mine();
    let runs = mine.is_some_and(|p| p.role_may(Right::People));
    let access = runs.then(|| desk.at.access());
    let unseen = access.as_ref().and_then(|a| a.as_ref().err());
    let unseen = unseen.map(|r| format!("! GitHub did not say who has access there: {}", r.said));
    let access = access.and_then(Result::ok);
    let sent = desk.at.sent_keys(&desk.state.start).unwrap_or_default();
    let one = |p: &Person| {
        let may =
            |change: fn(Person) -> Option<Person>| desk.allowed(desk.with(&p.id, change)).is_ok();
        let sent = sent.iter().find(|(id, _)| *id == p.id).map(|(_, key)| key);
        let sent = sent.filter(|key| p.key.as_ref() != Some(key));
        let at_host = access.iter().flatten().find(|a| a.account.id == p.id);
        let other = |p: Person| {
            Some(Person {
                role: if p.role == Role::Member {
                    Role::Approver
                } else {
                    Role::Member
                },
                offered: false,
                ..p
            })
        };
        let logins = |ids: &[String]| ids.iter().map(|id| desk.login(id)).collect::<Vec<_>>();
        json!({
            "id": p.id, "login": p.login, "me": p.id == desk.me.id, "role": p.role.word(),
            "parts": p.parts.iter().map(|part| part.word()).collect::<Vec<_>>(),
            "offered": p.offered, "waits": logins(&p.unconfirmed), "addedBy": logins(&p.added),
            "key": p.key.as_ref().map(|k| k.code()), "sentKey": sent.map(|k| k.code()),
            "host": at_host.map(|a| a.can.word()),
            "may": {
                "confirm": !p.unconfirmed.is_empty() && may(|p| Some(p.confirmed())),
                "change": may(other),
                "remove": may(|_| None),
                "offer": !p.offered && may(|p| Some(Person { offered: true, ..p })),
                "acceptKey": sent.is_some() && (p.id == desk.me.id || may(other)),
            },
        })
    };
    let rows: Vec<Value> = desk.roster.now().iter().map(one).collect();
    let differences = access
        .as_deref()
        .map(|access| differences(desk.roster.now(), access));
    let mut lines: Vec<String> = desk.roster.now().iter().map(|p| line(desk, p)).collect();
    let told = differences
        .iter()
        .flatten()
        .filter_map(|d| d["text"].as_str());
    lines.extend(told.map(|text| format!("! {text}")));
    lines.extend(unseen);
    let own = desk.key.public()?;
    let key = json!({
        "code": own.as_ref().map(|k| k.code()),
        "accepted": own.is_some() && mine.is_some_and(|p| p.key == own),
    });
    let data = json!({
        "name": desk.state.name, "me": mine.map(|p| p.role.word()), "login": desk.me.login,
        "people": rows, "key": key, "differences": differences,
    });
    Ok((data, lines.join("\n")))
}

fn line(desk: &Desk, p: &Person) -> String {
    let parts: Vec<&str> = p.parts.iter().map(|part| part.word()).collect();
    let limit = if p.parts.len() < PARTS.len() {
        format!(" of {}", parts.join(", "))
    } else {
        String::new()
    };
    let waits: Vec<String> = p.unconfirmed.iter().map(|id| desk.login(id)).collect();
    let waits = if waits.is_empty() {
        String::new()
    } else {
        format!(
            ", waits for a yes from someone other than {}",
            waits.join(", ")
        )
    };
    let offered = if p.offered {
        ", was offered the ownership"
    } else {
        ""
    };
    let key = p.key.as_ref().map_or("no key".to_owned(), |k| k.code());
    format!(
        "{}  {}{limit}  {key}{waits}{offered}",
        p.login,
        p.role.word()
    )
}
