//! Who may change whom (role_change.rs), case by case.

use super::*;
use crate::library::people::read;
use crate::library::people::tests::line;
use crate::library::signing::signature::touch::Touch;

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
    // Declined by who was offered it.
    assert_eq!(refused((&offer, &[]), &now, "9"), None);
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
