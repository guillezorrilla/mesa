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

/// Why someone may not make this change to themselves: only a new key is theirs to set.
fn own(was: Option<&Person>, is: Option<&Person>) -> Option<String> {
    let new_key = |was: &Person, is: &Person| {
        let key = is.key.clone();
        *is == Person { key, ..was.clone() } && is.key.is_some()
    };
    let fine = was.zip(is).is_some_and(|(was, is)| new_key(was, is));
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
mod tests {
    use super::*;
    use crate::library::people::read;
    use crate::library::people::tests::line;
    use crate::library::signature::touch::Touch;

    /// `super::refused` for a list that says rightly who added everyone, as most cases are about
    /// another rule.
    fn refused(
        (before, gone): (&[Person], &[Person]),
        after: &[Person],
        signer: &str,
    ) -> Option<String> {
        let of = |all: &'_ [Person], id: &str| all.iter().find(|p| p.id == id).cloned();
        let mut after = after.to_vec();
        if let Some(by) = of(before, signer) {
            for is in after.iter_mut().filter(|p| p.id != signer) {
                let was = of(before, &is.id);
                let earlier = was.clone().or(of(gone, &is.id));
                is.added = added((was.as_ref(), earlier.as_ref()), is, &by);
            }
        }
        super::refused((before, gone), &after, signer)
    }

    #[test]
    fn an_admin_makes_admins_and_only_the_owner_unmakes_them() {
        let of = |lines: &[&str]| read(&lines.concat()).unwrap();
        let (ada, cy) = (line("7", "ada", "owner"), line("9", "cy", "admin"));
        let (di, fay) = (line("6", "di", "approver"), line("4", "fay", "admin"));
        let bo = "8 bo member\n";
        let all = of(&[&ada, &cy, &di, bo]);
        let after = |lines: &[&str], by: &str| refused((&all, &[]), &of(lines), by);
        let fine = |lines: &[&str], by: &str| assert_eq!(after(lines, by), None, "{lines:?}");
        let no = |lines: &[&str], by: &str| assert!(after(lines, by).is_some(), "{lines:?} {by}");
        for by in ["7", "9"] {
            let by_cy = if by == "9" { "admin?9" } else { "admin" };
            fine(&[&ada, &cy, &di, bo, &fay.replace("admin", by_cy)], by);
            fine(&[&ada, &cy, &di, &format!("8 bo {by_cy}\n")], by);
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
            assert!(
                refused((&two, &[]), &of(&lines), "9").is_some(),
                "{lines:?}"
            );
        }
        assert_eq!(
            refused((&two, &[]), &of(&[&ada, &cy, "4 fay member\n"]), "7"),
            None
        );
        // Everyone their own key, and nothing with it.
        fine(&[&ada, &cy, &line("6", "di", "approver"), bo], "6");
        no(&[&ada, &cy, &line("6", "di", "admin"), bo], "6");
        no(&[&ada, &cy, &di, bo], "7");
    }

    #[test]
    fn a_role_an_admin_gives_waits_for_someone_who_did_not_give_it() {
        let ada = line("7", "ada", "owner");
        let (cy, fay) = (line("9", "cy", "admin"), line("4", "fay", "admin"));
        let staff = [ada.as_str(), &cy, &fay].concat();
        let list = |more: &[&str]| read(&format!("{staff}{}", more.concat())).unwrap();
        let step = |was: &[&str], is: &[&str], by: &str| refused((&list(was), &[]), &list(is), by);
        let fine = |was: &[&str], is: &[&str], by: &str| assert_eq!(step(was, is, by), None);
        let no = |was: &[&str], is: &[&str], by: &str| {
            assert!(step(was, is, by).is_some(), "{was:?} to {is:?} by {by}");
        };
        let eve = line("5", "eve", "admin");
        let given = |who: &str, by: &str| {
            who.replace("admin", &format!("admin?{by}"))
                .replace("approver", &format!("approver?{by}"))
        };
        let waiting = given(&eve, "9");
        // Said by Cy, and by nobody in Cy's place; the owner's needs no other yes.
        fine(&[], &[&waiting], "9");
        no(&[], &[&eve], "9");
        no(&[], &[&given(&eve, "4")], "9");
        no(&["5 eve member\n"], &[&eve], "9");
        fine(&[], &[&eve], "7");
        // Confirmed by the owner or Fay, not by Cy or Eve.
        for by in ["7", "4"] {
            fine(&[&waiting], &[&eve], by);
        }
        for by in ["9", "5"] {
            no(&[&waiting], &[&eve], by);
        }
        // The owner's yes is a yes, and no side effect of taking something from her.
        let lowered = eve.replace("admin", "approver");
        no(&[&waiting], &[&lowered], "7");
        fine(&[&waiting], &[&given(&lowered, "9")], "7");
        no(&[&waiting], &[&eve.replace("admin", "admin:owner")], "7");
        // Eve waits: she gives roles, and neither she nor Cy confirms one of those or any other.
        let di = line("6", "di", "approver");
        fine(&[&waiting], &[&waiting, &given(&di, "5,9")], "5");
        no(&[&waiting], &[&waiting, &given(&di, "5")], "5");
        no(&[&waiting, &given(&di, "5,9")], &[&waiting, &di], "9");
        no(&[&waiting, &given(&di, "4")], &[&waiting, &di], "5");
        fine(&[&waiting, &given(&di, "5,9")], &[&waiting, &di], "4");
        // Cy cannot shed it by less, by more, or by a key of Cy's own.
        let notes = di.replace("approver", "approver:notes");
        fine(&[&given(&di, "9")], &["6 di member?9\n"], "9");
        fine(&["6 di member?9\n"], &[&given(&di, "9")], "9");
        no(&[&given(&di, "9")], &[&notes], "9");
        fine(&[&notes], &[&given(&di, "9")], "9");
        no(&[&notes], &[&di], "9");
        // Nor by having Fay remove and add her again; the owner's adding is a yes.
        let back = |is: &str, by: &str| {
            let gone = read(&format!("{staff}{}", given(&di, "9"))).unwrap();
            refused((&list(&[]), &gone[3..]), &list(&[is]), by)
        };
        assert!(back(&given(&di, "4"), "4").is_some());
        assert_eq!(back(&given(&di, "9,4"), "4"), None);
        assert_eq!(back(&di, "7"), None);
        let stolen = line("6", "di", "approver");
        no(&[&di], &[&stolen], "9");
        fine(&[&di], &[&given(&stolen, "9")], "9");
        fine(&[&di], &[&stolen], "6");
        assert_eq!(
            told(&list(&[&waiting]), &list(&[&eve]), "fay"),
            ["fay confirmed eve as an admin"]
        );
        let [was, swapped] = [(); 2].map(|()| given(&line("5", "eve", "approver"), "9"));
        assert_eq!(
            told(&list(&[&was]), &list(&[&swapped]), "cy"),
            ["cy changed the key of eve, who approves nothing until someone else confirms it"]
        );
    }

    #[test]
    fn who_added_someone_stays_in_the_list() {
        let staff = [
            line("7", "ada", "owner"),
            line("9", "cy", "admin+7"),
            line("4", "fay", "admin+7"),
        ];
        let list = |more: &str| read(&format!("{}{more}", staff.concat())).unwrap();
        let step = |was: &str, is: &str, by: &str| super::refused((&list(was), &[]), &list(is), by);
        let key = Touch::new().text();
        let eve = |given: &str| format!("5 eve member{given} {key}\n");
        assert_eq!(step("", &eve("?9+9"), "9"), None);
        for given in ["?9", "?9+4"] {
            assert!(step("", &eve(given), "9").unwrap().contains("who added"));
        }
        assert!(step("", &eve(""), "7").is_some());
        assert_eq!(step("", &eve("+7"), "7"), None);
        // A yes ends the waiting and not this.
        assert_eq!(step(&eve("?9+9"), &eve("+9"), "4"), None);
        assert!(step(&eve("?9+9"), &eve(""), "4").is_some());
        // Another's key, and one's own.
        let new = |given: &str| line("5", "eve", &format!("member{given}"));
        assert!(step(&eve("+7"), &new("?9+7"), "9").is_some());
        assert_eq!(step(&eve("+7"), &new("?9+7,9"), "9"), None);
        assert_eq!(step(&eve("+9"), &new("+9"), "5"), None);
        assert!(step(&eve("+9"), &new(""), "5").is_some());
    }

    #[test]
    fn the_ownership_is_offered_and_then_taken() {
        let of = |lines: &[&str]| read(&lines.concat()).unwrap();
        let (ada, cy) = (line("7", "ada", "owner"), line("9", "cy", "admin"));
        let offered = cy.replace("admin", "admin:owner");
        let taken = [ada.replace("owner", "admin"), cy.replace("admin", "owner")].concat();
        let (now, offer) = (of(&[&ada, &cy]), of(&[&ada, &offered]));
        assert!(refused((&now, &[]), &of(&[&taken]), "9").is_some());
        assert!(refused((&now, &[]), &of(&[&taken]), "7").is_some());
        assert!(refused((&now, &[]), &offer, "9").is_some());
        assert_eq!(refused((&now, &[]), &offer, "7"), None);
        assert!(refused((&offer, &[]), &of(&[&taken]), "7").is_some());
        assert_eq!(refused((&offer, &[]), &of(&[&taken]), "9"), None);
        // An offer to another ends with it, else that one could take the ownership later.
        let fay = "4 fay admin:owner\n";
        let two = of(&[&ada, &offered, fay]);
        assert!(refused((&two, &[]), &of(&[&taken, fay]), "9").is_some());
        assert_eq!(
            refused((&two, &[]), &of(&[&taken, "4 fay admin\n"]), "9"),
            None
        );
        let more = of(&[&taken, "5 eve admin\n"]);
        assert!(refused((&offer, &[]), &more, "9").is_some());
        assert_eq!(
            told(&now, &of(&[&ada, &cy, "5 eve approver:notes\n"]), "cy"),
            ["cy made eve an approver of notes"]
        );
    }
}
