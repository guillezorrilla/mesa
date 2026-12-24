//! How each agent signs in where there is no browser, and where its page may be.

/// One agent's sign-in, as its own program does it.
pub struct Way {
    pub agent: &'static str,
    /// The words after its program.
    pub words: &'static [&'static str],
    /// The host and path its page is at. No other address is opened.
    pub pages: &'static [(&'static str, &'static str)],
    /// What the address must say, for a host where other programs sign in too.
    pub says: &'static [(&'static str, &'static str)],
    /// What it prints when it waits for the code its page gives; none when the person types its own
    /// code on the page.
    pub asks: Option<&'static str>,
    /// What else it asks beside the page, each once and in this order, with the key that answers it. What a
    /// way with any asks after them is a choice for the person.
    pub keys: &'static [(&'static str, &'static str)],
}

/// Read off each program on 2026-12-23: Claude Code 2.1.357, Antigravity 1.6.3, Codex 0.180.0.
pub const WAYS: [Way; 3] = [
    Way {
        agent: "claude",
        words: &["auth", "login"],
        pages: &[
            ("claude.ai", "/oauth/authorize"),
            ("claude.com", "/cai/oauth/authorize"),
            ("platform.claude.com", "/oauth/authorize"),
        ],
        says: &[],
        asks: Some("Paste code here"),
        keys: &[],
    },
    Way {
        agent: "antigravity",
        words: &["login", "--no-browser"],
        pages: &[("accounts.google.com", "/o/oauth2/auth")],
        // Antigravity itself, so a machine cannot ask for the person's Google account for another program.
        says: &[
            (
                "client_id",
                "884354919052-36trc1jjb3tguiac32ov6cod268c5blh.apps.googleusercontent.com",
            ),
            ("redirect_uri", "https://antigravity.google/oauth-callback"),
        ],
        asks: Some("Paste the authorization code"),
        keys: &[],
    },
    Way {
        agent: "codex",
        words: &["login", "--device-auth"],
        pages: &[("auth.openai.com", "/codex/device")],
        says: &[],
        asks: None,
        keys: &[],
    },
];

pub fn way(agent: &str) -> Option<&'static Way> {
    WAYS.iter().find(|way| way.agent == agent)
}

/// A code the page asks for: capitals and digits in groups, as `ABCD-12345`.
pub fn is_page_code(word: &str) -> bool {
    (6..=20).contains(&word.len())
        && word.contains('-')
        && word.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        })
}

impl Way {
    /// The command a person runs in a terminal instead.
    pub fn command(&self) -> String {
        let program = crate::agents::command::binary(self.agent).map_or(self.agent, |b| b.0);
        format!("{program} {}", self.words.join(" "))
    }

    /// `command` for a machine, over SSH: what it runs starts no login shell, which is what adds the folder an
    /// agent is installed in.
    pub fn command_there(&self) -> String {
        format!("PATH=\"$HOME/.local/bin:$PATH\" {}", self.command())
    }

    /// `address` when it is a page of this agent's own sign-in, as a browser is given it.
    pub fn page(&self, address: &str) -> Option<String> {
        let url = url::Url::parse(address).ok()?;
        let own = url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url
                .host_str()
                .is_some_and(|host| self.pages.contains(&(host, url.path())))
            && self.says.iter().all(|(key, value)| {
                let mut said = url.query_pairs().filter(|(name, _)| name == key);
                said.next().is_some_and(|(_, is)| is == *value) && said.next().is_none()
            })
            && url.as_str().len() <= 2048;
        own.then(|| url.as_str().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_at_the_agents_own_host_is_its_page() {
        let claude = way("claude").unwrap();
        assert!(
            claude
                .page("https://claude.ai/oauth/authorize?a=b")
                .is_some()
        );
        for other in [
            "http://claude.ai/oauth",
            "https://claude.ai/public/artifacts/x",
            "https://claude.ai.example.com/oauth/authorize",
            "https://claude.ai@example.com/oauth/authorize",
            "https://me:x@claude.ai/oauth/authorize",
            "https://claude.ai:8443/oauth/authorize",
            "https://accounts.google.com/",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "--help",
        ] {
            assert!(claude.page(other).is_none(), "{other}");
        }
    }

    #[test]
    fn googles_page_is_for_antigravity_alone() {
        let way = way("antigravity").unwrap();
        let page = |client: &str, more: &str| {
            way.page(&format!("https://accounts.google.com/o/oauth2/auth?client_id={client}&redirect_uri=https%3A%2F%2Fantigravity.google%2Foauth-callback{more}")).is_some()
        };
        let own = way.says[0].1;
        assert!(page(own, "&state=x"));
        assert!(!page("other.apps.googleusercontent.com", ""));
        assert!(!page(own, "&client_id=other"));
    }

    #[test]
    fn a_page_code_is_capitals_and_digits_in_groups() {
        assert!(is_page_code("IR6F-LMKZA"));
        for other in [
            "TIDE",
            "ir6f-lmkza",
            "ABCD-",
            "sign-in",
            "A-B C-D",
            "https://x",
        ] {
            assert!(!is_page_code(other), "{other}");
        }
    }
}
