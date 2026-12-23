//! What the Managed config says of the Company library (ADR-0043): whether there may be one on this Mac,
//! and which one a profile is in without its person joining it, by an invitation in the company's file.

use std::path::Path;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::folder::remove;
use crate::library::invitation::Invitation;
use crate::library::join::{By, enter};
use crate::library::news;
use crate::library::place::{Place, State};
use crate::profile::context;
use crate::profile::managed::{self, rules};

const SWITCH: &str = "library.enabled";
const KEY: &str = "library.invitation";

/// The library the company names on this Mac, and the profiles that are in it.
fn named() -> Result<Option<(Invitation, Vec<String>)>, Failure> {
    let Some(managed) = managed::current()?.filter(|_| !rules::off(SWITCH)) else {
        return Ok(None);
    };
    let Some(link) = managed.only(KEY).as_str() else {
        return Ok(None);
    };
    let invitation = Invitation::read(link).map_err(|why| Failure::new("managed_invalid", why))?;
    let profiles = managed.only("library.profiles").as_array();
    let profiles = profiles.into_iter().flatten().filter_map(Value::as_str);
    Ok(Some((invitation, profiles.map(str::to_owned).collect())))
}

/// The one the company names for `profile`.
fn ours(profile: &str) -> Result<Option<Invitation>, Failure> {
    let named = named()?.filter(|(_, profiles)| profiles.iter().any(|p| p == profile));
    Ok(named.map(|(invitation, _)| invitation))
}

fn is(state: &State, invitation: &Invitation) -> bool {
    state.url == invitation.url && state.start == invitation.start
}

/// The library this profile uses: the one it joined, and none while the company turned libraries off.
pub fn in_use(place: &Place) -> Result<Option<State>, Failure> {
    Ok(place.joined()?.filter(|_| !rules::off(SWITCH)))
}

/// What the company decides of `profile`'s library, for the app: that there is none, or which one this
/// profile, or another of this Mac, is in.
pub fn decides(profile: &str) -> Result<Option<&'static str>, Failure> {
    if rules::off(SWITCH) {
        return Ok(Some("off"));
    }
    Ok(named()?.map(
        |(_, profiles)| match profiles.iter().any(|p| p == profile) {
            true => "this-profile",
            false => "other-profile",
        },
    ))
}

/// Refuses a person's joining of another library than the company's, in every profile.
pub fn may_join(invitation: &Invitation) -> Result<(), Failure> {
    let other = |(theirs, _): &(Invitation, _)| {
        (&theirs.url, &theirs.start) != (&invitation.url, &invitation.start)
    };
    match named()?.is_some_and(|named| other(&named)) {
        true => Err(rules::blocked(
            KEY,
            "Joining another library is not allowed",
        )),
        false => Ok(()),
    }
}

/// Refuses to start a library where the company names one.
pub fn may_start() -> Result<(), Failure> {
    match named()?.is_some() {
        true => Err(rules::blocked(KEY, "Starting a library is not allowed")),
        false => Ok(()),
    }
}

/// Refuses to leave the library the company put this profile in, but no other it is still in.
pub fn may_leave(call: &Call) -> Result<(), Failure> {
    let ours = ours(&context::current(call))?;
    let state = Place::here(call).joined()?;
    match ours.zip(state).is_some_and(|(ours, s)| is(&s, &ours)) {
        true => Err(rules::blocked(KEY, "Leaving this library is not allowed")),
        false => Ok(()),
    }
}

/// Puts this profile in the library the company names for it, or at the start it names now, as when
/// the library's owner is lost. One that cannot be joined leaves what is there, and why is kept.
pub fn follow(call: &Call) -> Result<(), Failure> {
    let place = Place::here(call);
    linked(&place)?;
    let Some(invitation) = ours(&context::current(call))? else {
        return Ok(());
    };
    let there = || Ok::<_, Failure>(place.joined()?.is_some_and(|s| is(&s, &invitation)));
    if there()? {
        return Ok(());
    }
    match enter(call, &invitation, By::Company) {
        Ok((about, _)) => news::placed(call, &invitation.start, &about),
        // Another look may have been first.
        Err(_) if there()? => {}
        Err(failure) => return place.waits(&failure.message),
    }
    Ok(())
}

/// The links to its Skills, which the projects' own lead to, gone while the company turned libraries
/// off, so an agent that Mesa did not start has none either; and there again when they are on.
fn linked(place: &Place) -> Result<(), Failure> {
    let (off, there) = (rules::off(SWITCH), place.skills().exists());
    let Some(state) = place.joined()?.filter(|_| off == there) else {
        return Ok(());
    };
    place.alone(|| match off {
        true => remove(&place.skills()),
        false => place.link_skills(&state),
    })?
}

/// Why `profile` is not in the library the company names for it yet.
pub fn waiting(place: &Place, profile: &str) -> Result<Option<String>, Failure> {
    let Some(invitation) = ours(profile)? else {
        return Ok(None);
    };
    if place.joined()?.is_some_and(|s| is(&s, &invitation)) {
        return Ok(None);
    }
    let why = place.waiting();
    Ok(Some(why.unwrap_or_else(|| {
        "it joins by itself within five minutes".into()
    })))
}

/// What `mesa doctor` says of the profile at `root`: that it is not in the company's library yet, or
/// that no profile of this Mac is one the library is for.
pub fn warning(root: &Path) -> Option<String> {
    let (_, profiles) = named().ok()??;
    let all = root.parent()?;
    let there = |name: &String| all.join(name).join("config.yaml").exists();
    if !profiles.iter().any(there) {
        let names = profiles.join(", ");
        return Some(format!(
            "your company's library is for the profile {names}, and this Mac has none"
        ));
    }
    let place = Place::of(&root.to_string_lossy());
    let why = waiting(&place, &root.file_name()?.to_string_lossy()).ok()??;
    Some(format!(
        "this profile is not in your company's library yet: {why}"
    ))
}

/// Whether a look is worth starting for `profile`: it is in a library, one turned off too, whose links
/// the look takes away, or is to be.
pub fn looks(place: &Place, profile: &str) -> bool {
    matches!(place.joined(), Ok(Some(_))) || matches!(ours(profile), Ok(Some(_)))
}
