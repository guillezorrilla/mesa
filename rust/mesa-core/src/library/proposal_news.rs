//! What a look at the host brings about proposals: one that waits for this person's yes, and one of their own
//! that came back. A host that does not answer is asked again at the next look.

use crate::cli::dispatch::Call;
use crate::library::desk::Desk;
use crate::library::draft::Drafts;
use crate::library::news;
use crate::library::own_key::OwnKey;
use crate::library::place::{Place, State};
use crate::library::review::Review;

pub fn look(call: &Call, state: &State) {
    let Ok(at) = crate::library::host::place(&state.url) else {
        return;
    };
    let place = Place::here(call);
    let drafts = Drafts::of(&place, state);
    for draft in drafts.all() {
        let Some(number) = draft.sent else { continue };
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
    // Who has no key approves nothing.
    if OwnKey::here(call).exists() {
        let _ = approvals(call, state, &at);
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
