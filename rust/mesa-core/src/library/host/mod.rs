//! The git host a Company library lives at: its address, its API through the person's own sign-in, and
//! the accounts there.

pub(crate) mod access;
pub(crate) mod bitbucket;
mod bitbucket_approvals;
pub(crate) mod merges;
pub(crate) mod people;
pub(crate) mod proposals;
pub(crate) mod rules;

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    GitHub,
    Bitbucket,
}

/// A repository address in its parts: the host, who owns the repository there, and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub host: Host,
    pub owner: String,
    pub name: String,
}

/// The place `url` names, or why no library can be there.
pub fn place(url: &str) -> Result<Place, String> {
    let (url, _) = crate::projects::clone::repository_url(url)?;
    let path = |host: Host| {
        let site = host.site();
        let [https, ssh] = ["https://", "ssh://git@"].map(|start| format!("{start}{site}/"));
        let starts = [https, ssh, format!("git@{site}:")];
        let path = starts.iter().find_map(|start| url.strip_prefix(start))?;
        Some((host, path))
    };
    let found = path(Host::GitHub).or_else(|| path(Host::Bitbucket));
    let (host, path) = found.ok_or(
        "a company library is at GitHub or Bitbucket (https://github.com/<company>/<name>)",
    )?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let path = path.strip_suffix(".git").unwrap_or(path);
    match path.split_once('/') {
        Some((owner, name)) if crate::tickets::github::is_repo_name(path) => Ok(Place {
            host,
            owner: owner.into(),
            name: name.into(),
        }),
        _ => Err("a company library's address names its owner and its repository".into()),
    }
}

/// An account at the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub host: Host,
    /// Its lasting id.
    pub id: String,
    pub login: String,
}

impl Account {
    /// An address for its commits which names nobody's mail: the one GitHub gives each account, or
    /// one that is nowhere, as Bitbucket gives none.
    pub fn address(&self) -> String {
        match self.host {
            Host::GitHub => format!("{}+{}@users.noreply.github.com", self.id, self.login),
            Host::Bitbucket => {
                let id = self.id.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
                format!("{id}@bitbucket.invalid")
            }
        }
    }
}

/// Why the host did not do what it was asked.
#[derive(Debug)]
pub struct Refusal {
    pub host: Host,
    /// The HTTP status, when the host answered.
    pub status: Option<u16>,
    pub said: String,
}

/// A text of the host's answer, as a line may show it.
pub(super) fn clean(text: &Value) -> String {
    crate::shared::text::untrusted::clean(text.as_str().unwrap_or_default())
}

/// Whether an account at GitHub can have the name `login`: letters, digits and hyphens, and for one that
/// a company manages an underscore and the company's short name after it.
fn is_login(login: &str) -> bool {
    let (name, company) = match login.split_once('_') {
        Some((name, company)) => (name, Some(company)),
        None => (login, None),
    };
    let plain = |b: u8| b.is_ascii_alphanumeric();
    !name.is_empty()
        && name.bytes().all(|b| plain(b) || b == b'-')
        && company.is_none_or(|short| !short.is_empty() && short.bytes().all(plain))
}

impl Host {
    /// What the host did not do, in words that came with no HTTP status.
    pub fn refusal(self, said: impl Into<String>) -> Refusal {
        Refusal {
            host: self,
            status: None,
            said: said.into(),
        }
    }

    /// What is known when the host answers as if a library were not there: it does not say why.
    pub fn unseen(self) -> String {
        let name = self.name();
        format!(
            "{name} does not show the library to your account. You may have no access, or no longer have it, or an invitation at {name} may still wait for you to accept it. Ask whoever invited you to the library."
        )
    }

    pub fn unread(self) -> Refusal {
        self.refusal(format!("{}'s answer does not read", self.name()))
    }

    /// The host of the library at `url`.
    pub fn of(url: &str) -> Host {
        place(url).map_or(Host::GitHub, |at| at.host)
    }

    /// As people call it.
    pub fn name(self) -> &'static str {
        match self {
            Host::GitHub => "GitHub",
            Host::Bitbucket => "Bitbucket",
        }
    }

    pub fn site(self) -> &'static str {
        match self {
            Host::GitHub => "github.com",
            Host::Bitbucket => "bitbucket.org",
        }
    }

    /// What GitHub's API answers to `args`, `body` sent with it.
    pub fn api(self, args: &[&str], body: Option<&Value>) -> Result<String, Refusal> {
        if self != Host::GitHub {
            return Err(Host::GitHub.refusal("signed approvals are for a library at GitHub"));
        }
        let input: &[&str] = if body.is_some() {
            &["--input", "-"]
        } else {
            &[]
        };
        let args = [&["api"], args, input].concat();
        let body = body.map(Value::to_string).unwrap_or_default();
        let ran = crate::shared::process::run_input("gh", &args, 30, Some(body.as_bytes()));
        let refusal = |said: &str| {
            let said = crate::shared::text::untrusted::cut_at_word(said, 300);
            let status = said
                .split_once("(HTTP ")
                .and_then(|(_, s)| s.get(..3)?.parse().ok());
            Refusal {
                host: self,
                status,
                said,
            }
        };
        match ran {
            None => Err(refusal("GitHub's gh tool did not answer")),
            Some(ran) if ran.ok => Ok(ran.stdout),
            Some(ran) => Err(refusal(ran.detail().unwrap_or_default())),
        }
    }

    fn account(self, path: &str) -> Result<Account, Refusal> {
        let text = self.api(&[path], None)?;
        let read: Option<Value> = serde_json::from_str(&text).ok();
        let read = read.and_then(|v| {
            let id = v["id"].as_u64()?.to_string();
            let login = v["login"].as_str()?.to_owned();
            Some(Account {
                host: self,
                id,
                login,
            })
        });
        read.ok_or_else(|| self.unread())
    }

    /// The account this Mac is signed in to.
    pub fn me(self) -> Result<Account, Refusal> {
        match self {
            Host::GitHub => self.account("user"),
            Host::Bitbucket => crate::library::host::bitbucket::me(),
        }
    }

    /// The account with the lasting id `id`, by the name it has now.
    pub fn now(self, id: &str) -> Result<Account, Refusal> {
        let found = self.account(&format!("user/{id}"))?;
        if found.id == id {
            Ok(found)
        } else {
            Err(self.unread())
        }
    }

    /// The account with the name `login`.
    pub fn named(self, login: &str) -> Result<Account, Refusal> {
        if !is_login(login) {
            let said = format!("{} is not a GitHub name", login.escape_debug());
            return Err(Refusal {
                host: Host::GitHub,
                status: Some(404),
                said,
            });
        }
        self.account(&format!("users/{login}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_names_a_place_at_a_host() {
        for url in [
            "https://github.com/lantern-cove/library",
            "https://github.com/lantern-cove/library.git",
            "git@github.com:lantern-cove/library.git",
        ] {
            let found = place(url).unwrap();
            assert_eq!(
                (found.owner, found.name),
                ("lantern-cove".into(), "library".into())
            );
        }
        for url in [
            "https://bitbucket.org/lantern-cove/library",
            "git@bitbucket.org:lantern-cove/library.git",
        ] {
            assert_eq!(place(url).unwrap().host, Host::Bitbucket);
        }
        for url in [
            "https://bitbucket.org.evil.example/a/b",
            "https://github.com.evil.example/a/b",
            "https://example.com/a/b",
            "https://github.com/a",
            "https://github.com/a/b/c",
            "https://github.com/a/..",
            "--upload-pack=x",
            "/etc",
        ] {
            assert!(place(url).is_err(), "{url}");
        }
    }
}
