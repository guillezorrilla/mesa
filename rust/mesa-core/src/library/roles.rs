//! Who may do what in a Company library: the one table the app, the CLI and each Mac's check read.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Approver,
    Member,
}

/// A part of the library an Approver may be limited to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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
    /// Invite and remove people, and change their roles.
    People,
    Settings,
}

use Role::{Admin, Approver, Member};

pub const PARTS: [Part; 3] = [Part::Skills, Part::Bots, Part::Notes];
/// The table: each right, in words, and the roles that have it.
const TABLE: [(Right, &str, &[Role]); 7] = [
    (Right::Use, "use what is shared", &[Admin, Approver, Member]),
    (
        Right::Propose,
        "propose a change",
        &[Admin, Approver, Member],
    ),
    (
        Right::Approve(Part::Skills),
        "approve Skills",
        &[Admin, Approver],
    ),
    (
        Right::Approve(Part::Bots),
        "approve bots",
        &[Admin, Approver],
    ),
    (
        Right::Approve(Part::Notes),
        "approve notes",
        &[Admin, Approver],
    ),
    (Right::People, "change people and their roles", &[Admin]),
    (Right::Settings, "change the library's settings", &[Admin]),
];

impl Role {
    pub fn word(self) -> &'static str {
        match self {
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
    let (what, roles) = row.map_or(("do this", &[Admin][..]), |(_, what, roles)| {
        (*what, *roles)
    });
    let who: Vec<String> = roles.iter().map(|r| format!("an {}", r.word())).collect();
    let part = match right {
        Right::Approve(part) => format!(" of {}", part.word()),
        _ => String::new(),
    };
    format!("only {}{part} may {what}", who.join(" or ")).replace("an member", "a member")
}

/// The right a change of the file `path` needs from who approves it.
pub fn needed(path: &str) -> Right {
    match path.split('/').next() {
        Some("skills") => Right::Approve(Part::Skills),
        Some("bots") => Right::Approve(Part::Bots),
        Some("vault") => Right::Approve(Part::Notes),
        Some("people" | "CODEOWNERS") => Right::People,
        _ => Right::Settings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_role_has_its_rights() {
        for (right, _, _) in TABLE {
            assert!(may(Admin, &[], right), "{right:?}");
            let member = matches!(right, Right::Use | Right::Propose);
            assert_eq!(may(Member, &PARTS, right), member, "{right:?}");
        }
        assert!(may(Approver, &[Part::Skills], Right::Approve(Part::Skills)));
        assert!(!may(Approver, &[Part::Skills], Right::Approve(Part::Notes)));
        assert!(!may(Approver, &PARTS, needed("people")));
        assert!(!may(Approver, &PARTS, needed("library.yaml")));
        assert_eq!(
            refusal(needed("skills/a/SKILL.md")),
            "only an admin or an approver of skills may approve Skills"
        );
    }
}
