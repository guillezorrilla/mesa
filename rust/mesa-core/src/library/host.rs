//! The git host a Company library lives at: its address, and whose account this Mac is
//! signed in to there.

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
    /// The id of the account this Mac is signed in to; none when that cannot be told.
    pub fn me(self) -> Option<String> {
        let Host::GitHub = self;
        let ran = crate::shared::process::run("gh", &["api", "user", "--jq", ".id"], 10)?;
        let id = ran.stdout.trim();
        (ran.ok && !id.is_empty()).then(|| id.to_owned())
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
