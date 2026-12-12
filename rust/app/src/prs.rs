//! `mesa prs` and `mesa prs setup` (prs/service.ts `list`, `setup`): each registered project's PR
//! provider from its origin remote (prs/provider.ts `resolveRemote`) and its CLI's state. `setup`
//! answers whole; `list` answers while no project's CLI is on PATH (each is blocked, missing),
//! since a CLI that is there may be ready, and a ready one reads the network: the original.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data};

/// PR_CLIS: the CLI, its auth check and how to install it and sign in, per provider.
fn cli_of(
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
            "brew install gh",
            "gh auth login --web",
        )
    } else {
        (
            "twg",
            &["whoami"],
            "brew install atlassian/twg/twg",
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
/// another host; an ssh host alias (`ssh -G`) is `None`, for the original.
fn provider_of(remote: &str) -> Option<Option<(&'static str, String)>> {
    let url = remote.trim();
    let Some((host, repo)) = parts(url) else {
        return Some(None);
    };
    let provider = match host.to_ascii_lowercase().as_str() {
        "github.com" => "github",
        "bitbucket.org" | "ssh.bitbucket.org" => "bitbucket",
        _ if url
            .get(..5)
            .is_some_and(|s| s.eq_ignore_ascii_case("http:"))
            || url
                .get(..6)
                .is_some_and(|s| s.eq_ignore_ascii_case("https:")) =>
        {
            return Some(None);
        }
        _ => return None,
    };
    Some(Some((provider, repo)))
}

/// `setupRow`.
fn setup_row(project: &str, found: Option<(&str, &Value)>) -> Value {
    let Some((provider, state)) = found else {
        return json!({"project": project, "provider": null, "cli": null, "state": null, "next": null});
    };
    let (cli, _, install, sign_in) = cli_of(provider);
    let next = match state["state"].as_str() {
        Some("missing") => json!(install),
        Some("unauthenticated") => json!(sign_in),
        Some("unavailable") => json!(format!("{cli} --version")),
        _ => Value::Null,
    };
    let mut row =
        json!({"project": project, "provider": provider, "cli": cli, "state": state["state"]});
    if let Some(version) = state.get("version") {
        row["version"] = version.clone();
    }
    row["next"] = next;
    row
}

/// `projects`: the registered projects (or the one asked for), each with its provider if any.
/// Each project's name, and its provider when its origin is on one.
type Providers = Vec<(String, Option<&'static str>)>;

fn projects(call: &Call) -> Option<Result<Providers, ExitCode>> {
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(Err(code)),
    };
    let file = crate::profile::path(call, "registry")?;
    let registry = crate::projects::registry(std::path::Path::new(&file))?;
    // listProjects reads every project's mesa.yaml; one it would refuse goes to the original.
    let registry = crate::projects::rows(&registry, &config)?;
    let only = call.values.value("project");
    if let Some(only) = only
        && !registry.iter().any(|p| p["name"] == only)
    {
        let message = format!("no project named {only}");
        return Some(Err(fail(call.json, "not_found", &message)));
    }
    let mut rows = Vec::new();
    for entry in &registry {
        let name = entry["name"].as_str()?;
        if only.is_some_and(|o| o != name) {
            continue;
        }
        let remote = crate::git::git(entry["path"].as_str()?, &["remote", "get-url", "origin"])?;
        let provider = match remote {
            Ok(url) => provider_of(&url)?.map(|(p, _)| p),
            Err(()) => None,
        };
        rows.push((name.to_owned(), provider));
    }
    Some(Ok(rows))
}

pub fn setup(call: &Call) -> Option<ExitCode> {
    let rows = match projects(call)? {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    // One probe per provider, shared by its projects.
    let mut probes: Vec<(&str, Value)> = Vec::new();
    let mut data = Vec::new();
    for (name, provider) in &rows {
        let found = match provider {
            None => None,
            Some(p) => {
                if !probes.iter().any(|(q, _)| q == p) {
                    let (cli, auth, _, _) = cli_of(p);
                    probes.push((p, crate::cli_state::cli_state(cli, auth)?));
                }
                probes.iter().find(|(q, _)| q == p).map(|(q, s)| (*q, s))
            }
        };
        data.push(setup_row(name, found));
    }
    let cells: Vec<Vec<String>> = data
        .iter()
        .map(|r| {
            let cell = |k: &str| r[k].as_str().unwrap_or_default().to_owned();
            let provider = r["provider"]
                .as_str()
                .unwrap_or("no PR provider")
                .to_owned();
            vec![
                cell("project"),
                provider,
                cell("cli"),
                cell("state"),
                cell("next"),
            ]
        })
        .collect();
    let refs: Vec<Vec<&str>> = cells
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let text = crate::columns::columns(&refs).join("\n");
    Some(say_data(call.json, &Value::Array(data), &text))
}

pub fn list(call: &Call) -> Option<ExitCode> {
    let rows = match projects(call)? {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    let mut blocked = Vec::new();
    for (name, provider) in &rows {
        let Some(provider) = provider else { continue };
        let (cli, ..) = cli_of(provider);
        // shortcut: a CLI on PATH, signed in or not, goes to the original; probe it here if lists
        // of signed-out CLIs turn out common.
        if crate::which::on_path(cli) {
            return None;
        }
        blocked.push(setup_row(
            name,
            Some((provider, &json!({"state": "missing"}))),
        ));
    }
    let mut lines = vec!["No pull requests need you.".to_owned()];
    for b in &blocked {
        let s = |k: &str| b[k].as_str().unwrap_or_default();
        lines.push(format!(
            "{}: {} {}; run {}",
            s("project"),
            s("cli"),
            s("state"),
            s("next")
        ));
    }
    let data = json!({"prs": [], "blocked": blocked, "problems": [], "quiet": []});
    Some(say_data(call.json, &data, &lines.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes_read_as_core_reads_them() {
        let repo = |u: &str| provider_of(u).map(|f| f.map(|(p, r)| format!("{p} {r}")));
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
        assert_eq!(repo("git@github.com-work:acme/web.git"), None);
        assert_eq!(repo("git@github.com:acme/web/extra"), Some(None));
    }
}
