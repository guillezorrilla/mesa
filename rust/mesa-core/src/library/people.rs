//! The list of a Company library's people: a line each of the account at the git host (its lasting id,
//! then its name), the role, and the public key their approvals are signed with. The first version
//! holds one in the file `people`, and each change of roles a whole new one (role_marks.rs).

use crate::library::roles::{self, PARTS, Part, Right, Role};
use crate::library::signature::{Key, key};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// The host's id of the account, which a new name does not change.
    pub id: String,
    pub login: String,
    pub role: Role,
    /// What an Approver may approve; every part for the other roles.
    pub parts: Vec<Part>,
    /// An admin to whom the owner offered the ownership, `admin:owner`.
    pub offered: bool,
    /// Who gave the role while nobody else has confirmed it, by their ids, and who gave them theirs
    /// so: `approver?9`. None of them may confirm it, and until someone does, this person approves
    /// and confirms nothing.
    pub unconfirmed: Vec<String>,
    pub key: Option<Key>,
}

impl Person {
    pub fn may(&self, right: Right) -> bool {
        let waits = matches!(right, Right::Approve(_) | Right::Settings | Right::Confirm);
        roles::may(self.role, &self.parts, right) && !(waits && !self.unconfirmed.is_empty())
    }
}

/// Everyone; the words for a list that does not read, names an account or key twice, or has not
/// exactly one owner, with a key.
pub fn read(text: &str) -> Result<Vec<Person>, String> {
    let mut found: Vec<Person> = Vec::new();
    for line in text.split('\n').filter(|l| !l.is_empty()) {
        let person = person(line).ok_or_else(|| {
            let shown: String = line.escape_debug().take(60).collect();
            format!("the list of people holds a line that does not read: {shown}")
        })?;
        if found.iter().any(|p| {
            p.id == person.id
                || p.login.eq_ignore_ascii_case(&person.login)
                || (p.key.is_some() && p.key == person.key)
        }) {
            return Err(format!("the list of people names {} twice", person.login));
        }
        found.push(person);
    }
    let owners: Vec<&Person> = found.iter().filter(|p| p.role == Role::Owner).collect();
    if !matches!(owners[..], [Person { key: Some(_), .. }]) {
        return Err("the list of people has not one owner with a key".into());
    }
    Ok(found)
}

fn person(line: &str) -> Option<Person> {
    let fields: Vec<&str> = line.split(' ').collect();
    let (id, login, role, signed) = match fields[..] {
        [id, login, role] => (id, login, role, None),
        [id, login, role, kind, encoded] => (id, login, role, Some(key(kind, encoded)?)),
        _ => return None,
    };
    (plain(id) && plain(login)).then_some(())?;
    let (role, unconfirmed) = match role.split_once('?') {
        Some((role, by)) => (role, by.split(',').map(str::to_owned).collect()),
        None => (role, Vec::new()),
    };
    let word = role;
    let all = PARTS.to_vec();
    let (role, parts) = match role.split_once(':').unwrap_or((role, "")) {
        ("owner", "") => (Role::Owner, all),
        ("admin", "" | "owner") => (Role::Admin, all),
        ("approver", "") => (Role::Approver, all),
        ("member", "") => (Role::Member, all),
        ("approver", parts) => (
            Role::Approver,
            parts
                .split(',')
                .map(|word| PARTS.into_iter().find(|p| p.word() == word))
                .collect::<Option<Vec<_>>>()?,
        ),
        _ => return None,
    };
    let offered = word == "admin:owner";
    let waits = matches!(role, Role::Admin | Role::Approver) && !offered;
    let fine = unconfirmed.is_empty() || (waits && unconfirmed.iter().all(|by| plain(by)));
    // A Member's key would be one that somebody set before the role was given: it comes with the role.
    let fine = fine && (role != Role::Member || signed.is_none());
    // One way to write each role: no colon with nothing after it.
    (fine && !word.ends_with(':')).then_some(Person {
        id: id.into(),
        login: login.into(),
        role,
        parts,
        offered,
        unconfirmed,
        key: signed,
    })
}

fn plain(word: &str) -> bool {
    !word.is_empty()
        && word.len() <= 100
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:{}".contains(&b))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::library::signature::touch::Touch;

    pub(crate) fn line(id: &str, login: &str, role: &str) -> String {
        format!("{id} {login} {role} {}\n", Touch::new().text())
    }

    #[test]
    fn each_account_and_key_is_there_once_and_there_is_one_owner() {
        let ada = line("7", "ada", "owner");
        let all = read(&format!(
            "{ada}{}8 bo member\n",
            line("9", "cy", "approver:skills,notes")
        ));
        let all = all.unwrap();
        assert_eq!(all[1].parts, [Part::Skills, Part::Notes]);
        let waiting = read(&format!("{ada}8 bo approver:notes?9,5\n")).unwrap();
        assert_eq!(waiting[1].unconfirmed, ["9", "5"]);
        assert!(!waiting[1].may(Right::Approve(Part::Notes)) && waiting[1].may(Right::Propose));
        assert_eq!((all[2].role, all[2].key.is_none()), (Role::Member, true));
        for bad in [
            String::new(),
            "7 ada owner\n".into(),
            line("9", "cy", "admin"),
            format!("{ada}{}", line("9", "cy", "owner")),
            format!("{ada}{}", line("7", "bo", "approver")),
            format!("{ada}8 Ada member\n"),
            format!("{ada}{}", ada.replace("7 ada owner", "8 eve admin")),
            format!("{ada}8 bo boss\n"),
            format!("{ada}8 bo approver:\n"),
            format!("{ada}8 bo admin:skills\n"),
            format!("{ada}8 bo member:owner\n"),
            format!("{ada}8 bo member?9\n"),
            format!("{ada}{}", line("8", "bo", "member")),
            format!("{ada}8 bo approver?\n"),
            format!("{ada}8 bo approver?9,\n"),
            format!("{ada}8 bo admin:owner?9\n"),
            ada.replace("owner", "owner?9"),
            format!("{ada}8 bo member ssh-ed25519 AAAA\n"),
            format!("{ada}8 bo member \n"),
            format!("{ada}8 bo member\r\n"),
        ] {
            assert!(read(&bad).is_err(), "{bad}");
        }
    }
}
