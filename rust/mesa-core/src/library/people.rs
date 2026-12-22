//! The `people` file of a Company library: a line each of the account at the git host (its lasting id,
//! then its name), the role, and the public key their approvals are signed with. A new version's
//! people are compared with the last good one's here, so nobody raises their own role.

use crate::library::roles::{PARTS, Part, Role};
use crate::library::signature::{Key, key};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// The host's id of the account, which a new name does not change.
    pub id: String,
    pub login: String,
    pub role: Role,
    /// What an Approver may approve; every part for the other roles.
    pub parts: Vec<Part>,
    pub key: Option<Key>,
}

/// Everyone; the words for a file that does not read, names an account or key twice, or has no
/// admin who can sign.
pub fn read(text: &str) -> Result<Vec<Person>, String> {
    let mut found: Vec<Person> = Vec::new();
    for line in text.split('\n').filter(|l| !l.is_empty()) {
        let person = person(line).ok_or_else(|| {
            let shown: String = line.escape_debug().take(60).collect();
            format!("people holds a line that does not read: {shown}")
        })?;
        if found.iter().any(|p| {
            p.id == person.id
                || p.login.eq_ignore_ascii_case(&person.login)
                || (p.key.is_some() && p.key == person.key)
        }) {
            return Err(format!("people names {} twice", person.login));
        }
        found.push(person);
    }
    if !found
        .iter()
        .any(|p| p.role == Role::Admin && p.key.is_some())
    {
        return Err("people has no admin with a key".into());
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
    let (role, parts) = match role.split_once(':') {
        None if role == "admin" => (Role::Admin, PARTS.to_vec()),
        None if role == "approver" => (Role::Approver, PARTS.to_vec()),
        None if role == "member" => (Role::Member, PARTS.to_vec()),
        Some(("approver", parts)) => (
            Role::Approver,
            parts
                .split(',')
                .map(|word| PARTS.into_iter().find(|p| p.word() == word))
                .collect::<Option<Vec<_>>>()?,
        ),
        _ => return None,
    };
    Some(Person {
        id: id.into(),
        login: login.into(),
        role,
        parts,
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

/// Why the account `author` may not have written the change from `before` to `after`, whoever
/// approved it. An admin may change anyone but themselves; anyone else only their own line, their
/// key. While there is one admin, who could get nobody approved, a new person may ask for a role
/// with a line of their own: that admin's approval makes it two people.
pub fn refused_change(before: &[Person], after: &[Person], author: &str) -> Option<String> {
    let of = |all: &[Person]| all.iter().find(|p| p.id == author).cloned();
    let (was, is) = (of(before), of(after));
    let others = |all: &[Person]| -> Vec<Person> {
        let mut rest: Vec<Person> = all.iter().filter(|p| p.id != author).cloned().collect();
        rest.sort_by(|a, b| a.id.cmp(&b.id));
        rest
    };
    let one_admin = before.iter().filter(|p| p.role == Role::Admin).count() == 1;
    let admin = was.as_ref().is_some_and(|p| p.role == Role::Admin);
    if !admin && others(before) != others(after) {
        return Some(crate::library::roles::refusal(
            crate::library::roles::Right::People,
        ));
    }
    match (was, is) {
        (Some(was), Some(is)) if was.role != is.role || was.parts != is.parts => {
            Some(format!("{} changed their own role", is.login))
        }
        (None, Some(is)) if is.role != Role::Member && !one_admin => {
            Some(format!("{} gave themselves a role", is.login))
        }
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::library::signature::touch::Touch;

    pub(crate) fn line(id: &str, login: &str, role: &str) -> String {
        format!("{id} {login} {role} {}\n", Touch::new().text())
    }

    #[test]
    fn each_account_and_key_is_there_once() {
        let ada = line("7", "ada", "admin");
        let all = read(&format!(
            "{ada}{}8 bo member\n",
            line("9", "cy", "approver:skills,notes")
        ));
        let all = all.unwrap();
        assert_eq!(all[1].parts, [Part::Skills, Part::Notes]);
        assert_eq!((all[2].role, all[2].key.is_none()), (Role::Member, true));
        for bad in [
            String::new(),
            "8 bo admin\n".into(),
            line("9", "cy", "approver"),
            format!("{ada}{}", line("7", "bo", "member")),
            format!("{ada}8 Ada member\n"),
            format!("{ada}{}", ada.replace("7 ada", "8 eve")),
            format!("{ada}8 bo owner\n"),
            format!("{ada}8 bo approver:\n"),
            format!("{ada}8 bo admin:skills\n"),
            format!("{ada}8 bo member ssh-ed25519 AAAA\n"),
            format!("{ada}8 bo member \n"),
            format!("{ada}8 bo member\r\n"),
        ] {
            assert!(read(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn nobody_raises_their_own_role() {
        let of = |lines: &[&str]| read(&lines.concat()).unwrap();
        let (ada, cy) = (line("7", "ada", "admin"), line("9", "cy", "admin"));
        let bo = "8 bo member\n";
        let boss = line("8", "bo", "admin");
        let two = of(&[&ada, &cy, bo]);
        assert_eq!(refused_change(&two, &of(&[&ada, &cy, &boss]), "7"), None);
        assert!(refused_change(&two, &of(&[&ada, &cy, &boss]), "8").is_some());
        assert!(refused_change(&two, &of(&[&ada, bo]), "8").is_some());
        assert_eq!(refused_change(&two, &of(&[&ada, bo]), "7"), None);
        let keyed = line("8", "bo", "member");
        assert_eq!(refused_change(&two, &of(&[&ada, &cy, &keyed]), "8"), None);
        // A stranger may ask to be a member, and for more only of a lone admin.
        let asks = line("5", "eve", "admin");
        assert!(refused_change(&two, &of(&[&ada, &cy, bo, &asks]), "5").is_some());
        assert_eq!(
            refused_change(&two, &of(&[&ada, &cy, bo, "5 eve member\n"]), "5"),
            None
        );
        assert_eq!(refused_change(&of(&[&ada]), &of(&[&ada, &asks]), "5"), None);
        assert!(refused_change(&of(&[&ada, bo]), &of(&[&ada, &boss]), "8").is_some());
    }
}
