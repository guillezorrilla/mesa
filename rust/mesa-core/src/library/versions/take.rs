//! A joined profile takes the newest approved version by itself: asked by the app every few minutes and
//! at each session's start, and used only when it passes the checks (check.rs).

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::host::merges::Merges;
use crate::library::people::role_marks::{RoleChange, Roster};
use crate::library::place::{Place, Refused, State};
use crate::library::proposals::draft::Drafts;
use crate::library::repo::{APPROVED, ROLES, Repo};
use crate::library::versions::check::{self, Checks, Good};
use crate::library::versions::ledger::Ledger;
use crate::library::versions::{merged, news};
use crate::library::way::Way;
use crate::skills::service::shipped;

pub(crate) fn copy(place: &Place) -> Result<Repo, Failure> {
    let open = Repo::open(&place.repo());
    let repo = open.ok_or_else(|| Failure::internal("git could not open the library's copy"))?;
    // One that nobody joined yet is looked at as the stricter kind until its first version says.
    let way = place.joined()?.map_or(Way::Signed, |state| state.way);
    Ok(Repo { way, ..repo })
}

/// One look: the repository asked, the newest good version taken, and the state as it is then. What
/// arrived is told once in the Inbox.
pub fn take(call: &Call) -> Result<State, Failure> {
    let place = Place::here(call);
    let asked = place.require()?;
    // Asked here, as proposing and approving look too: from another library than the one the company
    // names nothing new is taken.
    if let Some(why) =
        crate::library::company::waiting(&place, &crate::profile::context::current(call))?
    {
        let message = format!("this profile is not in your company's library yet: {why}");
        return Err(Failure::new("no_access", message));
    }
    let repo = copy(&place)?;
    // Asked outside the lock, as a slow host must not hold up a person's own change.
    let reached = repo.fetch(&asked.url);
    let heard = Heard::ask(&asked, &repo);
    let mut was = Vec::new();
    let (state, news) = place.alone(|| {
        let mut state = place.require()?;
        if state.url != asked.url {
            return Ok((state, News::default()));
        }
        was = state.refused.clone();
        state.problem = reached.err();
        state.asks_approval = heard.asks_approval.unwrap_or(state.asks_approval);
        let news = match state.way {
            _ if state.problem.is_some() => News::default(),
            Way::Signed => newer(&place, &repo.checking(), &mut state)?,
            Way::PullRequests => merged(&place, &repo, &mut state, heard.merges)?,
        };
        if state.problem.is_none() {
            state.checked_at = crate::shared::state::now_iso();
        }
        place.save(&state)?;
        Ok::<_, Failure>((state, news))
    })??;
    crate::library::audit::looked(call, &state, !news.good.is_empty(), &was);
    news::versions(call, &state, &news.good);
    if state.way == Way::PullRequests {
        news::refused(call, &state, repo.main());
    }
    news::roles(call, &state, &news.roles);
    news::paused(call, &state, &news.paused);
    // Outside the lock, and no reason to say the library was not looked at: each bot says its own problem.
    let _ = crate::library::bots::improve::look(call, &state);
    Ok(state)
}

/// What the host says beside its commits, asked outside the lock too.
#[derive(Default)]
struct Heard {
    /// None when it did not answer, or was not asked.
    merges: Option<Merges>,
    asks_approval: Option<Option<bool>>,
}

impl Heard {
    fn ask(state: &State, repo: &Repo) -> Heard {
        let at = crate::library::host::place(&state.url).ok();
        let Some(at) = at.filter(|_| state.way == Way::PullRequests) else {
            return Heard::default();
        };
        let new = repo.main().is_some_and(|main| main != state.version.commit);
        Heard {
            merges: if new || state.version.untold_since.is_some() || state.missing.is_some() {
                at.merges().ok()
            } else {
                None
            },
            asks_approval: at.asks_approval().ok(),
        }
    }
}

/// The version `number`, which this person signed, taken by this Mac like any other's.
pub fn taken(call: &Call, number: u32) -> Result<State, Failure> {
    let state = take(call)?;
    if state.version.number >= number {
        return Ok(state);
    }
    let why: Vec<String> = state.refused.iter().map(Refused::words).collect();
    let message = format!(
        "it was signed, and this Mac did not take it: {}",
        why.join("; ")
    );
    Err(Failure::internal(message))
}

/// What a look brought: the versions and the changes of roles that passed.
#[derive(Default)]
struct News {
    good: Vec<Good>,
    roles: Vec<RoleChange>,
    /// The Skills whose own copy went out of use.
    paused: Vec<String>,
}

/// What came after the version in use, the newest good one now in use.
fn newer(place: &Place, repo: &Repo, state: &mut State) -> Result<News, Failure> {
    let newest = |kind: &str| repo.marks(kind).last().map_or(0, |(n, _)| *n);
    if newest(APPROVED) <= state.version.number && newest(ROLES) <= state.roles {
        state.refused.clear();
        return Ok(News::default());
    }
    let roster = match roster(repo, &state.start) {
        Ok(roster) => roster,
        Err(why) => {
            state.problem = Some(why);
            return Ok(News::default());
        }
    };
    let checks = Checks {
        repo,
        start: &state.start,
        roster: &roster,
        shipped: &shipped()?,
    };
    let last = (state.version.number, state.version.commit.clone());
    let walked = checks.walk(last, state.ledger.clone());
    let was = state.clone();
    state.ledger = walked.ledger;
    let mut paused = Vec::new();
    if let Some(newest) = walked.good.last() {
        paused = used(place, repo, (&was, state), newest)?;
    }
    let mut refused = walked.refused;
    refused.retain(|(n, _)| *n > state.version.number);
    state.refused = Refused::all(refused, &roster.refused);
    let mut roles = roster.changes;
    roles.retain(|c| c.number > state.roles);
    state.roles = roles.last().map_or(state.roles, |c| c.number);
    Ok(News {
        good: walked.good,
        roles,
        paused,
    })
}

/// `newest` in use from now on, in `now`, which was `was`: the Skills whose own copy went out of use.
fn used(
    place: &Place,
    repo: &Repo,
    (was, now): (&State, &mut State),
    newest: &Good,
) -> Result<Vec<String>, Failure> {
    place.uses(newest)?;
    now.version = newest.into();
    let paused = Drafts::of(place, now).settle(repo, was, now);
    place.link_skills(now)?;
    Ok(paused)
}

/// The main branch as the host merged it, in use when it only went on and holds what a library may.
fn merged(
    place: &Place,
    repo: &Repo,
    state: &mut State,
    merges: Option<Merges>,
) -> Result<News, Failure> {
    state.refused.clear();
    let answered = merges.is_some();
    let read = match merges {
        Some(merges) => {
            state.missing = merges.missing;
            merges.read
        }
        None => Vec::new(),
    };
    let complete = answered && state.missing.is_none();
    let last = state.version.commit.clone();
    if repo.main().as_deref() == Some(&last) {
        if answered
            && let Some(since) = &state.version.untold_since
            && let Some(good) = merged::told_later(repo, (&state.start, since, &last), &read)
        {
            let since = untold(&good, complete).then(|| since.clone());
            state.version = (&good).into();
            state.version.untold_since = since;
        }
        return Ok(News::default());
    }
    // Without an answer the commits' own words are shown until there is one.
    let newest = merged::newest(repo, (&state.start, Some(&last)), &shipped()?, &read);
    let good = match newest {
        Ok(good) => good,
        Err((number, why)) => {
            state.refused.push(Refused::new("merge", number, &why));
            return Ok(News::default());
        }
    };
    let was = state.clone();
    state.ledger = Ledger::start(good.number, &good.commit);
    let paused = used(place, repo, (&was, state), &good)?;
    if untold(&good, complete) {
        state.version.untold_since = Some(last);
    }
    Ok(News {
        good: vec![good],
        paused,
        ..News::default()
    })
}

/// Whether the host is asked about `good` again: it did not answer, or named no pull request or no
/// approver of all its commits, which GitHub does only a moment after the merge. A commit that is an
/// hour old came without.
fn untold(good: &Good, answered: bool) -> bool {
    let hour_ago = crate::shared::state::now_ms() / 1000 - 3600;
    let whole = good.url.is_some() && good.approver.is_some();
    !answered || !whole && good.at.is_some_and(|at| at > hour_ago)
}

/// The people of the library that starts at `start`, with each change of roles since.
pub(crate) fn roster(repo: &Repo, start: &str) -> Result<Roster, String> {
    // A Skill Mesa ships since then may have the name of one in use: only new versions answer for it.
    let first = check::first(repo, start, &[])?;
    Ok(Roster::read(repo, start, first.number, first.people()?))
}

/// `take` started beside a session's start, which does not wait for it.
pub fn beside(profile: &str, profile_root: &str) {
    if !crate::library::company::looks(&Place::of(profile_root), profile) {
        return;
    }
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let Some(me) = crate::shared::self_path::me() else {
        return;
    };
    // One that does not start is made up for by the app's next look.
    let _ = Command::new(&me[0])
        .args(&me[1..])
        .args(["--profile", profile, "library", "take", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}

/// The library's row in `mesa doctor`, none for a profile that joined none.
pub fn doctor(profile_root: &str) -> Option<Value> {
    let row = |ok: bool, hint: String| json!({"name": "company library", "ok": ok, "hint": hint});
    if let Some(why) = crate::library::company::warning(Path::new(profile_root)) {
        return Some(row(false, why));
    }
    let state = match crate::library::company::in_use(&Place::of(profile_root)) {
        Ok(state) => state?,
        Err(failure) => return Some(row(false, failure.message)),
    };
    let uses = format!("this Mac uses version {}", state.version.number);
    if let Some(problem) = &state.problem {
        return Some(row(
            false,
            format!("{} could not be looked at, {uses}: {problem}", state.name),
        ));
    }
    if !state.refused.is_empty() {
        let why: Vec<String> = state.refused.iter().map(Refused::words).collect();
        return Some(row(
            false,
            format!("{}: {uses} and refused {}", state.name, why.join("; ")),
        ));
    }
    if state.started && state.asks_approval == Some(false) {
        return Some(row(
            false,
            crate::library::setup::start::no_approval(
                crate::library::host::Host::of(&state.url),
                true,
            ),
        ));
    }
    Some(row(true, String::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_is_asked_again_while_it_may_not_name_the_pull_request_yet() {
        let now = crate::shared::state::now_ms() / 1000;
        let good = |url: Option<&str>, at: i64| Good {
            url: url.map(str::to_owned),
            approver: Some("cy".into()),
            at: Some(at),
            ..Good::default()
        };
        assert!(untold(&good(None, now), true));
        assert!(untold(&good(Some("page"), now), false));
        assert!(!untold(&good(Some("page"), now), true));
        assert!(!untold(&good(None, now - 7200), true));
        // Of a rebase only the last commit is known by then.
        let part = Good {
            approver: None,
            ..good(Some("page"), now)
        };
        assert!(untold(&part, true));
    }
}
