//! Which provider a remote is on (prs/provider.ts `resolveRemote`), its CLI, and that CLI's state.

use serde_json::{Value, json};

use crate::shared::programs::cli_state::{cli_state, cli_state_with};

/// PR_CLIS: the CLI, its auth check and how to install it and sign in, per provider.
pub fn cli_of(
    provider: &str,
) -> (
    &'static str,
    &'static [&'static str],
    &'static str,
    &'static str,
) {
    if provider == "github" {
        (
            "gh",
            &["auth", "status"],
            crate::shared::programs::install::how("gh"),
            "gh auth login --web",
        )
    } else {
        (
            "twg",
            &["whoami"],
            crate::shared::programs::install::how("twg"),
            "twg login",
        )
    }
}

/// `prRemote`'s REMOTE: an optional `scheme://`, an optional `user@`, the host, then
/// `owner/name` with an optional `.git` and slash. The host and the repo, or `None`.
fn parts(url: &str) -> Option<(&str, String)> {
    // The optional groups as the regex backtracks: each taken first, then skipped.
    let scheme = url.find("://").and_then(|at| {
        let s = &url[..at];
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_alphabetic() || b == b'+'))
            .then(|| &url[at + 3..])
    });
    let mut tries = Vec::new();
    for rest in scheme.into_iter().chain([url]) {
        tries.extend(user(rest));
        tries.push(rest);
    }
    tries.into_iter().find_map(host_repo)
}

/// REMOTE's optional `[^@/]+@`, taken.
fn user(rest: &str) -> Option<&str> {
    rest.find('@')
        .filter(|&at| at > 0 && !rest[..at].contains('/'))
        .map(|at| &rest[at + 1..])
}

/// The rest of REMOTE: `([^/:]+)[:/]([^/]+)\/([^/]+?)(?:\.git)?\/?$`.
fn host_repo(rest: &str) -> Option<(&str, String)> {
    let split = rest.find([':', '/'])?;
    let (host, rest) = (&rest[..split], &rest[split + 1..]);
    if host.is_empty() {
        return None;
    }
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let (owner, name) = rest.split_once('/')?;
    // The lazy `([^/]+?)(?:\.git)?`: a name that is only `.git` keeps it.
    let name = match name.strip_suffix(".git") {
        Some(n) if !n.is_empty() => n,
        _ => name,
    };
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return None;
    }
    Some((host, format!("{owner}/{name}")))
}

/// `resolveRemote`: the provider and repo of a remote on GitHub or Bitbucket, `Some(None)` for
/// another host; an ssh host alias is read through `ssh -G`, the host git's ssh would reach.
pub fn provider_of(remote: &str) -> Option<(&'static str, String)> {
    let url = remote.trim();
    let (host, repo) = parts(url)?;
    let known = |host: &str| match crate::git::remote::one_name(host) {
        "github.com" => Some("github"),
        "bitbucket.org" => Some("bitbucket"),
        _ => None,
    };
    let provider = match known(&host.to_ascii_lowercase()) {
        Some(provider) => provider,
        None if url
            .get(..5)
            .is_some_and(|s| s.eq_ignore_ascii_case("http:"))
            || url
                .get(..6)
                .is_some_and(|s| s.eq_ignore_ascii_case("https:")) =>
        {
            return None;
        }
        None => known(&crate::git::remote::ssh_host(host)?)?,
    };
    Some((provider, repo))
}

/// `cliState` of a provider's CLI; one that does not answer in time is unavailable (timeout).
pub fn probe(provider: &str) -> Value {
    state_of(provider).unwrap_or_else(late)
}

fn late() -> Value {
    json!({"state": "unavailable", "reason": "timeout"})
}

/// The same, none for one that does not answer in time.
pub fn state_of(provider: &str) -> Option<Value> {
    let (cli, auth, _, _) = cli_of(provider);
    Some(or_works(provider, cli_state(cli, auth)?))
}

/// `probe` of a CLI whose auth check was run already: whether it is signed in, none when it did not answer.
pub(super) fn probe_with(provider: &str, signed_in: Option<bool>) -> Value {
    let state = cli_state_with(cli_of(provider).0, || signed_in);
    state.map_or_else(late, |state| or_works(provider, state))
}

fn or_works(provider: &str, mut state: Value) -> Value {
    if state["state"] == "unauthenticated" && crate::code::programs::works(provider) {
        state["state"] = json!("ready");
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes_read_as_core_reads_them() {
        let repo = |u: &str| Some(provider_of(u).map(|(p, r)| format!("{p} {r}")));
        assert_eq!(
            repo("git@github.com:acme/web.git\n"),
            Some(Some("github acme/web".into()))
        );
        assert_eq!(
            repo("https://github.com/acme/web"),
            Some(Some("github acme/web".into()))
        );
        assert_eq!(
            repo("https://u@bitbucket.org/ws/app.git/"),
            Some(Some("bitbucket ws/app".into()))
        );
        assert_eq!(
            repo("ssh://git@ssh.bitbucket.org/ws/app.git"),
            Some(Some("bitbucket ws/app".into()))
        );
        assert_eq!(repo("https://gitlab.com/a/b"), Some(None));
        assert_eq!(repo("/srv/repos/app.git"), Some(None));
        assert_eq!(repo("git@github.com:acme/web/extra"), Some(None));
    }
}
