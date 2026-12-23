//! What a look at the host brings about proposals: one that waits for this person's yes, and one of their own
//! that came back. A host that does not answer is asked again at the next look.

use crate::cli::dispatch::Call;
use crate::library::bots::link;
use crate::library::host::merges::Stands;
use crate::library::people::desk::Desk;
use crate::library::place::{Place, State};
use crate::library::proposals::draft::{Draft, Drafts};
use crate::library::proposals::review::Review;
use crate::library::signing::own_key::OwnKey;
use crate::library::versions::news;
use crate::library::way::Way;

pub fn look(call: &Call, state: &State) {
    let Ok(at) = crate::library::host::place(&state.url) else {
        return;
    };
    let place = Place::here(call);
    let drafts = Drafts::of(&place, state);
    for draft in drafts.all() {
        let Some(number) = draft.sent else { continue };
        if state.way == Way::PullRequests {
            stands(call, &at, (&drafts, draft), number);
            continue;
        }
        let Ok(pull) = at.pull(number) else { continue };
        if pull.open || pull.merged.is_some() {
            continue;
        }
        let said = at.sent_back(number);
        let name = draft.name.clone();
        let mut back = draft;
        back.sent = None;
        if place
            .alone(|| drafts.save(&back))
            .is_ok_and(|saved| saved.is_ok())
        {
            news::sent_back(call, state, (&name, number), said);
        }
    }
    bots(call, state, &at);
    // Who has no key approves nothing.
    if state.way == Way::Signed && OwnKey::here(call).exists() {
        let _ = approvals(call, state, &at);
    }
}

/// How the pull request `number` of `draft` stands, kept with it, and told when it is news. One that is
/// done with is no longer its.
fn stands(
    call: &Call,
    at: &crate::library::host::Place,
    (drafts, mut draft): (&Drafts, Draft),
    number: u64,
) {
    let Ok(now) = at.stands(number) else { return };
    if draft.stands == Some(now) {
        return;
    }
    let done = matches!(now, Stands::Merged | Stands::Closed);
    draft.stands = (!done).then_some(now);
    draft.sent = (!done).then_some(number);
    let saved = Place::here(call).alone(|| {
        // It may have gone with the text it brought.
        let same = drafts
            .find(&draft.name)
            .is_some_and(|d| d.sent == Some(number));
        same && drafts.save(&draft).is_ok()
    });
    if saved.is_ok_and(|saved| saved) {
        news::stands(call, (&draft.name, &at.pull_page(number)), now);
    }
}

/// How the proposals of this person's bots stand, as `stands` does for their Skills.
fn bots(call: &Call, state: &State, at: &crate::library::host::Place) {
    for mut link in link::all(call, &state.start).unwrap_or_default() {
        let Some(number) = link.sent else { continue };
        let now = match state.way {
            Way::PullRequests => at.stands(number).ok(),
            Way::Signed => at.pull(number).ok().map(|pull| match pull.merged {
                Some(_) => Stands::Merged,
                None if pull.open => Stands::Open,
                None => Stands::Closed,
            }),
        };
        let Some(now) = now.filter(|now| link.stands != Some(*now)) else {
            continue;
        };
        let done = matches!(now, Stands::Merged | Stands::Closed);
        link.stands = (!done).then_some(now);
        link.sent = (!done).then_some(number);
        // One of the person's own that never got in came from no library.
        let saved = if link.proposed && now == Stands::Closed {
            link::drop(call, &link)
        } else {
            link::save(call, &link)
        };
        if saved.is_ok() {
            news::stands(call, (&link.item, &at.pull_page(number)), now);
        }
    }
}

fn approvals(call: &Call, state: &State, at: &crate::library::host::Place) -> Option<()> {
    let pulls = at.pulls().ok()?;
    // With the roles it was looked at with, as this person may have got the right since.
    let looked = |head: &str| format!("{head} {}", state.roles);
    let open: Vec<String> = pulls.iter().map(|p| looked(&p.head)).collect();
    if open.iter().all(|head| state.asked.contains(head)) {
        return Some(());
    }
    let desk = Desk::open(call).ok()?;
    let standing = desk.standing().ok()?;
    for pull in pulls {
        let head = pull.head.clone();
        if state.asked.contains(&looked(&head)) {
            continue;
        }
        if let Ok(review) = Review::read(&desk, &standing, pull)
            && review.refused.is_none()
        {
            let about = (&*review.author.login, &*review.title, review.pull.number);
            news::asked(call, state, &head, about);
        }
    }
    let place = Place::here(call);
    let kept = place.alone(|| {
        let mut state = place.require().ok()?;
        state.asked = open;
        place.save(&state).ok()
    });
    kept.ok()?
}
