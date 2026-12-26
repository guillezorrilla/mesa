//! The hosts Mesa has a sign-in for, and what differs between them.

use crate::agents::sign_in::ways::Way;
use crate::git::remote::FORGES;

pub struct Host {
    /// As a command names it.
    pub id: &'static str,
    pub host: &'static str,
    pub name: &'static str,
    /// Its own program, signed in by `login`.
    pub tool: &'static str,
    pub login: Way,
    /// Where the person makes the token git and pull requests need, and each thing it must allow with what it
    /// is for. The login is then for the rest of what the program does.
    pub token: Option<(Way, &'static [(&'static str, &'static str)])>,
    /// What installs it by hand, as its maker says, where Mesa could not.
    pub install: &'static str,
    /// What the person agrees to before the program is downloaded, each with its address.
    pub terms: &'static [(&'static str, &'static str)],
    /// Where the person limits or takes back the access.
    pub manage: &'static str,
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
                ("read:user:bitbucket", "to check the token"),
                (
                    "read:workspace:bitbucket",
                    "to know which pull requests are yours",
                ),
                ("read:repository:bitbucket", "to clone and pull"),
                ("write:repository:bitbucket", "to push"),
                ("read:pullrequest:bitbucket", "to read pull requests"),
                ("write:pullrequest:bitbucket", "to open and review them"),
                ("read:pipeline:bitbucket", "to read their checks' logs"),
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
    },
];

impl Host {
    /// How an address over SSH starts there: each name of the forge, with and without a port.
    pub fn ssh(&self) -> impl Iterator<Item = String> {
        let names = FORGES.iter().filter(|(one, _)| *one == self.host);
        names
            .flat_map(|(_, names)| *names)
            .flat_map(|name| starts(name))
    }

    /// As the app shows them.
    pub fn terms(&self) -> Vec<serde_json::Value> {
        let all = self.terms.iter();
        all.map(|(name, url)| serde_json::json!({"name": name, "url": url}))
            .collect()
    }
}

/// How an address over SSH at `name` starts.
pub fn starts(name: &str) -> [String; 4] {
    [
        format!("git@{name}:"),
        format!("ssh://git@{name}/"),
        format!("ssh://git@{name}:22/"),
        format!("ssh://git@{name}:443/"),
    ]
}

pub fn by_id(id: &str) -> Option<&'static Host> {
    HOSTS.iter().find(|known| known.id == id)
}

pub fn of(host: &str) -> Option<&'static Host> {
    HOSTS.iter().find(|known| known.host == host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::remote::{one_name, written};

    #[test]
    fn every_name_a_remote_is_read_by_is_sent_over_https() {
        assert_eq!(FORGES.map(|(one, _)| one), HOSTS.map(|host| host.host));
        for (one, names) in FORGES {
            let sent: Vec<String> = of(one).unwrap().ssh().collect();
            for name in names {
                for starts in [
                    "git@N:",
                    "ssh://git@N/",
                    "ssh://git@N:22/",
                    "ssh://git@N:443/",
                ] {
                    let starts = starts.replace('N', name);
                    assert!(sent.contains(&starts), "{starts}");
                    let read = written(&format!("{starts}tide/cove.git")).unwrap();
                    assert_eq!(
                        (one_name(&read.host), read.path.as_str()),
                        (one, "tide/cove")
                    );
                }
            }
        }
    }
}
