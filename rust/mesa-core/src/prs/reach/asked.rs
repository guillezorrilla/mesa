//! What one command asks of an account at most once, whichever of its projects needs it first: who it is,
//! whether its CLI can act, and where it may write.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde_json::Value;

use crate::prs::queue::bitbucket::{Writable, writable};
use crate::prs::reach::bitbucket::{LIMITED, whoami};
use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::provider::{probe, probe_with};

type Once<T> = OnceLock<Result<T, ReadFailure>>;

#[derive(Default)]
pub(in crate::prs) struct Asked {
    bitbucket: Once<String>,
    gh: OnceLock<Value>,
    twg: OnceLock<Value>,
    /// By workspace.
    writable: Mutex<HashMap<String, Arc<Once<Writable>>>>,
}

impl Asked {
    /// Who I am in Bitbucket's `repo`.
    pub fn me(&self, repo: &str) -> Result<String, ReadFailure> {
        // The account of the token Mesa keeps on a machine needs no asking.
        match crate::code::bitbucket::me(repo) {
            Some(me) => Ok(me),
            None => self.bitbucket.get_or_init(whoami).clone(),
        }
    }

    /// The state of `provider`'s CLI. A read that went well says it is ready, so only a failed one needs it.
    pub fn state(&self, provider: &str) -> &Value {
        if provider == "github" {
            return self.gh.get_or_init(|| probe(provider));
        }
        self.twg.get_or_init(|| {
            let signed_in = match self.bitbucket.get_or_init(whoami) {
                Ok(_) | Err(("invalid-data" | LIMITED, _)) => Some(true),
                Err(("timeout", _)) => None,
                Err(_) => Some(false),
            };
            probe_with(provider, signed_in)
        })
    }

    /// Whether I may merge in Bitbucket's `repo`: it is among those its workspace lets me write to. Not
    /// known when there are more than one look gives.
    pub fn may_merge(&self, repo: &str) -> Result<Option<bool>, ReadFailure> {
        let workspace = repo.split('/').next().unwrap_or(repo);
        let one = {
            let all = self.writable.lock();
            let mut all = all.unwrap_or_else(PoisonError::into_inner);
            all.entry(workspace.to_owned()).or_default().clone()
        };
        let found = one.get_or_init(|| writable(workspace)).clone()?;
        Ok(found.has(repo))
    }
}
