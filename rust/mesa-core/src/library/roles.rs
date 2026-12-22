//! Who may do what in a Company library: the one table the app, the CLI and each Mac's check read.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Exactly one: who started the library, or whom the last owner handed it to.
    Owner,
    Admin,
    Approver,
    Member,
}

/// A part of the library an Approver may be limited to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Skills,
    Bots,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Right {
    Use,
    Propose,
    Approve(Part),
    /// Invite and remove people, and make them approvers or admins.
    People,
    /// Say yes to someone whom another admin added, gave a role or set the key of.
    Confirm,
    /// Remove or lower an admin, and hand the ownership on.
    Admins,
    Settings,
}

use Role::{Admin, Approver, Member, Owner};

pub const PARTS: [Part; 3] = [Part::Skills, Part::Bots, Part::Notes];
/// The table: each right, in words, and the roles that have it.
const TABLE: [(Right, &str, &[Role]); 9] = [
    (
        Right::Use,
        "use what is shared",
        &[Owner, Admin, Approver, Member],
    ),
    (
        Right::Propose,
        "propose a change",
        &[Owner, Admin, Approver, Member],
    ),
    (
        Right::Approve(Part::Skills),
        "approve Skills",
        &[Owner, Admin, Approver],
    ),
    (
        Right::Approve(Part::Bots),
        "approve bots",
        &[Owner, Admin, Approver],
    ),
    (
        Right::Approve(Part::Notes),
        "approve notes",
        &[Owner, Admin, Approver],
    ),
    (
        Right::People,
        "invite or remove people and change their roles",
        &[Owner, Admin],
    ),
    (
        Right::Confirm,
        "confirm someone an admin added",
        &[Owner, Admin],
    ),
    (
        Right::Admins,
        "remove or lower an admin or hand the ownership on",
        &[Owner],
    ),
    (
        Right::Settings,
        "change the library's settings",
        &[Owner, Admin],
    ),
];

impl Role {
    pub fn word(self) -> &'static str {
        match self {
            Owner => "owner",
            Admin => "admin",
            Approver => "approver",
            Member => "member",
        }
    }
}

impl Part {
    pub fn word(self) -> &'static str {
        match self {
            Part::Skills => "skills",
            Part::Bots => "bots",
            Part::Notes => "notes",
        }
    }
}

/// Whether `role`, an Approver's limited to `parts`, has `right`.
pub fn may(role: Role, parts: &[Part], right: Right) -> bool {
    let listed = TABLE
        .iter()
        .any(|(r, _, roles)| *r == right && roles.contains(&role));
    listed
        && match right {
            Right::Approve(part) if role == Approver => parts.contains(&part),
            _ => true,
        }
}

/// Why someone without `right` is refused: who may do it.
pub fn refusal(right: Right) -> String {
    let row = TABLE.iter().find(|(r, _, _)| *r == right);
    let (what, roles) = row.map_or(("do this", &[Owner][..]), |(_, what, roles)| {
        (*what, *roles)
    });
    let article = |r: &Role| match r {
        Owner => "the owner".to_owned(),
        Member => "a member".to_owned(),
        _ => format!("an {}", r.word()),
    };
    let who: Vec<String> = roles.iter().map(article).collect();
    let part = match right {
        Right::Approve(part) => format!(" of {}", part.word()),
        _ => String::new(),
    };
    format!("only {}{part} may {what}", who.join(" or "))
}

/// The right a change of the file `path` needs from who approves it; none for `people`, which nobody
/// changes in a version: roles change by marks of their own (role_marks.rs).
pub fn needed(path: &str) -> Option<Right> {
    match path.split('/').next() {
        Some("skills") => Some(Right::Approve(Part::Skills)),
        Some("bots") => Some(Right::Approve(Part::Bots)),
        Some("vault") => Some(Right::Approve(Part::Notes)),
        Some("people") => None,
        _ => Some(Right::Settings),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_role_has_its_rights() {
        for (right, _, _) in TABLE {
            assert!(may(Owner, &[], right), "{right:?}");
            assert_eq!(may(Admin, &[], right), right != Right::Admins, "{right:?}");
            let member = matches!(right, Right::Use | Right::Propose);
            assert_eq!(may(Member, &PARTS, right), member, "{right:?}");
        }
        assert!(may(Approver, &[Part::Skills], Right::Approve(Part::Skills)));
        assert!(!may(Approver, &[Part::Skills], Right::Approve(Part::Notes)));
        assert!(!may(Approver, &PARTS, Right::People));
        assert!(!may(Approver, &PARTS, Right::Settings));
        assert_eq!(
            refusal(Right::Approve(Part::Skills)),
            "only the owner or an admin or an approver of skills may approve Skills"
        );
    }
}
