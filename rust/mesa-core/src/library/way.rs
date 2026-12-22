//! How a Company library approves its changes (ADR-0042). It is fixed by the first version, which the
//! invitation names by its commit id, so no merge changes it: one that begins with a list of people is
//! signed, and any other one goes by the host's pull requests.

use serde::{Deserialize, Serialize};

use crate::cli::output::Failure;
use crate::library::place::State;
use crate::library::repo::Repo;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    /// What the host merges into the main branch reaches every Mac.
    PullRequests,
    /// Two people sign, and each Mac checks who. A state that does not say is of this one, the stricter.
    #[default]
    Signed,
}

impl Way {
    /// The way of the library that starts at `start`. A list of people anywhere before it is a signed
    /// library, which an invitation to a later commit does not make another one.
    pub fn of(repo: &Repo, start: &str) -> Result<Way, String> {
        match repo.had_people(start) {
            None => Err("the repository does not have the version this invitation names".into()),
            Some(true) => Ok(Way::Signed),
            Some(false) => Ok(Way::PullRequests),
        }
    }
}

/// Refuses what only a library with signed approvals has.
pub fn signed_only(state: &State) -> Result<(), Failure> {
    if state.way == Way::Signed {
        return Ok(());
    }
    let message = format!(
        "{}'s library goes by pull requests: who may approve, and who may open it, is set at {}",
        state.name, state.url
    );
    Err(Failure::usage(message))
}
