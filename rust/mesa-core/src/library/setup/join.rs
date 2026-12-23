//! Joining a Company library by an invitation: what it is and who decides in it shown first, then its
//! newest good version taken from the first one the invitation names.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::host::Host;
use crate::library::people::role_marks::Roster;
use crate::library::people::roles::Role;
use crate::library::place::{Place, Refused, State};
use crate::library::repo::Repo;
use crate::library::setup::invitation::Invitation;
use crate::library::versions::check::{self, Checks, Good};
use crate::library::versions::folder::remove;
use crate::library::versions::ledger::Ledger;
use crate::library::versions::take::copy;
use crate::library::versions::{content, merged};
use crate::library::way::Way;

const MERGES: &str = "Joining lets whoever may merge into this repository send instructions to the agents on this Mac: what is merged there arrives by itself.";
const MEANS: &str = "Joining lets this library's approvers send instructions to the agents on this Mac: approved Skills arrive by themselves.";

/// `mesa library join`: without `--yes`, only what joining means.
pub fn join(call: &Call, link: &str) -> Result<(Value, String), Failure> {
    let invitation = Invitation::read(link).map_err(Failure::usage)?;
    crate::library::company::may_join(&invitation)?;
    let by = match call.values.given("yes") {
        true => By::Person,
        false => By::Looking,
    };
    enter(call, &invitation, by)
}

/// Who joins: nobody yet, a person who read what it means, or the company by its Managed config, which
/// may put another library or another start in the place of what is there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum By {
    Looking,
    Person,
    /// The person who copied the library to its new place.
    Mover,
    Company,
}

/// Into the library of `invitation`; for one who is looking, only what that means.
pub fn enter(call: &Call, invitation: &Invitation, by: By) -> Result<(Value, String), Failure> {
    let at = crate::library::host::place(&invitation.url).map_err(Failure::usage)?;
    let place = Place::here(call);
    let before = place.joined()?;
    // The same library at another place, which only its first version says so far: what is there is
    // looked at below, and a person reads both places.
    let moved = before.as_ref().filter(|s| {
        s.url != invitation.url && s.start == invitation.start && s.way == Way::PullRequests
    });
    if let Some(state) = &before
        && state.url != invitation.url
        && moved.is_none()
        && by != By::Company
    {
        let message = format!(
            "this profile is in {}'s library, and an invitation to another repository cannot replace it",
            state.name
        );
        return Err(Failure::usage(message));
    }
    // Looked at in a folder of its own, so an invitation that fails leaves what is there.
    let trial = place.trial();
    // The same library again goes on from the version this Mac has.
    let same = before
        .as_ref()
        .filter(|s| s.start == invitation.start && (s.url == invitation.url || moved.is_some()));
    let last = same.map(|s| s.version.commit.as_str());
    let done = tried(&trial, invitation, last).and_then(|found| {
        let Tried {
            way,
            good,
            ledger,
            roster,
            refused,
        } = found;
        let name = company(&good)?;
        let who = |role: Role| -> Vec<String> {
            let of = roster.now().iter().filter(|p| p.role == role);
            of.map(|p| p.login.clone()).collect()
        };
        let [owner, admins, approvers] = [Role::Owner, Role::Admin, Role::Approver].map(who);
        let owner = owner.into_iter().next().unwrap_or_default();
        let signed = way == Way::Signed;
        let means = if signed { MEANS } else { MERGES };
        let repository = format!("{}/{}", at.host.site(), at.repository());
        let skills = content::folders(good.files.iter().map(|f| &*f.path), "skills/");
        // What is at a new place may call itself anything: a person reads the name they know.
        let known = moved.map_or(&name, |state| &state.name);
        let mut data = json!({
            "joined": by != By::Looking, "name": known, "url": invitation.url, "repository": repository,
            "profile": crate::profile::context::current(call), "version": good.number,
            "owner": signed.then_some(&owner), "admins": admins, "approvers": approvers, "skills": skills, "means": means, "way": way,
            "from": invitation.from,
        });
        let from_place = moved.map(|state| repository_of(&state.url));
        data["moves"] = json!(from_place.as_ref().map(|from| json!({"from": from, "to": repository})));
        // The library before it, for the notice of a move nobody here asked for.
        data["instead"] = json!(before.as_ref().map(|s| &s.name));
        let replaced = before.as_ref().filter(|s| s.start != invitation.start);
        if let Some(state) = replaced
            && !signed
            && by != By::Company
        {
            let message = format!(
                "this profile is in {}'s library already, from another start. If its people told you to join again, leave it first: mesa library leave",
                state.name
            );
            return Err(Failure::usage(message));
        }
        let warning = replaced.map(|state| {
            let now = replaces(&place, state);
            data["replaces"] = json!({"name": state.name, "owner": now});
            replacing(state, now.as_deref(), &owner)
        });
        let from = match &invitation.from {
            Some(from) => format!("The invitation says it is from {from}. Mesa cannot check that."),
            None => "The invitation does not say who it is from.".into(),
        };
        let people = if signed {
            format!(
                "Every change is signed by two people.\nowner: {owner}\nadmins: {}\napprovers: {}",
                admins.join(", "),
                approvers.join(", ")
            )
        } else {
            "Changes are pull requests there, approved by that repository's own rules.".into()
        };
        let moving = from_place.as_ref().map(|old| moving(known, old, &repository));
        let warning = warning.or(moving);
        let about = format!(
            "{}{known}, at {repository}\n{from}\n{people}\nSkills: {}\n{means}",
            warning.unwrap_or_default(),
            skills.join(", "),
        );
        if by == By::Looking {
            let how = match (replaced, moved) {
                (Some(_), _) => format!("--yes --new-owner {owner}"),
                (_, Some(_)) => format!("--yes --new-place {repository}"),
                _ => "--yes".into(),
            };
            return Ok((data, format!("{about}\nTo go on, run it again with {how}.")));
        }
        if by == By::Person && replaced.is_some() && call.values.value("new-owner") != Some(owner.as_str()) {
            let message = format!("{about}\nTo go on, name the new owner with --new-owner");
            return Err(Failure::usage(message));
        }
        if by == By::Person
            && moved.is_some()
            && call.values.value("new-place") != Some(repository.as_str())
        {
            let message = format!("{about}\nTo go on, name the new place with --new-place");
            return Err(Failure::usage(message));
        }
        // What this person set stays with the library it was set for.
        let before = before
            .clone()
            .filter(|s| s.url == invitation.url || s.start == invitation.start);
        let now = crate::shared::state::now_iso();
        let state = State {
            url: invitation.url.clone(),
            start: invitation.start.clone(),
            name,
            way,
            started: before.as_ref().is_some_and(|s| s.started),
            asks_approval: before
                .as_ref()
                .filter(|_| moved.is_none())
                .and_then(|s| s.asks_approval),
            joined_at: before.as_ref().map_or(now.clone(), |s| s.joined_at.clone()),
            version: (&good).into(),
            ledger,
            off: before.map(|s| s.off).unwrap_or_default(),
            roles: roster.changes.last().map_or(0, |c| c.number),
            refused,
            asked: Vec::new(),
            checked_at: now,
            problem: None,
        };
        place.alone(|| {
            remove(&place.repo())?;
            remove(&place.dir.join("waiting"))?;
            std::fs::rename(trial.repo(), place.repo())
                .map_err(|e| Failure::internal(format!("the library's copy: {e}")))?;
            place.uses(&good)?;
            place.link_skills(&state)?;
            place.save(&state)
        })??;
        if moved.is_some() {
            crate::library::setup::relocate::forgets(call, &state)?;
        }
        data["state"] = json!(state);
        crate::library::audit::done(call, "library.joined", &at.repository(), json!({"start": state.start, "byCompany": by == By::Company}));
        Ok((data, format!("joined {about}")))
    });
    let _ = remove(&trial.dir);
    done
}

/// `<site>/<owner>/<name>` of the library at `url`.
fn repository_of(url: &str) -> String {
    let at = crate::library::host::place(url);
    at.map_or(url.to_owned(), |at| {
        format!("{}/{}", at.host.site(), at.repository())
    })
}

/// What a person reads before their library is taken from another place. Whoever could read the old one
/// can make a copy that has all of it, so only the person can tell a move from a forged one.
fn moving(name: &str, old: &str, new: &str) -> String {
    format!(
        "THIS CHANGES WHERE YOUR SHARED SKILLS COME FROM.\nNow: {old}\nFrom now on: {new}\n\
         It holds the version this Mac has. That does not show who made it: anyone who could open the old \
         place could copy it.\nIf you did not expect this, stop, and ask someone at {name} whom you \
         know, in person or by phone. Do not answer the message it came in.\n\n"
    )
}

/// The owner of the library this profile is in, as its own copy has it.
fn replaces(place: &Place, state: &State) -> Option<String> {
    let repo = Repo::open(&place.repo())?;
    let roster = crate::library::versions::take::roster(&repo, &state.start).ok()?;
    let owner = roster.now().iter().find(|p| p.role == Role::Owner)?;
    Some(owner.login.clone())
}

/// What a person reads before the library they are in gets a new owner: the one invitation that is
/// worth forging, so it looks like no first one.
fn replacing(state: &State, old: Option<&str>, new: &str) -> String {
    let name = &state.name;
    let old = old.unwrap_or("someone this Mac cannot name");
    format!(
        "THIS REPLACES THE OWNER OF A LIBRARY YOU ARE IN. It is not a first invitation.\n\
         You are in {name}'s library, whose owner is {old}. From now on its owner would be {new}, \
         who decides who may send instructions to the agents on this Mac.\n\
         If you did not expect this, stop, and ask someone at {name} whom you know, in person or by \
         phone. Do not answer the message it came in.\n\n"
    )
}

/// The newest good version of the library `invitation` names, fetched into `trial`, its people, and
/// every mark that was refused.
struct Tried {
    way: Way,
    good: Good,
    ledger: Ledger,
    roster: Roster,
    refused: Vec<Refused>,
}

fn tried(trial: &Place, invitation: &Invitation, last: Option<&str>) -> Result<Tried, Failure> {
    let shipped = crate::skills::service::shipped()?;
    // The main branch first, which says what else there is.
    let mut repo = Repo {
        way: Way::PullRequests,
        ..copy(trial)?
    };
    let host = Host::of(&invitation.url);
    let fetched = |repo: &Repo| {
        repo.fetch(&invitation.url).map_err(|why| {
            let message = format!(
                "the library could not be read; are you signed in to {} and invited there? {why}",
                host.name()
            );
            Failure::new("no_access", message)
        })
    };
    fetched(&repo)?;
    let unusable = |why: String| Failure::usage(format!("this library cannot be used: {why}"));
    repo.way = Way::of(&repo, &invitation.start).map_err(unusable)?;
    if repo.way == Way::PullRequests {
        return by_merges(&repo, invitation, last, &shipped).map_err(unusable);
    }
    if host != Host::GitHub {
        let why = "signed approvals are for a library at GitHub";
        return Err(unusable(why.into()));
    }
    fetched(&repo)?;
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
    let merges = crate::library::host::place(&invitation.url)?.merges();
    let newest = merged::newest(repo, (start, last), shipped, &merges.unwrap_or_default());
    let good = newest.map_err(|(_, why)| why)?;
    Ok(Tried {
        way: Way::PullRequests,
        ledger: Ledger::start(good.number, &good.commit),
        good,
        roster: Roster::default(),
        refused: Vec::new(),
    })
}

/// The company's name as its library says it.
fn company(good: &Good) -> Result<String, Failure> {
    content::name(&good.text("library.yaml")).map_err(Failure::usage)
}
