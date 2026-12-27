//! The library an invitation names, fetched and checked in a folder of its own before anything of it is
//! used.

use crate::cli::output::Failure;
use crate::library::host::Host;
use crate::library::people::role_marks::Roster;
use crate::library::place::{Place, Refused};
use crate::library::repo::Repo;
use crate::library::setup::invitation::Invitation;
use crate::library::versions::check::{self, Checks, Good};
use crate::library::versions::ledger::Ledger;
use crate::library::versions::merged;
use crate::library::versions::take::copy;
use crate::library::way::Way;

/// The newest good version of the library `invitation` names, fetched into `trial`, its people, and
/// every mark that was refused.
pub(super) struct Tried {
    pub way: Way,
    pub good: Good,
    pub ledger: Ledger,
    pub roster: Roster,
    pub refused: Vec<Refused>,
    pub missing: Option<String>,
}

pub(super) fn tried(
    trial: &Place,
    invitation: &Invitation,
    last: Option<&str>,
) -> Result<Tried, Failure> {
    let shipped = crate::skills::service::shipped()?;
    // The main branch first, which says what else there is.
    let mut repo = Repo {
        way: Way::PullRequests,
        ..copy(trial)?
    };
    let host = Host::of(&invitation.url);
    let unread = |why: String| {
        let message = match why == host.unseen() {
            true => why,
            false => format!(
                "the library could not be read; are you signed in to {}? {why}",
                host.name()
            ),
        };
        Failure::new("no_access", message)
    };
    repo.fetch(&invitation.url).map_err(unread)?;
    let unusable = |why: String| Failure::usage(format!("this library cannot be used: {why}"));
    repo.way = Way::of(&repo, &invitation.start).map_err(unusable)?;
    if repo.way == Way::PullRequests {
        return by_merges(&repo, invitation, last, &shipped).map_err(unusable);
    }
    if host != Host::GitHub {
        let why = "signed approvals are for a library at GitHub";
        return Err(unusable(why.into()));
    }
    repo.fetch_marks(&invitation.url).map_err(unread)?;
    let repo = repo.checking();
    let first = check::first(&repo, &invitation.start, &shipped).map_err(unusable)?;
    // Its people may be the ones the new start was made to be rid of.
    if repo.started_again(&invitation.start) {
        let why = "it was started again after this invitation; ask for a new one";
        return Err(unusable(why.into()));
    }
    let people = first.people().map_err(unusable)?;
    let roster = Roster::read(&repo, &invitation.start, first.number, people);
    let checks = Checks {
        repo: &repo,
        start: &invitation.start,
        roster: &roster,
        shipped: &shipped,
    };
    let start = Ledger::start(first.number, &first.commit);
    let mut walked = checks.walk((first.number, first.commit.clone()), start);
    let good = walked.good.pop().unwrap_or(first);
    walked.refused.retain(|(n, _)| *n > good.number);
    Ok(Tried {
        way: Way::Signed,
        missing: None,
        refused: Refused::all(walked.refused, &roster.refused),
        good,
        ledger: walked.ledger,
        roster,
    })
}

/// The same where the host merges the changes: its main branch as it is.
fn by_merges(
    repo: &Repo,
    invitation: &Invitation,
    last: Option<&str>,
    shipped: &[String],
) -> Result<Tried, String> {
    let start = &invitation.start;
    if !repo.in_main(start) {
        return Err("the version this invitation names is not in the library's main branch".into());
    }
    let merges = crate::library::host::place(&invitation.url)?
        .merges()
        .unwrap_or_default();
    let newest = merged::newest(repo, (start, last), shipped, &merges.read);
    let good = newest.map_err(|(_, why)| why)?;
    Ok(Tried {
        way: Way::PullRequests,
        missing: merges.missing,
        ledger: Ledger::start(good.number, &good.commit),
        good,
        roster: Roster::default(),
        refused: Vec::new(),
    })
}
