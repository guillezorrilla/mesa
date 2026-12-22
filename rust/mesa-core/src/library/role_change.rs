//! Whether one person may turn one list of people into another, and what that did, in words.

use crate::library::people::Person;
use crate::library::roles::{self, PARTS, Right, Role};

/// Why the account `signer` may not change `before` into `after`: an admin adds people, removes and
/// changes members and approvers, and makes admins; only the owner changes an admin; nobody their
/// own role, but the admin who takes the ownership the owner offered them. Whom an admin adds, or
/// gives a role or a key, waits until the owner or another admin confirms them.
pub fn refused(
    (before, gone): (&[Person], &[Person]),
    after: &[Person],
    signer: &str,
) -> Option<String> {
    let changes = changes(before, after);
    let by = before.iter().find(|p| p.id == signer);
    let Some(by) = by else {
        return Some("its signer is not one of the library's people".into());
    };
    if changes.is_empty() {
        return Some("it changes nothing".into());
    }
    if by.offered && takes_over(before, after, by) {
        return None;
    }
    changes.into_iter().find_map(|(was, is)| {
        if was.or(is).is_some_and(|p| p.id == by.id) {
            return own(was, is);
        }
        if let (Some(was), Some(is)) = (was, is)
            && confirms(was, is)
        {
            return unconfirmable(was, by);
        }
        let right = match (was, is) {
            (Some(was), _) if matches!(was.role, Role::Owner | Role::Admin) => Right::Admins,
            (_, Some(is)) if is.offered || is.role == Role::Owner => Right::Admins,
            _ => Right::People,
        };
        if !by.may(right) {
            return Some(roles::refusal(right));
        }
        let is = is?;
        let earlier = was.or(gone.iter().find(|p| p.id == is.id));
        if is.unconfirmed != waits((was, earlier), is, by) {
            return Some(format!(
                "it does not say who must still confirm {}",
                is.login
            ));
        }
        (is.added != added((was, earlier), is, by))
            .then(|| format!("it does not say who added {} or set their key", is.login))
    })
}

/// `after` as `signer` has to write it: beside each person they change, who must still confirm it and
/// who added them. A yes and the taking of the ownership change neither.
pub fn recorded(
    (before, gone): (&[Person], &[Person]),
    mut after: Vec<Person>,
    signer: &str,
) -> Vec<Person> {
    let Some(by) = before.iter().find(|p| p.id == signer) else {
        return after;
    };
    if by.offered && takes_over(before, &after, by) {
        return after;
    }
    for is in after.iter_mut().filter(|p| p.id != signer) {
        let was = before.iter().find(|p| p.id == is.id);
        if was.is_some_and(|was| was == is || confirms(was, is)) {
            continue;
        }
        let earlier = was.or(gone.iter().find(|p| p.id == is.id));
        let unconfirmed = waits((was, earlier), is, by);
        is.added = added((was, earlier), is, by);
        is.unconfirmed = unconfirmed;
    }
    after
}

/// Why someone may not make this change to themselves: only to set a new key, or to decline the
/// ownership, is theirs.
fn own(was: Option<&Person>, is: Option<&Person>) -> Option<String> {
    let own = |was: &Person, is: &Person| {
        let (key, offered) = (is.key.clone(), was.offered && is.offered);
        let was = was.clone();
        *is == Person {
            key,
            offered,
            ..was
        } && is.key.is_some()
    };
    let fine = was.zip(is).is_some_and(|(was, is)| own(was, is));
    let login = &was.or(is)?.login;
    (!fine).then(|| format!("{login} changed their own role"))
}

/// Whether `is` is `was` confirmed, and nothing else.
fn confirms(was: &Person, is: &Person) -> bool {
    let unconfirmed = Vec::new();
    !was.unconfirmed.is_empty()
        && *is
            == Person {
                unconfirmed,
                ..was.clone()
            }
}

fn unconfirmable(who: &Person, by: &Person) -> Option<String> {
    if !by.may(Right::Confirm) {
        return Some(if by.unconfirmed.is_empty() {
            roles::refusal(Right::Confirm)
        } else {
            format!("{} is not confirmed and confirms nobody", by.login)
        });
    }
    let gave = by.role != Role::Owner && who.unconfirmed.contains(&by.id);
    gave.then(|| {
        format!(
            "{} gave {} that role and cannot confirm it",
            by.login, who.login
        )
    })
}

/// Who may not confirm `is` after `by` made it of `was`: when an admin added them, gave a right or set
/// the key it is used with, that admin, and whoever gave the admin a role that still waits. What the
/// owner gives needs no yes, but taking something from who waits is none. `earlier` is `was`, or the
/// person as they were when removed: coming back through someone else changes nothing.
fn waits(
    (was, earlier): (Option<&Person>, Option<&Person>),
    is: &Person,
    by: &Person,
) -> Vec<String> {
    let given = was.is_none_or(|was| {
        let can = |p: &Person, part| roles::may(p.role, &p.parts, Right::Approve(part));
        let more = PARTS.iter().any(|part| can(is, *part) && !can(was, *part));
        let raised = is.role == Role::Admin && was.role != Role::Admin;
        more || raised || was.key != is.key
    });
    if given && by.role == Role::Owner {
        return Vec::new();
    }
    let mut all = earlier.map_or(Vec::new(), |p| p.unconfirmed.clone());
    if given {
        join(&mut all, by);
    }
    all
}

/// Who ever added `is` or set their key, now that `by` made it of `was`: nobody leaves this list.
fn added(
    (was, earlier): (Option<&Person>, Option<&Person>),
    is: &Person,
    by: &Person,
) -> Vec<String> {
    let mut all = earlier.map_or(Vec::new(), |p| p.added.clone());
    if was.is_none_or(|was| was.key != is.key) {
        join(&mut all, by);
    }
    all
}

/// `by`, and who gave `by` a role that still waits, put into `all` once.
fn join(all: &mut Vec<String>, by: &Person) {
    for id in std::iter::once(&by.id).chain(&by.unconfirmed) {
        if !all.contains(id) {
            all.push(id.clone());
        }
    }
}

/// Whether `after` is `before` with `next` the owner, the old one an admin, no other offer left, and
/// nothing else.
fn takes_over(before: &[Person], after: &[Person], next: &Person) -> bool {
    let expected = before.iter().map(|p| Person {
        role: match p.role {
            Role::Owner => Role::Admin,
            _ if p.id == next.id => Role::Owner,
            other => other,
        },
        offered: false,
        ..p.clone()
    });
    changes(&expected.collect::<Vec<_>>(), after).is_empty()
}

type Change<'a> = (Option<&'a Person>, Option<&'a Person>);

/// Each person who is not the same in both, as they were and as they are.
fn changes<'a>(before: &'a [Person], after: &'a [Person]) -> Vec<Change<'a>> {
    let of = |all: &'a [Person], id: &str| all.iter().find(|p| p.id == id);
    let there = before.iter().map(|p| (Some(p), of(after, &p.id)));
    let new = after.iter().filter(|p| of(before, &p.id).is_none());
    there
        .chain(new.map(|p| (None, Some(p))))
        .filter(|(was, is)| was != is)
        .collect()
}

/// What the change did, a sentence for each person: "Cy made fay an admin".
pub fn told(before: &[Person], after: &[Person], signer: &str) -> Vec<String> {
    let a = |p: &Person| match p.role {
        Role::Owner => "the owner".to_owned(),
        Role::Admin => "an admin".to_owned(),
        Role::Member => "a member".to_owned(),
        Role::Approver if p.parts.len() < roles::PARTS.len() => {
            let parts: Vec<&str> = p.parts.iter().map(|part| part.word()).collect();
            format!("an approver of {}", parts.join(" and "))
        }
        Role::Approver => "an approver".to_owned(),
    };
    let one = |change: Change| match change {
        (Some(was), Some(is)) if confirms(was, is) => {
            format!("{signer} confirmed {} as {}", is.login, a(is))
        }
        (_, Some(is)) if is.offered => format!("{signer} offered {} the ownership", is.login),
        (Some(was), Some(is)) if was.offered && was.role == is.role => {
            format!("{signer} ended the offer of the ownership to {}", is.login)
        }
        (Some(was), Some(is)) if was.role == is.role && was.parts == is.parts => {
            if was.key == is.key {
                format!("{signer} changed the entry of {}", is.login)
            } else {
                format!("{signer} changed the key of {}", is.login)
            }
        }
        (_, Some(is)) => format!("{signer} made {} {}", is.login, a(is)),
        (Some(was), None) => format!("{signer} removed {}", was.login),
        (None, None) => String::new(),
    };
    let waits = |change: Change| {
        let (was, is) = (change.0, change.1?);
        let approves = PARTS
            .iter()
            .any(|p| roles::may(is.role, &is.parts, Right::Approve(*p)));
        let new = approves
            && !is.unconfirmed.is_empty()
            && was.is_none_or(|w| w.unconfirmed != is.unconfirmed || w.key != is.key);
        new.then_some(", who approves nothing until someone else confirms it")
    };
    let line = |change| format!("{}{}", one(change), waits(change).unwrap_or_default());
    changes(before, after).into_iter().map(line).collect()
}

#[cfg(test)]
#[path = "role_change_tests.rs"]
mod tests;
