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
    /// What the person agrees to before the program is downloaded.
    pub terms: &'static [&'static str],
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
        terms: &[
            "https://www.atlassian.com/legal/atlassian-customer-agreement",
            "https://www.atlassian.com/legal/privacy-policy",
        ],
        manage: "https://id.atlassian.com/manage-profile/security/api-tokens",
        ssh: &[
            "git@bitbucket.org:",
            "ssh://git@bitbucket.org/",
            "ssh://git@altssh.bitbucket.org:443/",
        ],
    },
];

pub fn by_id(id: &str) -> Option<&'static Host> {
    HOSTS.iter().find(|known| known.id == id)
}

pub fn of(host: &str) -> Option<&'static Host> {
    HOSTS.iter().find(|known| known.host == host)
}
