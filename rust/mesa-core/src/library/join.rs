//! Joining a Company library by an invitation: what it is and who decides in it shown first, then its
//! newest good version taken from the first one the invitation names.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::check::{self, Good};
use crate::library::invitation::Invitation;
use crate::library::place::{Place, State, remove};
use crate::library::repo::Repo;
use crate::library::roles::Role;
use crate::library::take::shipped;

const MEANS: &str = "Joining lets this library's approvers send instructions to the agents on this Mac: approved Skills arrive by themselves.";

/// `mesa library join`: without `yes`, only what joining means.
pub fn join(call: &Call, link: &str, yes: bool) -> Result<(Value, String), Failure> {
    let invitation = Invitation::read(link).map_err(Failure::usage)?;
    let at = crate::library::host::place(&invitation.url).map_err(Failure::usage)?;
    let place = Place::here(call);
    let before = place.joined()?;
    if let Some(state) = &before
        && state.url != invitation.url
    {
        let message = format!(
            "this profile is in {}'s library; leave it first",
            state.name
        );
        return Err(Failure::usage(message));
    }
    // Looked at in a folder of its own, so an invitation that fails leaves what is there.
    let id = crate::shared::state::uuid().unwrap_or_default();
    let trial = Place {
        dir: place.dir.with_file_name(format!("library-{id}")),
    };
    let done = tried(&trial, &invitation).and_then(|(good, refused)| {
        let name = company(&good)?;
        let who = |role: Role| -> Vec<String> {
            let of = good.people.iter().filter(|p| p.role == role);
            of.map(|p| p.login.clone()).collect()
        };
        let (admins, approvers) = (who(Role::Admin), who(Role::Approver));
        let skills = crate::library::content::skills(&good.files);
        let mut data = json!({
            "joined": yes, "name": name, "url": invitation.url, "owner": at.owner,
            "profile": crate::profile::context::current(call), "version": good.number,
            "admins": admins, "approvers": approvers, "skills": skills, "means": MEANS,
        });
        // A new first version for a library already joined: what a company does after a theft, and what
        // a thief would send.
        let restarts = before.as_ref().is_some_and(|s| s.start != invitation.start);
        data["restarts"] = json!(restarts);
        let warning = if restarts {
            "\nThis Mac is in this library already. The invitation starts it again from another version, with the people below: go on only if your company told you to."
        } else {
            ""
        };
        let about = format!(
            "{name}, at github.com/{}/{}{warning}\nadmins: {}\napprovers: {}\nSkills: {}\n{MEANS}",
            at.owner,
            at.name,
            admins.join(", "),
            approvers.join(", "),
            skills.join(", "),
        );
        if !yes {
            return Ok((data, format!("{about}\nRun it again with --yes to join.")));
        }
        let now = crate::shared::state::now_iso();
        let state = State {
            url: invitation.url.clone(),
            start: invitation.start.clone(),
            name,
            joined_at: before.as_ref().map_or(now.clone(), |s| s.joined_at.clone()),
            version: (&good).into(),
            off: before.map(|s| s.off).unwrap_or_default(),
            refused,
            checked_at: now,
            problem: None,
        };
        place.alone(|| {
            remove(&place.repo())?;
            std::fs::rename(trial.repo(), place.repo())
                .map_err(|e| Failure::internal(format!("the library's copy: {e}")))?;
            place.uses(&good)?;
            place.link_skills(&state.off)?;
            place.save(&state)
        })??;
        data["state"] = json!(state);
        Ok((data, format!("joined {about}")))
    });
    let _ = remove(&trial.dir);
    done
}

type Tried = (Good, Vec<crate::library::place::Refused>);

/// The newest good version of the library `invitation` names, fetched into `trial`.
fn tried(trial: &Place, invitation: &Invitation) -> Result<Tried, Failure> {
    let shipped = shipped()?;
    let repo = Repo::open(&trial.repo())
        .ok_or_else(|| Failure::internal("git could not make the library's copy"))?;
    repo.fetch(&invitation.url).map_err(|why| {
        let message = format!(
            "the library could not be read; are you signed in to GitHub and invited there? {why}"
        );
        Failure::internal(message)
    })?;
    let first = check::first(&repo, &invitation.start, &shipped)
        .map_err(|why| Failure::usage(format!("this library cannot be used: {why}")))?;
    let host = crate::library::host::place(&invitation.url)
        .map_err(Failure::usage)?
        .host;
    let mut walked = check::walk(&repo, host, first.clone(), &shipped);
    let good = walked.good.pop().unwrap_or(first);
    let later = walked.refused.into_iter().filter(|(n, _)| *n > good.number);
    let refused = later.map(|(number, why)| crate::library::place::Refused { number, why });
    let refused = refused.collect();
    Ok((good, refused))
}

/// The company's name as its library says it.
fn company(good: &Good) -> Result<String, Failure> {
    let file = good.files.iter().find(|f| f.path == "library.yaml");
    let text = file.map(|f| String::from_utf8_lossy(&f.bytes));
    crate::library::content::name(&text.unwrap_or_default()).map_err(Failure::usage)
}
