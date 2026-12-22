//! Whether one person may turn one list of people into another, and what that did, in words.

use crate::library::people::Person;
use crate::library::roles::{self, Right, Role};

/// Why the account `signer` may not change `before` into `after`: an admin adds people, removes and
/// changes members and approvers, and makes admins; only the owner changes an admin; nobody their
/// own role, but the admin who takes the ownership the owner offered them.
pub fn refused(before: &[Person], after: &[Person], signer: &str) -> Option<String> {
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
    changes.into_iter().find_map(|change| {
        let own = change.0.or(change.1).is_some_and(|p| p.id == by.id);
        let right = match change {
            (Some(was), Some(is)) if own => {
                let only_the_key = Person {
                    key: is.key.clone(),
                    ..was.clone()
                };
                let fine = *is == only_the_key && is.key.is_some();
                return (!fine).then(|| format!("{} changed their own role", by.login));
            }
            _ if own => return Some(format!("{} changed their own role", by.login)),
            (Some(was), _) if matches!(was.role, Role::Owner | Role::Admin) => Right::Admins,
            (_, Some(is)) if is.offered || is.role == Role::Owner => Right::Admins,
            _ => Right::People,
        };
        (!roles::may(by.role, &by.parts, right)).then(|| roles::refusal(right))
    })
}

/// Whether `after` is `before` with `next` the owner, the old one an admin, no other offer left, and nothing else.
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
        (_, Some(is)) if is.offered => format!("{signer} offered {} the ownership", is.login),
        (Some(was), Some(is)) if was.role == is.role && was.parts == is.parts => {
            if was.key == is.key {
                format!("{signer} changed the entry of {}", is.login)
            } else {
                format!("{signer} changed the approval key of {}", is.login)
            }
        }
        (_, Some(is)) => format!("{signer} made {} {}", is.login, a(is)),
        (Some(was), None) => format!("{signer} removed {}", was.login),
        (None, None) => String::new(),
    };
    changes(before, after).into_iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::people::read;
    use crate::library::people::tests::line;

    #[test]
    fn an_admin_makes_admins_and_only_the_owner_unmakes_them() {
        let of = |lines: &[&str]| read(&lines.concat()).unwrap();
        let (ada, cy) = (line("7", "ada", "owner"), line("9", "cy", "admin"));
        let (di, fay) = (line("6", "di", "approver"), line("4", "fay", "admin"));
        let bo = "8 bo member\n";
        let all = of(&[&ada, &cy, &di, bo]);
        let after = |lines: &[&str], by: &str| refused(&all, &of(lines), by);
        let fine = |lines: &[&str], by: &str| assert_eq!(after(lines, by), None, "{lines:?}");
        let no = |lines: &[&str], by: &str| assert!(after(lines, by).is_some(), "{lines:?} {by}");
        for by in ["7", "9"] {
            fine(&[&ada, &cy, &di, bo, &fay], by);
            fine(&[&ada, &cy, &di, "8 bo admin\n"], by);
            fine(
                &[&ada, &cy, &di.replace("approver", "approver:notes"), bo],
                by,
            );
            fine(&[&ada, &cy], by);
        }
        for by in ["6", "8", "5"] {
            no(&[&ada, &cy, &di, bo, "5 eve member\n"], by);
        }
        // An admin and another admin, the owner, or their own role.
        let two = of(&[&ada, &cy, &fay]);
        for lines in [
            [&ada, &cy, "4 fay member\n"],
            [&ada, &cy, ""],
            [&ada, &cy, &line("4", "fay", "admin")],
            [&ada, "9 cy member\n", &fay],
            [&line("7", "ada", "owner"), &cy, &fay],
        ] {
            assert!(refused(&two, &of(&lines), "9").is_some(), "{lines:?}");
        }
        assert_eq!(
            refused(&two, &of(&[&ada, &cy, "4 fay member\n"]), "7"),
            None
        );
        // Everyone their own key, and nothing with it.
        fine(&[&ada, &cy, &line("6", "di", "approver"), bo], "6");
        no(&[&ada, &cy, &line("6", "di", "admin"), bo], "6");
        no(&[&ada, &cy, &di, bo], "7");
    }

    #[test]
    fn the_ownership_is_offered_and_then_taken() {
        let of = |lines: &[&str]| read(&lines.concat()).unwrap();
        let (ada, cy) = (line("7", "ada", "owner"), line("9", "cy", "admin"));
        let offered = cy.replace("admin", "admin:owner");
        let taken = [ada.replace("owner", "admin"), cy.replace("admin", "owner")].concat();
        let (now, offer) = (of(&[&ada, &cy]), of(&[&ada, &offered]));
        assert!(refused(&now, &of(&[&taken]), "9").is_some());
        assert!(refused(&now, &of(&[&taken]), "7").is_some());
        assert!(refused(&now, &offer, "9").is_some());
        assert_eq!(refused(&now, &offer, "7"), None);
        assert!(refused(&offer, &of(&[&taken]), "7").is_some());
        assert_eq!(refused(&offer, &of(&[&taken]), "9"), None);
        // An offer to another ends with it, else that one could take the ownership later.
        let fay = "4 fay admin:owner\n";
        let two = of(&[&ada, &offered, fay]);
        assert!(refused(&two, &of(&[&taken, fay]), "9").is_some());
        assert_eq!(refused(&two, &of(&[&taken, "4 fay admin\n"]), "9"), None);
        let more = of(&[&taken, "5 eve admin\n"]);
        assert!(refused(&offer, &more, "9").is_some());
        assert_eq!(
            told(&now, &of(&[&ada, &cy, "5 eve approver:notes\n"]), "cy"),
            ["cy made eve an approver of notes"]
        );
    }
}
