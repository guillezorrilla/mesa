//! The git host a Company library lives at: its address, its API through the person's own sign-in, and
//! the accounts there.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    GitHub,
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
    let path = [
        "https://github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
    ]
    .iter()
    .find_map(|start| url.strip_prefix(start))
    .ok_or("a company library is at GitHub (https://github.com/<company>/<name>)")?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let path = path.strip_suffix(".git").unwrap_or(path);
    match path.split_once('/') {
        Some((owner, name)) if crate::tickets::github::is_repo_name(path) => Ok(Place {
            host: Host::GitHub,
            owner: owner.into(),
            name: name.into(),
        }),
        _ => Err("a company library's address names its owner and its repository".into()),
    }
}

/// An account at the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    /// Its lasting id.
    pub id: String,
    pub login: String,
}

impl Account {
    /// The address of its own that GitHub gives each account, which names nobody's mail.
    pub fn address(&self) -> String {
        format!("{}+{}@users.noreply.github.com", self.id, self.login)
    }
}

/// Why the host did not do what it was asked.
#[derive(Debug)]
pub struct Refusal {
    /// The HTTP status, when the host answered.
    pub status: Option<u16>,
    pub said: String,
}

impl Refusal {
    pub fn unread() -> Refusal {
        Refusal {
            status: None,
            said: "GitHub's answer does not read".into(),
        }
    }
}

impl Host {
    /// What the host's API answers to `args`, `body` sent with it.
    pub fn api(self, args: &[&str], body: Option<&Value>) -> Result<String, Refusal> {
        let Host::GitHub = self;
        let input: &[&str] = if body.is_some() {
            &["--input", "-"]
        } else {
            &[]
        };
        let args = [&["api"], args, input].concat();
        let body = body.map(Value::to_string).unwrap_or_default();
        let ran = crate::shared::process::run_input("gh", &args, 30, Some(body.as_bytes()));
        let refusal = |said: &str| {
            let said: String = crate::shared::untrusted::clean(said)
                .chars()
                .take(300)
                .collect();
            let status = said
                .split_once("(HTTP ")
                .and_then(|(_, s)| s.get(..3)?.parse().ok());
            Refusal { status, said }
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
            Some(Account { id, login })
        });
        read.ok_or_else(Refusal::unread)
    }

    /// The account this Mac is signed in to.
    pub fn me(self) -> Result<Account, Refusal> {
        self.account("user")
    }

    /// The account with the lasting id `id`, by the name it has now.
    pub fn now(self, id: &str) -> Result<Account, Refusal> {
        let found = self.account(&format!("user/{id}"))?;
        if found.id == id {
            Ok(found)
        } else {
            Err(Refusal::unread())
        }
    }

    /// The account with the name `login`.
    pub fn named(self, login: &str) -> Result<Account, Refusal> {
        let plain = login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if login.is_empty() || !plain {
            let said = format!("{} is not a GitHub name", login.escape_debug());
            return Err(Refusal {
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
    fn an_address_names_a_place_at_github() {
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
