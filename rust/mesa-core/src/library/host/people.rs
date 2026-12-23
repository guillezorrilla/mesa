//! Who may open a Company library's repository at its host, and the public keys people sent there: set
//! beside the roles, and compared with them, as a role is worth nothing to someone the host keeps out.

use serde_json::{Value, json};

use crate::library::host::access::NAMELESS;
use crate::library::host::{Account, Place, Refusal};
use crate::library::people::Person;
use crate::library::people::roles::Right;
use crate::library::signing::own_key;
use crate::library::signing::signature::Key;

/// The first word of a comment that brings a key.
const KEY: &str = "mesa-library-key";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Can {
    /// An invitation nobody took in time.
    Expired,
    Invited,
    Read,
    Write,
    Admin,
}

impl Can {
    pub fn word(self) -> &'static str {
        match self {
            Can::Expired => "expired",
            Can::Invited => "invited",
            Can::Read => "read",
            Can::Write => "write",
            Can::Admin => "admin",
        }
    }
}

pub struct Access {
    pub account: Account,
    pub can: Can,
    /// The invitation's id, while it is one.
    invitation: Option<u64>,
}

impl Place {
    /// Each row of a list the host gives in pages, as `jq` shapes it.
    pub(super) fn rows(&self, path: &str, jq: &str) -> Result<Vec<Value>, Refusal> {
        let and = if path.contains('?') { '&' } else { '?' };
        let path = self.path(&format!("/{path}{and}per_page=100"));
        let jq = format!(".[] | {jq} | tojson");
        let text = self.host.api(&["--paginate", &path, "--jq", &jq], None)?;
        let read = |line| serde_json::from_str(line).ok();
        let rows: Option<Vec<Value>> = text.lines().map(read).collect();
        rows.ok_or_else(|| self.host.unread())
    }

    /// Everyone the host lets in, or has invited.
    pub fn access(&self) -> Result<Vec<Access>, Refusal> {
        let people = "{id, login, admin: .permissions.admin, push: .permissions.push}";
        let people = self.rows("collaborators", people)?;
        let invited = "{id: .invitee.id, login: .invitee.login, invitation: .id, expired}";
        let invited = self.rows("invitations", invited)?;
        let one = |v: &Value| {
            let invitation = v["invitation"].as_u64();
            let can = match (invitation, &v["admin"], &v["push"]) {
                (Some(_), ..) if v["expired"] == true => Can::Expired,
                (Some(_), ..) => Can::Invited,
                (_, Value::Bool(true), _) => Can::Admin,
                (_, _, Value::Bool(true)) => Can::Write,
                _ => Can::Read,
            };
            let (id, login) = (
                v["id"].as_u64()?.to_string(),
                v["login"].as_str()?.to_owned(),
            );
            Some(Access {
                account: Account {
                    host: self.host,
                    id,
                    login,
                },
                can,
                invitation,
            })
        };
        Ok(people.iter().chain(&invited).filter_map(one).collect())
    }

    /// The rights at the host that go with `person`'s role: an invitation for someone who is not
    /// there yet, which works once and for 7 days.
    pub fn give(&self, person: &Person) -> Result<(), Refusal> {
        let login = self.host.now(&person.id)?.login;
        self.uninvite(&person.id, |can| can == Can::Expired)?;
        let admin = person.role_may(Right::People);
        let body = json!({"permission": if admin { "admin" } else { "push" }});
        let path = self.path(&format!("/collaborators/{login}"));
        self.tell("PUT", &path, Some(&body))?;
        if admin && self.asked(&[&self.path("")], None)?["owner"]["type"] == "User" {
            let said = "a repository of a personal account has no administrator but that account, so nobody else can invite people there";
            return Err(self.host.refusal(said));
        }
        Ok(())
    }

    /// `person` out at the host, looked at after, as a team or the organisation may still let them in.
    pub fn keep_out(&self, person: &Person) -> Result<(), Refusal> {
        self.uninvite(&person.id, |_| true)?;
        let login = match self.host.now(&person.id) {
            // The account is gone, and its rights with it.
            Err(refusal) if refusal.status == Some(404) => return Ok(()),
            found => found?.login,
        };
        let path = self.path(&format!("/collaborators/{login}"));
        self.tell("DELETE", &path, None)?;
        let left = self
            .access()?
            .into_iter()
            .find(|a| a.account.id == person.id);
        if let Some(a) = left {
            let said = format!(
                "{login} still has the right to {} there, by a team or by the organisation's own settings",
                a.can.word()
            );
            return Err(self.host.refusal(said));
        }
        match self.is_invited(&login)? {
            Some(false) => Ok(()),
            Some(true) => Err(self.host.refusal("their invitation is still open")),
            None => Err(self.host.refusal(NAMELESS)),
        }
    }

    fn uninvite(&self, id: &str, which: impl Fn(Can) -> bool) -> Result<(), Refusal> {
        let all = self.access()?;
        let theirs = all.iter().filter(|a| a.account.id == id && which(a.can));
        for invitation in theirs.filter_map(|a| a.invitation) {
            let path = self.path(&format!("/invitations/{invitation}"));
            self.tell("DELETE", &path, None)?;
        }
        Ok(())
    }

    /// This person's public key, left for the admins as a comment on the first version.
    pub fn send_key(&self, start: &str, key: &Key) -> Result<(), Refusal> {
        let path = self.path(&format!("/commits/{start}/comments"));
        let body = json!({"body": format!("{KEY} {}", key.text)});
        self.tell("POST", &path, Some(&body))
    }

    /// The newest key each account sent, by its id. The host says whose comment it is, but its
    /// admins can change one, so the two people compare the key's code.
    pub fn sent_keys(&self, start: &str) -> Result<Vec<(String, Key)>, Refusal> {
        let rows = self.rows(&format!("commits/{start}/comments"), "{id: .user.id, body}")?;
        let one = |v: &Value| {
            let line = v["body"]
                .as_str()?
                .trim()
                .strip_prefix(KEY)?
                .strip_prefix(' ')?;
            Some((v["id"].as_u64()?.to_string(), own_key::public(line)?))
        };
        let mut keys: Vec<(String, Key)> = rows.iter().rev().filter_map(one).collect();
        let mut seen = Vec::new();
        keys.retain(|(id, _)| {
            !seen.contains(id) && {
                seen.push(id.clone());
                true
            }
        });
        Ok(keys)
    }
}

/// Where the host and the roles do not agree, a sentence each.
pub fn differences(people: &[Person], access: &[Access]) -> Vec<Value> {
    let found =
        |login: &str, kind: &str, text: String| json!({"login": login, "kind": kind, "text": text});
    let of = |p: &Person| access.iter().find(|a| a.account.id == p.id).map(|a| a.can);
    let person = |p: &Person| {
        let (login, admin) = (&p.login, p.role_may(Right::People));
        let (kind, text) = match of(p)? {
            Can::Invited => return None,
            Can::Expired => (
                "expired",
                format!("{login}'s invitation ran out. Invite {login} again."),
            ),
            Can::Admin if !admin => (
                "more",
                format!(
                    "{login} can do more on GitHub than here: the role is {} here and administrator there. No Mac accepts more from {login} than the role allows.",
                    p.role.word()
                ),
            ),
            Can::Read | Can::Write if admin => (
                "less",
                format!(
                    "{login} has the role {} here and is no administrator on GitHub, so {login} cannot invite or remove anyone there.",
                    p.role.word()
                ),
            ),
            Can::Read => (
                "less",
                format!("{login} can only read on GitHub, and cannot send a change."),
            ),
            Can::Admin | Can::Write => return None,
        };
        Some(found(login, kind, text))
    };
    let missing = people.iter().filter(|p| of(p).is_none());
    let missing = missing.map(|p| {
        found(
            &p.login,
            "none",
            format!(
                "{0} cannot open the library on GitHub. Invite {0} again.",
                p.login
            ),
        )
    });
    let strangers = access
        .iter()
        .filter(|a| a.can >= Can::Write && !people.iter().any(|p| p.id == a.account.id));
    let strangers = strangers.map(|a| {
        let login = &a.account.login;
        found(login, "unknown", format!("{login} has no role here, and can change the repository on GitHub. No Mac accepts anything from {login}."))
    });
    let there = people.iter().filter_map(person);
    let readers = access
        .iter()
        .filter(|a| a.can == Can::Read && !people.iter().any(|p| p.id == a.account.id));
    let readers: Vec<&str> = readers.map(|a| a.account.login.as_str()).collect();
    let more = (!readers.is_empty()).then(|| {
        let who = readers.join(", ");
        found(
            &who,
            "readers",
            format!(
                "These have no role here, and can read everything in the library on GitHub: {who}."
            ),
        )
    });
    there.chain(missing).chain(strangers).chain(more).collect()
}
