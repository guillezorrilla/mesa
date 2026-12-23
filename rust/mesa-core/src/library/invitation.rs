//! `mesa://library#...`: the repository's address, the first version's commit id, the company's name
//! and who made it, which is only what it says.
//! It holds no secret and gives no access, and a stranger can make one too.

const LINK: &str = "mesa://library#";
/// The page on Mesa's site that opens Mesa with the same words. They stand after the `#`, which a browser
/// sends to nobody.
pub const PAGE: &str = "https://mesaai.dev/join";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    pub url: String,
    pub start: String,
    pub name: String,
    /// Who it says it is from.
    pub from: Option<String>,
}

impl Invitation {
    /// The same for someone who may not have Mesa yet.
    pub fn page(&self) -> String {
        self.link().replacen(LINK, &format!("{PAGE}#"), 1)
    }

    pub fn link(&self) -> String {
        let body = serde_json::json!({"v": 1, "url": self.url, "start": self.start, "name": self.name, "from": self.from});
        let body = crate::shared::base64url::encode(body.to_string().as_bytes());
        format!("{LINK}{body}")
    }

    pub fn read(link: &str) -> Result<Invitation, String> {
        let bad = "this is not an invitation to a company library";
        let link = link.trim();
        let page = || link.strip_prefix(PAGE)?.strip_prefix('#');
        let body = link.strip_prefix(LINK).or_else(page).ok_or(bad)?;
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
        let short = |key: &str| -> String {
            let text = crate::shared::untrusted::clean(&text(key));
            text.chars().take(60).collect()
        };
        Ok(Invitation {
            url,
            start,
            name: short("name"),
            from: Some(short("from")).filter(|f| !f.is_empty()),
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
            from: Some("cy".into()),
        };
        assert_eq!(Invitation::read(&invitation.link()), Ok(invitation.clone()));
        assert!(invitation.page().starts_with("https://mesaai.dev/join#ey"));
        assert_eq!(Invitation::read(&invitation.page()), Ok(invitation.clone()));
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
            "https://mesaai.dev/join",
            "https://mesaai.dev/joined#eyJ2IjoxfQ",
        ] {
            assert!(Invitation::read(text).is_err());
        }
    }
}
