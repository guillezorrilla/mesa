//! A registered project reached through its origin remote, and the pull request a command names: what
//! every `mesa prs` command begins with. Each file here is one way to a provider, or a rule on who asks.

pub(super) mod asked;
pub mod bitbucket;
pub mod failure;
pub mod fields;
pub mod github;
pub mod guard;
pub mod link;
pub mod projects;
pub mod provider;

use std::path::Path;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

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
        crate::prs::reach::provider::cli_of(self.provider).0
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
        Ok(url) => crate::prs::reach::provider::provider_of(&url),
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

/// A PR number the CLI checked (`wholeNumber`).
pub fn number(text: &str) -> f64 {
    crate::shared::formats::schema::js_trim(text)
        .parse()
        .unwrap_or(f64::NAN)
}

/// `prTarget`: `<project> <number>`, or only `<number>` from inside a Mesa session, whose project
/// it is (`callerProject`); then the number as `wholeNumber` reads it.
pub fn target(call: &Call) -> Option<Result<(String, f64), Failure>> {
    // `prs merge` names it `pr`, as it may be a URL.
    let first = call.one("project").or_else(|| call.one("pr"))?;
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
