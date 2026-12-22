//! `mesa://library#...`: the repository's address, the first version's commit id and the company's name.
//! It holds no secret and gives no access, and a stranger can make one too.

use serde_json::json;

const LINK: &str = "mesa://library#";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    pub url: String,
    pub start: String,
    pub name: String,
}

impl Invitation {
    pub fn link(&self) -> String {
        let body = json!({"v": 1, "url": self.url, "start": self.start, "name": self.name});
        let body = crate::shared::base64url::encode(body.to_string().as_bytes());
        format!("{LINK}{body}")
    }

    pub fn read(link: &str) -> Result<Invitation, String> {
        let bad = "this is not an invitation to a company library";
        let body = link.trim().strip_prefix(LINK).ok_or(bad)?;
        let bytes = crate::shared::base64url::decode(body).ok_or(bad)?;
        let read: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| bad)?;
        if read["v"] != 1 {
            return Err("this invitation is newer than this Mesa; update Mesa".into());
        }
        let text = |key: &str| read[key].as_str().unwrap_or_default().to_owned();
        let (url, start) = (text("url"), text("start"));
        crate::library::host::place(&url)?;
        let commit = start.len() == 40
            && start
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !commit {
            return Err(bad.into());
        }
        let name = crate::shared::untrusted::clean(&text("name"));
        Ok(Invitation {
            url,
            start,
            name: name.chars().take(60).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invitation_reads_back_and_a_bad_one_is_refused() {
        let invitation = Invitation {
            url: "https://github.com/lantern-cove/library".into(),
            start: "a".repeat(40),
            name: "Lantern Cove".into(),
        };
        assert_eq!(Invitation::read(&invitation.link()), Ok(invitation.clone()));
        for bad in [
            Invitation {
                url: "https://evil.example/a/b".into(),
                ..invitation.clone()
            },
            Invitation {
                start: "main".into(),
                ..invitation.clone()
            },
        ] {
            assert!(Invitation::read(&bad.link()).is_err());
        }
        for text in [
            "",
            "mesa://library#",
            "mesa://library#!!",
            "https://x.example",
        ] {
            assert!(Invitation::read(text).is_err());
        }
    }
}
