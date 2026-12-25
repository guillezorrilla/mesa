//! What a merge is decided on: how the pull request stands, whether I may merge, the ways its
//! repository allows, and what its rules still wait for. What a provider did not say is `None`, and is
//! left for the provider to decide.

use serde_json::{Value, json};

use super::method::Method;
use crate::cli::output::Failure;

/// A pull request as a merge reads it.
pub(super) struct State {
    /// `open`, `merged` or `closed`.
    pub state: String,
    /// `conflicting`, `mergeable` or `unknown`.
    pub mergeable: String,
    pub checks: Value,
    pub head: String,
    pub url: String,
    pub rules: Rules,
}

#[derive(Default)]
pub(crate) struct Rules {
    /// Whether I may merge.
    pub may: Option<bool>,
    /// The ways that are allowed and that Mesa can do.
    pub methods: Option<Vec<Method>>,
    /// The default of the repository, or on Bitbucket of the target branch.
    pub method: Option<Method>,
    /// That default in words, when Mesa cannot do it.
    pub elsewhere: Option<String>,
    /// Whether GitHub may merge it once its checks pass.
    pub auto: bool,
    /// Each thing the rules still wait for, a sentence each; a conflict is told apart.
    pub blocked: Option<Vec<String>>,
}

impl Rules {
    /// As `merge` of `mesa prs show --json`.
    pub(crate) fn json(&self) -> Value {
        let names = |all: &Vec<Method>| all.iter().map(|m| m.name()).collect::<Vec<_>>();
        json!({"methods": self.methods.as_ref().map(names), "method": self.method.map(Method::name),
            "elsewhere": self.elsewhere, "auto": self.auto, "blocked": self.blocked})
    }

    /// The way `pr` is merged: the one `asked` for when it is allowed, else the default.
    pub(super) fn choose(
        &self,
        asked: Option<Method>,
        pr: &str,
        repo: &str,
        url: &str,
    ) -> Result<Method, Failure> {
        let allowed = self.methods.as_deref().unwrap_or_default();
        if let Some(asked) = asked {
            return match &self.methods {
                Some(all) if !all.contains(&asked) => Err(Failure::usage(format!(
                    "{pr} cannot be merged with --{}: {repo} allows {}",
                    asked.name(),
                    flags(allowed, "and")
                ))),
                _ => Ok(asked),
            };
        }
        if let Some(method) = self.method {
            return Ok(method);
        }
        let Some(elsewhere) = &self.elsewhere else {
            return Err(Failure::internal(format!(
                "how {pr} is merged could not be read; pass {}",
                flags(&Method::ALL, "or")
            )));
        };
        let or = match allowed {
            [] => String::new(),
            some => format!(", or pass {}", flags(some, "or")),
        };
        Err(Failure::usage(format!(
            "{pr} is merged with \"{elsewhere}\" by default, which Mesa cannot do: merge it on Bitbucket at {url}{or}"
        )))
    }
}

fn flags(methods: &[Method], word: &str) -> String {
    let flags: Vec<String> = methods.iter().map(|m| format!("--{}", m.name())).collect();
    match flags.split_last() {
        None => "none that Mesa can do".into(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} {word} {last}", rest.join(", ")),
    }
}
