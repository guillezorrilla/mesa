//! The hosts Mesa has a sign-in for, and what differs between them.

use crate::agents::sign_in::ways::Way;

pub struct Host {
    /// As a command names it.
    pub id: &'static str,
    pub host: &'static str,
    pub name: &'static str,
    /// Its own program, signed in by `login`.
    pub tool: &'static str,
    pub login: Way,
    /// Where the person makes the token git and pull requests need beside it, and what it must allow.
    pub token: Option<(Way, &'static [&'static str])>,
    /// What installs it by hand, as its maker says, where Mesa could not.
    pub install: &'static str,
    /// What the person agrees to before the program is downloaded, each with its address.
    pub terms: &'static [(&'static str, &'static str)],
    /// Where the person limits or takes back the access.
    pub manage: &'static str,
    /// How a remote over SSH starts there.
    pub ssh: &'static [&'static str],
}

/// Read off each program on 2026-12-24: gh 2.108.0, twg 1.6.2.
pub const HOSTS: [Host; 2] = [
    Host {
        id: "github",
        host: "github.com",
        name: "GitHub",
        tool: "gh",
        login: Way {
            agent: "gh",
            // Without `workflow` a push that changes a workflow file is refused.
            words: &[
                "auth",
                "login",
                "--hostname",
                "github.com",
                "--git-protocol",
                "https",
                "--web",
                "--skip-ssh-key",
                "--scopes",
                "workflow",
            ],
            pages: &[("github.com", "/login/device")],
            says: &[],
            asks: None,
            keys: &[],
        },
        token: None,
        install: "sudo mkdir -p -m 755 /etc/apt/keyrings && curl -fsSL https://cli.github.com/packages/githubcli-archive-keyring.gpg | sudo tee /etc/apt/keyrings/githubcli-archive-keyring.gpg >/dev/null && echo \"deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/githubcli-archive-keyring.gpg] https://cli.github.com/packages stable main\" | sudo tee /etc/apt/sources.list.d/github-cli.list >/dev/null && sudo apt-get update && sudo apt-get install -y gh",
        terms: &[],
        manage: "https://github.com/settings/applications",
        ssh: &[
            "git@github.com:",
            "ssh://git@github.com/",
            "ssh://git@ssh.github.com:443/",
        ],
    },
    Host {
        id: "bitbucket",
        host: "bitbucket.org",
        name: "Bitbucket",
        tool: "twg",
        login: Way {
            agent: "twg",
            words: &["login"],
            pages: &[("auth.atlassian.com", "/oauth/activate")],
            says: &[],
            asks: None,
            keys: &[("Open in browser?", "n")],
        },
        token: Some((
            Way {
                agent: "twg",
                words: &["setup", "bitbucket"],
                pages: &[("id.atlassian.com", "/manage-profile/security/api-tokens")],
                says: &[],
                asks: None,
                keys: &[("Open in browser?", "n"), ("token from clipboard?", "n")],
            },
            &[
                "read:user:bitbucket",
                "read:repository:bitbucket",
                "write:repository:bitbucket",
                "read:pullrequest:bitbucket",
                "write:pullrequest:bitbucket",
            ],
        )),
        install: "curl -fsSL https://teamwork-graph.atlassian.com/cli/install | bash",
        terms: &[
            (
                "customer agreement",
                "https://www.atlassian.com/legal/atlassian-customer-agreement",
            ),
            (
                "privacy policy",
                "https://www.atlassian.com/legal/privacy-policy",
            ),
        ],
        manage: "https://id.atlassian.com/manage-profile/security/api-tokens",
        ssh: &[
            "git@bitbucket.org:",
            "ssh://git@bitbucket.org/",
            "ssh://git@altssh.bitbucket.org:443/",
        ],
    },
];

impl Host {
    /// As the app shows them.
    pub fn terms(&self) -> Vec<serde_json::Value> {
        let all = self.terms.iter();
        all.map(|(name, url)| serde_json::json!({"name": name, "url": url}))
            .collect()
    }
}

pub fn by_id(id: &str) -> Option<&'static Host> {
    HOSTS.iter().find(|known| known.id == id)
}

pub fn of(host: &str) -> Option<&'static Host> {
    HOSTS.iter().find(|known| known.host == host)
}
