//! How each agent signs in where there is no browser, and where its page may be.

/// One agent's sign-in, as its own program does it.
pub struct Way {
    pub agent: &'static str,
    /// The words after its program.
    pub words: &'static [&'static str],
    /// The hosts its page is at. No other address is opened.
    hosts: &'static [&'static str],
    /// What it prints when it waits for the code its page gives; none when the person types its own
    /// code on the page.
    pub asks: Option<&'static str>,
}

/// Read off each program on 2026-12-23: Claude Code 2.1.357, Antigravity 1.6.3, Codex 0.180.0.
pub const WAYS: [Way; 3] = [
    Way {
        agent: "claude",
        words: &["auth", "login"],
        hosts: &["claude.ai", "claude.com", "platform.claude.com"],
        asks: Some("Paste code here"),
    },
    Way {
        agent: "antigravity",
        words: &["login", "--no-browser"],
        hosts: &["accounts.google.com"],
        asks: Some("Paste the authorization code"),
    },
    Way {
        agent: "codex",
        words: &["login", "--device-auth"],
        hosts: &["auth.openai.com"],
        asks: None,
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

    /// `address` when it is a page of this agent's own sign-in, as a browser is given it.
    pub fn page(&self, address: &str) -> Option<String> {
        let url = url::Url::parse(address).ok()?;
        let own = url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url
                .host_str()
                .is_some_and(|host| self.hosts.contains(&host))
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
            "https://claude.ai.example.com/",
            "https://claude.ai@example.com/",
            "https://me:x@claude.ai/",
            "https://claude.ai:8443/",
            "https://accounts.google.com/",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "--help",
        ] {
            assert!(claude.page(other).is_none(), "{other}");
        }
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
