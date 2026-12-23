//! `mesa library move`: the library copied from GitHub to Bitbucket or back, with the whole history of its
//! main branch, so its first version keeps the id each invitation names. The old one stays as it is.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::desk::failed;
use crate::library::draft::Drafts;
use crate::library::host::{Host, Place as At, place};
use crate::library::invitation::Invitation;
use crate::library::place::{Place, State};
use crate::library::way::Way;

/// The place of the other host that `call` names.
fn target(call: &Call, from: &At) -> Result<At, Failure> {
    let host = match from.host {
        Host::GitHub => Host::Bitbucket,
        Host::Bitbucket => Host::GitHub,
    };
    let name = call.values.value("repository").unwrap_or(&from.name);
    let url = format!("https://{}/{}/{name}", host.site(), call.arg("company"));
    place(&url).map_err(|_| {
        Failure::usage(match host {
            Host::GitHub => "Type your company's name on GitHub, as in its address there.",
            Host::Bitbucket => "Type your workspace on Bitbucket, as in its address there.",
        })
        .with(json!({"field": "company"}))
    })
}

/// shortcut: a file kept in Git LFS is copied as its pointer alone; bring those over once a company
/// keeps one in a Skill.
pub fn relocate(call: &Call) -> Result<(Value, String), Failure> {
    let state = Place::here(call).require()?;
    let from = place(&state.url).map_err(Failure::usage)?;
    if state.way == Way::Signed {
        return Err(Failure::usage(
            "A library with signed approvals cannot move: only GitHub can enforce them.",
        )
        .with(json!({"reason": "signed"})));
    }
    let to = target(call, &from)?;
    let me = to.host.me().map_err(failed)?;
    let (old, new) = (from.repository(), to.repository());
    let (here, there) = (from.host.name(), to.host.name());
    if call.values.given("look") {
        let text = format!(
            "{} would copy {old} on {here}, with its history, to the new private repository {new} on {there}. Nothing was copied.",
            me.login
        );
        let data =
            json!({"moved": false, "account": me.login, "from": old, "to": new, "host": there});
        return Ok((data, text));
    }
    // The newest one first, so that nothing merged stays behind.
    let state = crate::library::take::take(call)?;
    let repo = crate::library::take::copy(&Place::here(call))?;
    let tip = repo.main().filter(|_| state.problem.is_none());
    let Some(tip) = tip.filter(|tip| *tip == state.version.commit) else {
        let why = state.problem.clone();
        let why = why.or_else(|| state.refused.first().map(|r| r.words()));
        return Err(Failure::usage(format!(
            "This Mac does not use the newest version of {old}, so nothing was copied. Mend that first: {}",
            why.unwrap_or_else(|| "it could not be read".into())
        )));
    };
    to.repository_for(&me, Way::PullRequests)
        .map_err(Failure::usage)?;
    let url = format!("https://{}/{new}", to.host.site());
    repo.send(&url, &tip, "refs/heads/main").map_err(|why| {
        Failure::internal(format!(
            "The new repository {new} is there, and nothing could be put in it: {why}"
        ))
    })?;
    let asks = to.ask_approval().0;
    let invitation = Invitation {
        url,
        start: state.start.clone(),
        name: state.name.clone(),
        from: Some(me.login),
    };
    let here_too = follows(call, &invitation, asks)?;
    let at = json!({"from": format!("{}/{old}", from.host.site()), "start": state.start});
    crate::library::audit::done(call, "library.moved", &new, at);
    let (link, access) = (invitation.link(), to.access_page());
    let text = format!(
        "Copied to {new} on {there}. {old} on {here} stays as it is until you delete it.\nNext: give your people access at {access}, and send them this, or your Macs the new file:\n{link}"
    );
    let data = json!({"moved": true, "from": old, "to": new, "repository": new, "host": there,
        "invitation": link, "access": access, "asksApproval": asks, "joined": here_too});
    Ok((data, text))
}

/// This Mac in the library at its new place, unless the company's file still names the old one: then it
/// changes over with the new file, as every other.
fn follows(call: &Call, invitation: &Invitation, asks: bool) -> Result<bool, Failure> {
    if crate::library::company::may_join(invitation).is_err() {
        return Ok(false);
    }
    crate::library::join::enter(call, invitation, crate::library::join::By::Mover)?;
    let place = Place::here(call);
    place.alone(|| {
        let mut state = place.require()?;
        (state.started, state.asks_approval) = (true, Some(asks));
        place.save(&state)
    })??;
    Ok(true)
}

/// Without the numbers of the pull requests at the old place, which are others at the new one.
pub fn forgets(call: &Call, state: &State) -> Result<(), Failure> {
    let drafts = Drafts::of(&Place::here(call), state);
    for mut draft in drafts.all().into_iter().filter(|d| d.sent.is_some()) {
        (draft.sent, draft.stands) = (None, None);
        drafts.save(&draft)?;
    }
    for mut link in crate::library::bots::link::all(call, &state.start)? {
        if link.sent.is_some() {
            (link.sent, link.stands) = (None, None);
            crate::library::bots::link::save(call, &link)?;
        }
    }
    Ok(())
}
