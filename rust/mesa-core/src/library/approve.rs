//! `mesa library proposals`, `proposal`, `approve` and `send-back`: a second person reads a change and signs
//! it with a touch, or sends it back with a sentence. The host merges first, as the mark names the commit
//! it makes; one that was merged and not signed reaches no Mac, and is signed by asking again.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::check;
use crate::library::desk::{Desk, Standing, failed};
use crate::library::host_proposals::Pull;
use crate::library::repo::APPROVED;
use crate::library::review::Review;
use crate::library::roles;
use crate::library::staff::Said;

/// The open proposals, and the merged one that waits for a signature.
pub fn waiting(desk: &Desk, at: &Standing) -> Result<Vec<Pull>, Failure> {
    let mut pulls = desk.at.pulls().map_err(failed)?;
    let main = desk.repo.main().unwrap_or_default();
    let unsigned = desk
        .repo
        .commits(Some(&at.commit), &main)
        .unwrap_or_default();
    if let Some(newest) = unsigned.first()
        && let Some(number) = desk.at.brought(&newest.id)
        && let Ok(pull) = desk.at.pull(number)
    {
        pulls.insert(0, pull);
    }
    Ok(pulls)
}

pub fn proposals(call: &Call) -> Said {
    let desk = Desk::open(call)?;
    let at = desk.standing()?;
    let mut rows: Vec<Value> = Vec::new();
    let mut lines = Vec::new();
    for pull in waiting(&desk, &at)? {
        let number = pull.number;
        match Review::read(&desk, &at, pull) {
            Ok(review) => {
                rows.push(review.row(&desk));
                lines.push(review.line());
            }
            Err(why) => {
                rows.push(json!({"number": number, "may": false, "refused": why}));
                lines.push(format!("{number}  ! no Mac would take it: {why}"));
            }
        }
    }
    let text = if lines.is_empty() {
        "nothing waits for an approval".to_owned()
    } else {
        lines.join("\n")
    };
    Ok((json!({"proposals": rows}), text))
}

fn number(call: &Call) -> Result<u64, Failure> {
    let number = call.arg("number").parse();
    number.map_err(|_| Failure::usage("a proposal has a number; mesa library proposals lists them"))
}

fn read(call: &Call, desk: &Desk, at: &Standing) -> Result<Review, Failure> {
    let number = number(call)?;
    let pull = desk.at.pull(number).map_err(failed)?;
    if !pull.open && !pull.merged {
        return Err(Failure::usage(format!("proposal {number} is closed")));
    }
    let main = desk.repo.main().unwrap_or_default();
    if pull.merged && main == at.commit {
        let message = format!("proposal {number} was approved already");
        return Err(Failure::usage(message));
    }
    Review::read(desk, at, pull)
        .map_err(|why| Failure::usage(format!("no Mac would take proposal {number}: {why}")))
}

pub fn proposal(call: &Call) -> Said {
    let desk = Desk::open(call)?;
    let at = desk.standing()?;
    read(call, &desk, &at)?.whole(&desk)
}

pub fn approve(call: &Call) -> Said {
    let desk = Desk::open(call)?;
    let me = desk.signer()?;
    let at = desk.standing()?;
    let review = read(call, &desk, &at)?;
    let number = review.pull.number;
    if let Some(why) = &review.refused {
        return Err(Failure::usage(format!(
            "you cannot approve proposal {number}: {why}"
        )));
    }
    let id = review.id(&desk);
    if id.is_none() || id.as_deref() != call.values.value("seen") {
        let message = format!(
            "look at the whole change with mesa library proposal {number}, and give the id it shows with --seen; nothing was approved"
        );
        return Err(Failure::usage(message));
    }
    let commit = if review.pull.merged {
        review.commit.clone()
    } else {
        merged(&desk, &review)?
    };
    // As every Mac will ask of the mark, before it is made.
    let unsigned = |why: String| {
        let message = format!(
            "proposal {number} is merged at GitHub and reaches no Mac, as it is not signed: {why}. Look at it again with mesa library proposal {number}."
        );
        Failure::new("not_signed", message)
    };
    let last = (at.number, at.commit.as_str());
    let checks = desk.checks(&at.shipped);
    checks
        .judged(last, &at.ledger, at.next, (&commit, "Yes\n"), me)
        .map_err(unsigned)?;
    desk.mark(&format!("{APPROVED}{}", at.next), &commit, "Yes\n")
        .map_err(|failure| unsigned(failure.message))?;
    let state = crate::library::take::take(call)?;
    if state.version.number < at.next {
        let why: Vec<String> = state.refused.iter().map(|r| r.words()).collect();
        let message = format!(
            "it was signed, and this Mac did not take it: {}",
            why.join("; ")
        );
        return Err(Failure::internal(message));
    }
    let text = format!(
        "approved: {}. It is version {}, and every Mac takes it by itself.",
        review.title, at.next
    );
    Ok((
        json!({"number": number, "version": at.next, "title": review.title}),
        text,
    ))
}

/// The commit the host made of `review`: the very change that was read, right after the main branch it
/// was read with.
fn merged(desk: &Desk, review: &Review) -> Result<String, Failure> {
    let commit = desk.at.merge(&review.pull).map_err(failed)?;
    let odd = |why: &str| {
        let message = format!(
            "proposal {0} is merged at GitHub and not signed: {why}. Look at it again with mesa library proposal {0}.",
            review.pull.number
        );
        Failure::new("not_signed", message)
    };
    desk.repo.fetch(&desk.state.url).map_err(|why| odd(&why))?;
    let repo = &desk.repo;
    let after = repo
        .commits(Some(&review.main), &commit)
        .unwrap_or_default();
    let one =
        after.len() == 1 && after[0].id == commit && after[0].parents == [review.main.clone()];
    let same = || {
        let trees = (repo.sure_tree(&commit), repo.sure_tree(&review.commit));
        matches!(trees, (Ok(made), Ok(read)) if made == read)
    };
    if one && repo.in_main(&commit) && same() {
        return Ok(commit);
    }
    Err(odd("something else was merged in the same moment"))
}

pub fn send_back(call: &Call) -> Said {
    let desk = Desk::open(call)?;
    let me = desk.mine().ok_or_else(|| {
        Failure::usage(format!("you are not one of {}'s people", desk.state.name))
    })?;
    let why = crate::shared::untrusted::typeable(call.values.value("why").unwrap_or_default());
    let why = why.trim();
    if why.is_empty() || crate::decisions::guardrail_patterns::secret(why).is_some() {
        return Err(Failure::usage(
            "say in a sentence what to change, with --why, and no key in it",
        ));
    }
    let number = number(call)?;
    let pull = desk.at.pull(number).map_err(failed)?;
    if !pull.open {
        return Err(Failure::usage(format!("proposal {number} is not open")));
    }
    // One that no Mac would take can be sent back too, so its files say who may.
    let head = desk
        .repo
        .bring(&desk.state.url, number)
        .filter(|h| *h == pull.head);
    let paths = head.and_then(|head| {
        let commit = desk.repo.commits(None, &head)?.into_iter().next()?;
        let before = desk.repo.tree(commit.parents.first()?).ok()?;
        Some(check::differing(&before, &desk.repo.tree(&head).ok()?))
    });
    let mut rights = paths.iter().flatten().map(|p| roles::needed(p));
    let odd = || rights.clone().any(|r| r.is_none());
    let right = if paths.is_none() || odd() {
        Some(roles::Right::Settings)
    } else {
        rights.find(|r| r.is_some_and(|r| !me.may(r))).flatten()
    };
    if let Some(right) = right.filter(|r| !me.may(*r)) {
        return Err(Failure::usage(roles::refusal(right)));
    }
    desk.at.send_back(&pull, why).map_err(failed)?;
    let text = format!("proposal {number} went back to its author, with your sentence");
    Ok((json!({"number": number, "why": why}), text))
}
