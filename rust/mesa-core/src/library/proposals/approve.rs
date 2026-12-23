//! `mesa library proposals`, `proposal`, `approve` and `send-back`: a second person reads a change and signs
//! it with a touch, or sends it back with a sentence. The host merges first, as the mark names the commit
//! it makes; one that was merged and not signed reaches no Mac, and is signed by asking again.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::host::proposals::Pull;
use crate::library::people::desk::{Desk, Standing, failed};
use crate::library::people::roles::{self, Part, Right};
use crate::library::people::staff::Said;
use crate::library::proposals::review::Review;
use crate::library::repo::APPROVED;
use crate::library::versions::check;

/// The open proposals, and the merged one that waits for a signature.
pub fn waiting(desk: &Desk, at: &Standing) -> Result<Vec<Pull>, Failure> {
    let mut pulls = desk.at.pulls().map_err(failed)?;
    let main = desk.repo.main().unwrap_or_default();
    let unsigned = desk
        .repo
        .commits(Some(&at.commit), &main)
        .unwrap_or_default();
    if let Some(newest) = unsigned.first()
        && let Some(number) = desk.at.pull_with(&newest.id)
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
    if !pull.open && pull.merged.is_none() {
        return Err(Failure::usage(format!("proposal {number} is closed")));
    }
    let signed = |commit: &String| desk.repo.follows(commit, &at.commit);
    if pull.merged.as_ref().is_some_and(signed) {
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
    let commit = if review.pull.merged.is_some() {
        review.commit.clone()
    } else {
        merged(&desk, &review)?
    };
    // As every Mac will ask of the mark, before it is made.
    desk.checks(&at.shipped)
        .judged(at.last(), &at.ledger, at.next, (&commit, check::YES), me)
        .map_err(|why| unsigned(number, &why))?;
    let marked = desk.mark(&format!("{APPROVED}{}", at.next), &commit, check::YES);
    if let Err(failure) = marked {
        let took = crate::library::versions::take::take(call);
        let other = took.is_ok_and(|state| desk.repo.follows(&commit, &state.version.commit));
        return Err(if other {
            let message = format!("someone else approved proposal {number} in the same moment");
            Failure::usage(message)
        } else {
            unsigned(number, &failure.message)
        });
    }
    crate::library::versions::take::taken(call, at.next)?;
    let data = json!({"proposal": number, "items": items(&review.paths)});
    let mark = format!("{APPROVED}{}", at.next);
    crate::library::audit::done(call, "library.version_approved", &mark, data);
    let text = format!(
        "approved: {}. It is version {}, and every Mac takes it by itself.",
        review.title, at.next
    );
    Ok((
        json!({"number": number, "version": at.next, "title": review.title}),
        text,
    ))
}

fn unsigned(number: u64, why: &str) -> Failure {
    let message = format!(
        "proposal {number} is merged at GitHub and reaches no Mac, as it is not signed: {why}. Look at it again with mesa library proposal {number}."
    );
    Failure::new("not_signed", message)
}

/// The commit the host made of `review`: the very change that was read, right after the main branch it
/// was read with.
fn merged(desk: &Desk, review: &Review) -> Result<String, Failure> {
    let number = review.pull.number;
    let commit = desk.at.merge(&review.pull).map_err(|refusal| {
        let pull = desk.at.pull(number);
        if pull.is_ok_and(|p| p.merged.is_some()) {
            let message = format!(
                "someone else merged proposal {number} in the same moment, and may have signed it. Look again with mesa library proposals."
            );
            return Failure::new("not_merged", message);
        }
        let message = format!(
            "GitHub did not merge proposal {number}, and it reached no Mac: {}. Look at it again with mesa library proposal {number}.",
            refusal.said
        );
        Failure::new("not_merged", message)
    })?;
    let odd = |why: &str| unsigned(number, why);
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
    let me = desk.one_of()?;
    let why =
        crate::shared::text::untrusted::typeable(call.values.value("why").unwrap_or_default());
    let why = why.trim();
    if why.is_empty() || crate::decisions::guardrail::patterns::secret(why).is_some() {
        return Err(Failure::usage(
            "say in a sentence what to change, with --why, and no key in it",
        ));
    }
    let number = number(call)?;
    let pull = desk.at.pull(number).map_err(failed)?;
    if !pull.open {
        let message = format!(
            "proposal {number} is not open. What is merged can no longer be sent back: a new proposal can take it out"
        );
        return Err(Failure::usage(message));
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
    if !check::approves(me) {
        let right = Right::Approve(Part::Skills);
        let why = check::allowed(me, "skills/").err();
        return Err(Failure::usage(why.unwrap_or(roles::refusal(right))));
    }
    for path in paths
        .iter()
        .flatten()
        .filter(|p| roles::needed(p).is_some())
    {
        check::allowed(me, path).map_err(Failure::usage)?;
    }
    desk.at.send_back(&pull, why).map_err(failed)?;
    let data = json!({"items": items(&paths.clone().unwrap_or_default())});
    crate::library::audit::done(
        call,
        "library.sent_back",
        &format!("proposal-{number}"),
        data,
    );
    let text = format!("proposal {number} went back to its author, with your sentence");
    Ok((json!({"number": number, "why": why}), text))
}

/// What `paths` are parts of, each once.
fn items(paths: &[String]) -> Vec<&str> {
    let mut items: Vec<&str> = paths
        .iter()
        .map(|p| crate::library::versions::ledger::item(p))
        .collect();
    items.dedup();
    items
}
