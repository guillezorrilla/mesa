//! What changes a Company library's people: invite, role, confirm, remove, owner. Each change is a
//! signed one of the list (desk.rs); the rights at the host are set after it, and what could not be set
//! there is said.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::desk::{Desk, failed};
use crate::library::host::Refusal;
use crate::library::host_people::{Access, Can};
use crate::library::invitation::Invitation;
use crate::library::key_command::{self, same_key, same_role};
use crate::library::people::Person;
use crate::library::roles::{PARTS, Part, Right, Role, refusal};
use crate::library::staff_list;

pub type Said = Result<(Value, String), Failure>;

pub fn answer(call: &Call) -> Said {
    let desk = Desk::open(call)?;
    match call.name.as_str() {
        "library invite" => invite(call, &desk),
        "library role" => role(call, &desk),
        "library confirm" => confirm(call, &desk),
        "library remove" => remove(call, &desk),
        "library owner" => owner(call, &desk),
        "library accept-key" => key_command::accept(call, &desk),
        _ => staff_list::people(&desk),
    }
}

/// The role `word` and what `--parts` limits an approver to.
pub fn wanted(call: &Call, word: &str) -> Result<(Role, Vec<Part>), Failure> {
    let role = [Role::Member, Role::Approver, Role::Admin]
        .into_iter()
        .find(|r| r.word() == word);
    let bad = || {
        Failure::usage(
            "a role is member, approver or admin; the ownership is handed on with mesa library owner",
        )
    };
    let role = role.ok_or_else(bad)?;
    let Some(parts) = call.values.value("parts") else {
        return Ok((role, PARTS.to_vec()));
    };
    let words: Vec<&str> = parts.split(',').collect();
    let known = words.iter().all(|w| PARTS.iter().any(|p| p.word() == *w));
    if role != Role::Approver || !known {
        return Err(Failure::usage(
            "--parts is for an approver: skills, bots or notes, with commas between",
        ));
    }
    Ok((
        role,
        PARTS
            .into_iter()
            .filter(|p| words.contains(&p.word()))
            .collect(),
    ))
}

/// What the host was asked after the list changed, said when it did not do it.
fn at_host(desk: &Desk, done: Result<(), Refusal>) -> (Value, String) {
    let Err(refusal) = done else {
        return (json!({"set": true}), String::new());
    };
    let admins = desk.at.access().unwrap_or_default();
    let admins = admins.iter().filter(|a| a.can == Can::Admin);
    let who: Vec<&str> = admins.map(|a: &Access| a.account.login.as_str()).collect();
    let ask = match &who[..] {
        [] => "whoever runs the repository there".to_owned(),
        who => who.join(" or "),
    };
    let text = format!(
        "\n! The rights on GitHub were not set: {}. Ask {ask} to set them.",
        refusal.said
    );
    (json!({"set": false, "why": refusal.said, "who": who}), text)
}

fn invite(call: &Call, desk: &Desk) -> Said {
    if call.arg("login").is_empty() {
        return Err(Failure::usage(
            "name the GitHub account to invite: mesa library invite <GitHub name>",
        ));
    }
    let (role, parts) = wanted(call, call.values.value("role").unwrap_or("member"))?;
    let account =
        desk.at
            .host
            .named(call.arg("login"))
            .map_err(|refusal| match refusal.status {
                Some(404) => Failure::new(
                    "not_found",
                    format!("GitHub has no account {}", call.arg("login")),
                ),
                _ => failed(refusal),
            })?;
    let new = Person::new(account, role, parts);
    let there = desk.roster.now().iter().find(|p| p.id == new.id);
    let told = match there {
        // Again, as when the first invitation ran out.
        Some(p) if p.role == new.role && p.parts == new.parts => {
            let may = desk.mine().is_some_and(|me| me.role_may(Right::People));
            if !may {
                return Err(Failure::usage(refusal(Right::People)));
            }
            Vec::new()
        }
        Some(p) => {
            let message = format!(
                "{} is one of the library's people already; change the role with mesa library role",
                p.login
            );
            return Err(Failure::usage(message));
        }
        None => desk.change(
            call,
            [desk.roster.now(), std::slice::from_ref(&new)].concat(),
        )?,
    };
    let (host, problem) = at_host(desk, desk.at.give(&new));
    let link = Invitation {
        url: desk.state.url.clone(),
        start: desk.state.start.clone(),
        name: desk.state.name.clone(),
        from: Some(desk.me.login.clone()),
    };
    let link = link.link();
    let data =
        json!({"login": new.login, "role": role.word(), "link": link, "told": told, "host": host});
    let text = format!(
        "Send this to {0}, who opens it in Mesa:\n{link}\nGitHub sends {0} an invitation of its own, unless {0} can open the repository already. It works once and for 7 days, and has to be accepted first. {0} can then read everything in the library.{problem}",
        new.login
    );
    Ok((data, text))
}

fn role(call: &Call, desk: &Desk) -> Said {
    let (role, parts) = wanted(call, call.arg("role"))?;
    let person = desk.person(call.arg("login"))?;
    let id = person.id.clone();
    let after = desk.with(&id, |p| {
        Some(Person {
            role,
            parts,
            offered: false,
            ..p
        })
    });
    let new = after.iter().find(|p| p.id == id).cloned();
    // What the owner gives is a yes as well, to a key that an admin may have set.
    let after = desk.allowed(after).map_err(Failure::usage)?;
    let waits = after
        .iter()
        .any(|p| p.id == id && !p.unconfirmed.is_empty());
    if !person.unconfirmed.is_empty() && !waits {
        same_key(call, person, person.key.as_ref())?;
    }
    let told = desk.change(call, after)?;
    let given = new.map_or(Ok(()), |p| desk.at.give(&p));
    let (host, problem) = at_host(desk, given);
    Ok((
        json!({"told": told, "host": host}),
        format!("{}{problem}", told.join("\n")),
    ))
}

fn confirm(call: &Call, desk: &Desk) -> Said {
    let person = desk.person(call.arg("login"))?;
    if person.unconfirmed.is_empty() {
        return Err(Failure::usage(format!("{} waits for no yes", person.login)));
    }
    let after = desk.with(&person.id, |p| Some(p.confirmed()));
    // Whether it is theirs to say comes before what to compare.
    desk.allowed(after.clone()).map_err(Failure::usage)?;
    same_role(call, person)?;
    same_key(call, person, person.key.as_ref())?;
    let told = desk.change(call, after)?;
    Ok((json!({"told": told}), told.join("\n")))
}

fn remove(call: &Call, desk: &Desk) -> Said {
    let person = desk.person(call.arg("login"))?.clone();
    if person.role == Role::Owner {
        return Err(Failure::usage(
            "the owner cannot be removed; hand the ownership on first, with mesa library owner",
        ));
    }
    desk.allowed(desk.with(&person.id, |_| None))
        .map_err(Failure::usage)?;
    desk.none_unsigned(call, &person)?;
    let told = desk.change(call, desk.with(&person.id, |_| None))?;
    let (host, problem) = at_host(desk, desk.at.keep_out(&person));
    let also = [
        format!("the GitHub account in {}", desk.at.owner),
        "the Mac, in your device management".to_owned(),
    ];
    let text = format!(
        "{}\nIf {} leaves the company, also close {}, and {}.{problem}",
        told.join("\n"),
        person.login,
        also[0],
        also[1]
    );
    Ok((json!({"told": told, "host": host, "alsoClose": also}), text))
}

/// The ownership offered to an admin, and accepted, declined or taken back.
fn owner(call: &Call, desk: &Desk) -> Said {
    let given = |flag| call.values.given(flag);
    let offered = |on| move |p: Person| Some(Person { offered: on, ..p });
    let login = call.arg("login");
    let now = desk.roster.now();
    let after = match (
        login.is_empty(),
        given("accept"),
        given("decline"),
        given("cancel"),
    ) {
        (false, false, false, false) => {
            let person = desk.person(login)?;
            let ready =
                person.role == Role::Admin && person.key.is_some() && person.unconfirmed.is_empty();
            if !ready {
                return Err(Failure::usage(format!(
                    "only an admin with a key, whom nobody has to confirm any more, can become the owner; {} is not one yet",
                    person.login
                )));
            }
            desk.with(&person.id, offered(true))
        }
        (true, true, false, false) => now
            .iter()
            .map(|p| {
                let role = if p.id == desk.me.id {
                    Role::Owner
                } else if p.role == Role::Owner {
                    Role::Admin
                } else {
                    p.role
                };
                Person {
                    role,
                    offered: false,
                    ..p.clone()
                }
            })
            .collect(),
        (true, false, true, false) => desk.with(&desk.me.id, offered(false)),
        (true, false, false, true) => now
            .iter()
            .map(|p| Person {
                offered: false,
                ..p.clone()
            })
            .collect(),
        _ => {
            return Err(Failure::usage(
                "name the admin to offer it to, or give one of --accept, --decline and --cancel",
            ));
        }
    };
    let told = desk.change(call, after)?;
    Ok((json!({"told": told}), told.join("\n")))
}
