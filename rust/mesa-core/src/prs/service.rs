//! `mesa prs` and `mesa prs setup` (prs/service.ts `list`, `setup`): each registered project's PR
//! provider from its origin remote (prs/provider.ts `resolveRemote`) and its CLI's state. `setup`
//! answers whole; `list` reads each ready project's PRs through gh or twg.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};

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

/// `setupRow`.
pub(crate) fn setup_row(project: &str, found: Option<(&str, &Value)>) -> Value {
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
/// Each project's name, its provider when its origin is on one, and whether its origin is elsewhere.
pub type Providers = Vec<(String, Option<(&'static str, String)>, bool)>;

pub fn projects(call: &Call, only: Option<&str>) -> Option<Result<Providers, ExitCode>> {
    Some(providers(call, only))
}

/// `projects`, or the error that ends it: the config's, the registry's or a mesa.yaml's.
fn providers(call: &Call, only: Option<&str>) -> Result<Providers, ExitCode> {
    let json = call.json;
    let config = crate::profile::config::loaded(call)?;
    let file = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(std::path::Path::new(&file))
        .map_err(|failure| failure.answer(json))?;
    // listProjects reads every project's mesa.yaml: one it refuses is its error.
    let registry = crate::projects::registry::rows_read(&registry, &config)
        .map_err(|failure| failure.answer(json))?;
    if let Some(only) = only
        && !registry.iter().any(|p| p["name"] == only)
    {
        let message = format!("no project named {only}");
        return Err(fail(json, "not_found", &message));
    }
    let mut rows = Vec::new();
    for entry in &registry {
        let name = entry["name"].as_str().unwrap_or_default();
        if only.is_some_and(|o| o != name) {
            continue;
        }
        let path = entry["path"].as_str().unwrap_or_default();
        // resolveRemote: a remote git does not give (failed, or not in time) is no provider.
        let remote =
            crate::git::command::git(path, &["remote", "get-url", "origin"]).and_then(Result::ok);
        let found = remote.as_deref().and_then(provider_of);
        let elsewhere = remote.is_some() && found.is_none();
        rows.push((name.to_owned(), found, elsewhere));
    }
    Ok(rows)
}

/// `cliState` of a provider's CLI; one that does not answer in time is unavailable (timeout).
pub fn probe(provider: &str) -> Value {
    state_of(provider).unwrap_or_else(|| json!({"state": "unavailable", "reason": "timeout"}))
}

/// The same, none for one that does not answer in time.
pub fn state_of(provider: &str) -> Option<Value> {
    let (cli, auth, _, _) = cli_of(provider);
    let mut state = crate::shared::programs::cli_state::cli_state(cli, auth)?;
    if state["state"] == "unauthenticated" && crate::code::programs::works(provider) {
        state["state"] = json!("ready");
    }
    Some(state)
}

pub fn setup(call: &Call) -> Option<ExitCode> {
    let rows = match providers(call, call.values.value("project")) {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    // One probe per provider, shared by its projects.
    let mut probes: Vec<(&str, Value)> = Vec::new();
    let mut accounts: Option<Vec<Value>> = None;
    let mut data = Vec::new();
    for (name, provider, elsewhere) in &rows {
        if let Some((p, _)) = provider
            && !probes.iter().any(|(q, _)| q == p)
        {
            probes.push((p, probe(p)));
        }
        let found = provider
            .as_ref()
            .and_then(|(p, _)| probes.iter().find(|(q, _)| q == p))
            .map(|(q, s)| (*q, s));
        let mut row = setup_row(name, found);
        if *elsewhere {
            row["elsewhere"] = json!(true);
        }
        // Only on this Mac: who it can be put on GitHub as, read once for every such project.
        if found.is_none() && !*elsewhere {
            row["create"] = json!(crate::prs::accounts::sign_in_and_create());
            let accounts = accounts.get_or_insert_with(crate::prs::accounts::github);
            if !accounts.is_empty() {
                row["accounts"] = json!(accounts);
            }
        }
        data.push(row);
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
    let text = crate::cli::columns::columns(&refs).join("\n");
    Some(say_data(call.json, &Value::Array(data), &text))
}

/// `list`: each project's PRs that need me, most urgent first, with `--done` also the ones I am through
/// with; a CLI not ready is blocked, a read that fails a problem.
pub fn list(call: &Call) -> Option<ExitCode> {
    let rows = match providers(call, call.values.value("project")) {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    let (all, done) = (call.values.given("all"), call.values.given("done"));
    let mut probes: Vec<(&str, Value)> = Vec::new();
    let (mut prs, mut blocked, mut problems, mut quiet) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (name, found, _) in &rows {
        let Some((provider, repo)) = found else {
            continue;
        };
        let at = match probes.iter().position(|(q, _)| q == provider) {
            Some(at) => at,
            None => {
                probes.push((provider, probe(provider)));
                probes.len() - 1
            }
        };
        let state = &probes[at].1;
        if state["state"] != "ready" {
            blocked.push(setup_row(name, Some((provider, state))));
            continue;
        }
        let read = if *provider == "github" {
            crate::prs::list::read(repo, done)
        } else {
            crate::prs::bitbucket::read(repo, done)
        };
        // A CLI that does not answer in time is a timeout problem.
        let read = read.unwrap_or(Err(("timeout", None)));
        let (me, read) = match read {
            Ok(read) => read,
            Err((reason, detail)) => {
                let cli = cli_of(provider).0;
                let reason = match detail.filter(|d| !d.is_empty()) {
                    Some(d) => format!("{cli} {reason}: {d}"),
                    None => format!("{cli} {reason}"),
                };
                problems.push(json!({"project": name, "reason": reason}));
                continue;
            }
        };
        let mut listed = Vec::new();
        for pr in read {
            // A time Date.parse reads apart from the ISO form counts as no evidence.
            let (bucket, since) =
                crate::prs::list::bucket(&pr, &me).unwrap_or(("other", Value::Null));
            let mine = pr.author == me;
            // A closed one is mine to see when I reviewed it, and one not for me when I left drafts on it.
            let reviewed = pr.state == "open" || pr.reviews.iter().any(|r| r.0 == me);
            let drafted = pr.facts.unsent.is_some_and(|n| n > 0);
            let shown = match bucket {
                "done" => done && reviewed,
                "other" => all || (done && drafted),
                _ => true,
            };
            if mine || !shown {
                continue;
            }
            listed.push((pr, bucket, since));
        }
        if *provider == "bitbucket" {
            crate::prs::queue::bitbucket::read_each(repo, listed.iter_mut().map(|l| &mut l.0));
        }
        if listed.is_empty() {
            quiet.push(name.clone());
        }
        for (pr, bucket, since) in &listed {
            let mut row = json!({"project": name, "provider": provider, "number": pr.number, "title": pr.title, "url": pr.url, "branch": pr.branch, "updatedAt": pr.updated_at, "author": pr.author_name, "bucket": bucket, "since": since,
                "undecided": crate::prs::drafts::findings::count(call, name, &pr.number)});
            let place = crate::prs::queue::place(pr, &me, bucket, since);
            if let (Some(row), Value::Object(place)) = (row.as_object_mut(), place) {
                row.extend(place);
            }
            prs.push(row);
        }
    }
    quiet.sort_by(|a, b| crate::shared::text::collate::js_cmp(a, b));
    let rank = |b: &Value| BUCKETS.iter().position(|k| b["bucket"] == *k);
    prs.sort_by(|a, b| {
        rank(a).cmp(&rank(b)).then_with(|| {
            let (x, y) = (b["updatedAt"].as_str(), a["updatedAt"].as_str());
            crate::shared::text::collate::locale_cmp(x.unwrap_or_default(), y.unwrap_or_default())
        })
    });
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let cells: Vec<Vec<String>> = prs
        .iter()
        .map(|p| {
            let since = &p["since"];
            let n = |k: &str| since[k].as_u64().unwrap_or_default();
            let evidence = if p["bucket"] == "updated" {
                let commits = format!(
                    "{} commit{}",
                    n("commits"),
                    if n("commits") == 1 { "" } else { "s" }
                );
                let replies = if n("replies") == 1 {
                    "reply"
                } else {
                    "replies"
                };
                format!(
                    "{commits}, {} {replies}, {}/{} resolved",
                    n("replies"),
                    n("resolved"),
                    n("threads")
                )
            } else {
                String::new()
            };
            vec![
                s(p, "project"),
                format!("#{}", p["number"]),
                crate::prs::queue::words(p),
                s(p, "author"),
                evidence,
                s(p, "title"),
            ]
        })
        .collect();
    let refs: Vec<Vec<&str>> = cells
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let mut lines = crate::cli::columns::columns(&refs);
    if lines.is_empty() {
        lines.push("No pull requests need you.".to_owned());
    }
    for b in &blocked {
        let next = b["next"]
            .as_str()
            .map(|n| format!("; run {n}"))
            .unwrap_or_default();
        lines.push(format!(
            "{}: {} {}{next}",
            s(b, "project"),
            s(b, "cli"),
            s(b, "state")
        ));
    }
    for p in &problems {
        lines.push(format!("{}: {}", s(p, "project"), s(p, "reason")));
    }
    let data = json!({"prs": prs, "blocked": blocked, "problems": problems, "quiet": quiet});
    Some(say_data(call.json, &data, &lines.join("\n")))
}

/// The buckets, most urgent first.
const BUCKETS: [&str; 5] = ["need", "updated", "waiting", "other", "done"];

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
