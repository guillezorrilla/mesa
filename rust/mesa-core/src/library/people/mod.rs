//! The list of a Company library's people: a line each of the account at the git host (its lasting id,
//! then its name), the role, and the public key they sign proposals and approvals with. The first version
//! holds one in the file `people`, and each change of roles a whole new one (role_marks.rs).

pub(crate) mod access;
pub(crate) mod desk;
pub(crate) mod list;
pub(crate) mod role_change;
pub(crate) mod role_marks;
pub(crate) mod roles;
pub(crate) mod staff;

use crate::library::host::Account;
use crate::library::people::roles::{PARTS, Part, Right, Role};
use crate::library::signing::signature::{Key, key};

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
    /// Who added this person, gave the role or set the key while nobody else has confirmed it, by
    /// their ids, and who gave them theirs so: `approver?9`. Until someone else does, this person
    /// approves and confirms nothing.
    pub unconfirmed: Vec<String>,
    /// Everyone who ever added this person or set their key, `member+9`, which a yes does not end:
    /// none of them but the owner approves what this person proposes.
    pub added: Vec<String>,
    pub key: Option<Key>,
}

impl Person {
    /// Someone new with `role`, whom nobody has added yet.
    pub fn new(account: Account, role: Role, parts: Vec<Part>) -> Person {
        Person {
            id: account.id,
            login: account.login,
            role,
            parts,
            offered: false,
            unconfirmed: Vec::new(),
            added: Vec::new(),
            key: None,
        }
    }

    pub fn confirmed(self) -> Person {
        Person {
            unconfirmed: Vec::new(),
            ..self
        }
    }

    /// The words of the parts an Approver is limited to, none for whoever has no limit.
    pub fn limit(&self) -> Option<Vec<&'static str>> {
        let limited = self.role == Role::Approver && self.parts.len() < PARTS.len();
        limited.then(|| self.parts.iter().map(|part| part.word()).collect())
    }

    /// What the role allows, whoever has to confirm it still.
    pub fn role_may(&self, right: Right) -> bool {
        roles::may(self.role, &self.parts, right)
    }

    pub fn may(&self, right: Right) -> bool {
        let waits = matches!(right, Right::Approve(_) | Right::Settings | Right::Confirm);
        self.role_may(right) && !(waits && !self.unconfirmed.is_empty())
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

/// The first version's list, which the owner alone wrote: it says so of everyone in it.
pub fn first(text: &str) -> Result<Vec<Person>, String> {
    let all = read(text)?;
    let owner = all.iter().find(|p| p.role == Role::Owner);
    let owner: Vec<String> = owner.iter().map(|p| p.id.clone()).collect();
    match all
        .iter()
        .find(|p| p.role != Role::Owner && p.added != owner)
    {
        Some(p) => Err(format!(
            "the first list of people does not say who added {}",
            p.login
        )),
        None => Ok(all),
    }
}

/// The list that `read` reads as `people`.
pub fn written(people: &[Person]) -> String {
    let ids = |mark: &str, ids: &[String]| match ids {
        [] => String::new(),
        ids => format!("{mark}{}", ids.join(",")),
    };
    let line = |p: &Person| {
        let part = match p.role {
            Role::Admin if p.offered => ":owner".into(),
            _ => p
                .limit()
                .map_or(String::new(), |parts| format!(":{}", parts.join(","))),
        };
        let (role, waits, added) = (p.role.word(), &p.unconfirmed, &p.added);
        let key = p.key.iter().map(|k| format!(" {}", k.text));
        let (waits, added) = (ids("?", waits), ids("+", added));
        let key: String = key.collect();
        format!("{} {} {role}{part}{waits}{added}{key}\n", p.id, p.login)
    };
    people.iter().map(line).collect()
}

fn person(line: &str) -> Option<Person> {
    let fields: Vec<&str> = line.split(' ').collect();
    let (id, login, role, signed) = match fields[..] {
        [id, login, role] => (id, login, role, None),
        [id, login, role, kind, encoded] => (id, login, role, Some(key(kind, encoded)?)),
        _ => return None,
    };
    (plain(id) && plain(login)).then_some(())?;
    let (role, added) = with_ids(role, '+')?;
    let (role, unconfirmed) = with_ids(role, '?')?;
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
    let waits = role != Role::Owner && !offered;
    let fine = unconfirmed.is_empty() || waits;
    // One way to write each role: no colon with nothing after it.
    (fine && !word.ends_with(':')).then_some(Person {
        id: id.into(),
        login: login.into(),
        role,
        parts,
        offered,
        unconfirmed,
        added,
        key: signed,
    })
}

/// `word` before `mark`, and the account ids after it, none without the mark.
fn with_ids(word: &str, mark: char) -> Option<(&str, Vec<String>)> {
    let Some((word, ids)) = word.split_once(mark) else {
        return Some((word, Vec::new()));
    };
    let ids: Vec<String> = ids.split(',').map(str::to_owned).collect();
    ids.iter().all(|id| plain(id)).then_some((word, ids))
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
    use crate::library::signing::signature::touch::Touch;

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
        let lines = format!("{ada}9 cy admin:owner+7\n8 bo approver:notes?9,5+9\n5 eve member\n");
        assert_eq!(written(&read(&lines).unwrap()), lines);
        let both = read(&format!("{ada}8 bo member?9,5+9,5,4\n")).unwrap();
        assert_eq!(both[1].unconfirmed, ["9", "5"]);
        assert_eq!(both[1].added, ["9", "5", "4"]);
        assert!(first(&format!("{ada}8 bo member+7\n")).is_ok());
        for by in ["", "+9", "+7,9"] {
            assert!(first(&format!("{ada}8 bo member{by}\n")).is_err());
        }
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
            format!("{ada}8 bo approver?\n"),
            format!("{ada}8 bo approver?9,\n"),
            format!("{ada}8 bo member+\n"),
            format!("{ada}8 bo member+9?9\n"),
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
