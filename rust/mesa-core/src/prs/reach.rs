//! service.ts `reach` and the reads every PR command shares: the project's provider and repo from
//! its origin remote, one `gh api graphql` call (github-graphql.ts `ghGraphql`), one `twg` call
//! (bitbucket-pr.ts `twg`), and a failed read as core's error (cli-read.ts `unwrap`).

use std::path::Path;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::list::Failure as ReadFailure;

/// A project reached through its origin remote (review.ts `Reached`).
pub struct Reached {
    pub project: String,
    /// The project's own checkout.
    pub path: String,
    /// The project's agent, its own or the profile's default.
    pub agent: Option<String>,
    /// `github` or `bitbucket`.
    pub provider: &'static str,
    /// `owner/name` (GitHub) or `workspace/name` (Bitbucket).
    pub repo: String,
}

impl Reached {
    /// The provider's CLI (PR_CLIS): gh or twg.
    pub fn cli(&self) -> &'static str {
        crate::prs::service::cli_of(self.provider).0
    }
}

/// `reach`: the registered project's provider and repo from its origin; not_found for a project
/// not registered, a usage error for an origin on neither provider. `None` for the original.
pub fn reach(call: &Call, project: &str) -> Option<Result<Reached, Failure>> {
    let file = crate::profile::context::path(call, "config")?;
    let file = Path::new(&file);
    let config = match crate::profile::config::read(file) {
        Ok(Some(config)) => config,
        Ok(None) => {
            return Some(Err(Failure::new(
                "not_found",
                crate::profile::config::not_found(file),
            )));
        }
        Err(failure) => return Some(Err(failure)),
    };
    let registry = crate::projects::registry::registry(Path::new(&crate::profile::context::path(
        call, "registry",
    )?))?;
    let rows = crate::projects::registry::rows(&registry, &config)?;
    let Some(entry) = rows.iter().find(|p| p["name"] == project) else {
        return Some(Err(Failure::new(
            "not_found",
            format!("no project named {project}"),
        )));
    };
    let path = entry["path"].as_str()?.to_owned();
    let found = match crate::git::command::git(&path, &["remote", "get-url", "origin"])? {
        Ok(url) => crate::prs::service::provider_of(&url),
        Err(()) => None,
    };
    let Some((provider, repo)) = found else {
        let message = format!("{project}'s origin remote is not on GitHub or Bitbucket");
        return Some(Err(Failure::new("usage", message)));
    };
    let agent = entry["agent"].as_str().map(str::to_owned);
    Some(Ok(Reached {
        project: project.to_owned(),
        path,
        agent,
        provider,
        repo,
    }))
}

/// `reach`, a project whose remote does not read told as a failure too.
pub fn reached(call: &Call, project: &str) -> Result<Reached, Failure> {
    reach(call, project)
        .unwrap_or_else(|| Err(Failure::internal("the project's remote does not read")))
}

/// `unwrap`: a read's value, or its failure naming the CLI and where to fix it. `refused` is what
/// was asked, not the CLI: its detail is the whole message.
pub fn unwrap<T>(cli: &str, read: Result<T, ReadFailure>) -> Result<T, Failure> {
    read.map_err(|(reason, detail)| {
        let detail = detail.filter(|d| !d.is_empty());
        if reason == "refused" {
            return Failure::usage(detail.unwrap_or_default());
        }
        let detail = detail.map(|d| format!(": {d}"));
        let detail = detail.unwrap_or_default();
        Failure::internal(format!("{cli} {reason}{detail}; see mesa prs setup"))
    })
}

/// `ghGraphql`, as the account `repo` uses: strings as `-f`, so a repo named `2048` stays a string and an `@file` value is
/// never read; integers as `-F`. 30 s; past it, core's `timeout`.
pub fn gh_graphql(
    repo: &str,
    query: &str,
    strings: &[(&str, &str)],
    ints: &[(&str, f64)],
) -> Result<Value, ReadFailure> {
    let mut args = vec![
        "api".to_owned(),
        "graphql".into(),
        "-f".into(),
        format!("query={query}"),
    ];
    for (k, v) in strings {
        args.extend(["-f".to_owned(), format!("{k}={v}")]);
    }
    for (k, v) in ints {
        args.extend([
            "-F".to_owned(),
            format!(
                "{k}={}",
                crate::shared::formats::js_json::number_text(v.trunc())
            ),
        ]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ran = crate::code::programs::gh(repo, &args, 30).ok_or(("timeout", None))?;
    crate::prs::list::json_of(ran)
}

/// `repoVars`: `owner/name` as the GraphQL variables.
pub fn repo_vars(repo: &str) -> (&str, &str) {
    let mut parts = repo.split('/');
    (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
    )
}

/// bitbucket-pr.ts `twg`: one call with its JSON alone on stdout, 60 s; past it, `timeout`.
pub fn twg(args: &[&str]) -> Result<Value, ReadFailure> {
    crate::prs::bitbucket::twg(args).unwrap_or(Err(("timeout", None)))
}

/// Refuses what only a person does (`cannot`, after "cannot") when a review session asks: it reads
/// untrusted pull request text (ADR-0024).
pub fn not_in_a_review(call: &Call, cannot: &str) -> Result<(), Failure> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let profile = crate::profile::context::current(call);
    let Some((session, _)) = crate::sessions::record::store::caller(&profile, dir) else {
        let id = crate::profile::context::window_id().unwrap_or_default();
        return Err(crate::cli::commands::unreadable(dir, &id));
    };
    match session.filter(|s| s.get("review").is_some_and(Value::is_object)) {
        None => Ok(()),
        Some(s) => {
            let id = s.get("id").and_then(Value::as_str).unwrap_or_default();
            Err(Failure::usage(format!(
                "review session {id} cannot {cannot}"
            )))
        }
    }
}

/// Refuses what only a person does (`cannot`, after "cannot") when an agent asks: in a Mesa
/// session of any kind, a bot's too, or in Claude Code's own shell outside Mesa.
pub fn by_a_person(cannot: &str) -> Result<(), Failure> {
    let agent = crate::profile::context::window_id().is_some()
        || std::env::var_os("CLAUDECODE").is_some_and(|v| !v.is_empty());
    if agent {
        return Err(Failure::usage(format!(
            "an agent's session cannot {cannot}; a person does"
        )));
    }
    Ok(())
}

/// A PR number the CLI checked (`wholeNumber`).
pub fn number(text: &str) -> f64 {
    crate::shared::formats::schema::js_trim(text)
        .parse()
        .unwrap_or(f64::NAN)
}

/// `prTarget`: `<project> <number>`, or only `<number>` from inside a Mesa session, whose project
/// it is (`callerProject`); then the number as `wholeNumber` reads it.
pub fn target(call: &Call) -> Option<Result<(String, f64), Failure>> {
    let first = call.one("project")?;
    let (project, n) = match call.one("number") {
        Some(n) => (first.to_owned(), n),
        None => {
            let dir = crate::profile::context::path(call, "sessions")?;
            let (session, _) = crate::sessions::record::store::caller(
                &crate::profile::context::name(call)?,
                Path::new(&dir),
            )?;
            let project = session
                .as_ref()
                .and_then(|s| s.get("project"))
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty() && *p != crate::sessions::start::launch::GENERAL);
            match project {
                Some(p) => (p.to_owned(), first),
                None => {
                    return Some(Err(Failure::new(
                        "usage",
                        "pass the project: <project> <number>",
                    )));
                }
            }
        }
    };
    if !crate::cli::checks::whole_number(n) {
        return Some(Err(Failure::new(
            "usage",
            format!("number must be a whole number, not {n}"),
        )));
    }
    Some(Ok((project, number(n))))
}
