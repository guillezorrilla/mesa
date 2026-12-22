//! The git host a Company library lives at: whose account a commit is by. The parts that ask the host
//! for something come with proposing.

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

impl Host {
    /// The id and the name of the account this Mac is signed in to; none when that cannot be told.
    pub fn me(self) -> Option<(String, String)> {
        let Host::GitHub = self;
        let ran = crate::shared::process::run(
            "gh",
            &["api", "user", "--jq", r#""\(.id) \(.login)""#],
            10,
        )?;
        let (id, login) = ran.stdout.trim().split_once(' ').filter(|_| ran.ok)?;
        Some((id.to_owned(), login.to_owned()))
    }

    /// The account id in a commit's author address, as Mesa writes it for a proposal; `None` for
    /// any other address, as nobody can say whose that is.
    pub fn author(self, address: &str) -> Option<String> {
        let Host::GitHub = self;
        let (id, login) = address
            .strip_suffix("@users.noreply.github.com")?
            .split_once('+')?;
        let number = !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
        let account = login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
        (number && account && !login.is_empty()).then(|| id.to_owned())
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

    #[test]
    fn only_a_hosts_own_address_says_who() {
        let who = |a: &str| Host::GitHub.author(a);
        assert_eq!(who("7+ada@users.noreply.github.com").as_deref(), Some("7"));
        for address in [
            "ada@users.noreply.github.com",
            "ada@lantern.example",
            "x+ada@users.noreply.github.com",
            "7+bot[bot]@users.noreply.github.com",
            "7+ada@users.noreply.github.com.evil.example",
        ] {
            assert_eq!(who(address), None, "{address}");
        }
    }
}
