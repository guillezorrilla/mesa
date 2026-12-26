//! A Bitbucket repository's pull requests for the Reviews list, asking again only for what changed: one
//! query says of each when it moved and how many comments it has, and the rest is as it was kept.

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::prs::list::bitbucket::found;
use crate::prs::list::kept::{Kept, Row};
use crate::prs::list::pr::{Listed, Pr};
use crate::prs::queue::bitbucket::{Own, read_each};
use crate::prs::reach::asked::Asked;
use crate::prs::reach::bitbucket::{BATCH, LIMITED, batch, number_of, unread};
use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::fields::user;
use crate::shared::at_once::at_once;

/// How old an open row that shows may be: its checks, conflicts and resolved threads move unseen.
const SHOWN_MS: i64 = 10 * 60_000;
/// How old any other may be.
const KEPT_MS: i64 = 60 * 60_000;

/// The states a list with the closed ones asks for, in twg's words, the open ones first.
const STATES: [&str; 4] = ["OPEN", "MERGED", "DECLINED", "SUPERSEDED"];

/// One look at a repository's list.
pub(super) struct Look<'a> {
    pub call: &'a Call,
    pub repo: &'a str,
    /// The ones that closed lately too.
    pub done: bool,
    /// The rows that show are read again, whatever is kept of them.
    pub fresh: bool,
    /// Bitbucket asked Mesa to wait, here or in another repository, as the limit is the account's: nothing
    /// more is asked.
    pub waits: &'a AtomicBool,
    pub asked: &'a Asked,
    /// Whether a pull request shows for me.
    pub shows: &'a (dyn Fn(&Pr, &str) -> bool + Sync),
}

impl Look<'_> {
    fn waits(&self) -> bool {
        self.waits.load(Ordering::Relaxed)
    }
}

/// The pull requests others wrote and my own open ones, and whether Bitbucket asked Mesa to wait: then they
/// are as they were kept, as far as they could not be read. `None` for a twg that does not answer in time.
pub(super) fn read(look: &Look) -> Option<Result<(Listed, bool), ReadFailure>> {
    let read = read_what_changed(look);
    if let Some(Ok((_, true))) = read {
        look.waits.store(true, Ordering::Relaxed);
    }
    read
}

fn read_what_changed(look: &Look) -> Option<Result<(Listed, bool), ReadFailure>> {
    let repo = look.repo;
    let mut waits = look.waits();
    let mut kept = Kept::open(look.call, repo);
    // One that closes leaves the open ones, so the closed ones are asked for again then, or in time.
    let asks_closed = look.done && (waits || look.fresh || kept.closed(KEPT_MS).is_none());
    let states = if asks_closed {
        &STATES[..]
    } else {
        &STATES[..1]
    };
    let (who, mut lists): (_, Vec<_>) = match waits {
        true => {
            let none = states.iter().map(|_| Some(Err((LIMITED, None))));
            (Err((LIMITED, None)), none.collect())
        }
        // Both run before either is judged.
        false => std::thread::scope(|s| {
            let who = s.spawn(|| look.asked.me(repo));
            let lists = at_once(states.iter(), |state| found(repo, state));
            (who.join().unwrap_or(Err(("failed", None))), lists)
        }),
    };
    match who {
        Ok(me) => kept.read_as(&me),
        Err(("timeout", _)) => return None,
        Err((LIMITED, _)) => waits = true,
        Err(failure) => return Some(Err(failure)),
    }

    let closed = lists.split_off(1);
    let mut rows = match rows_of(&STATES[..1], lists, &kept, &mut waits)? {
        Ok(rows) => rows,
        Err(failure) => return Some(Err(failure)),
    };
    let has = |rows: &[Row], n: &str| rows.iter().any(|(one, _)| one == n);
    if !waits && !kept.numbers("OPEN").iter().all(|n| has(&rows, n)) {
        kept.put_closed(None);
    }
    if look.done {
        let mut closed = closed_rows(repo, closed, &mut kept, &mut waits);
        // One that closed between two of the reads is in both.
        closed.retain(|(n, _)| !has(&rows, n));
        rows.extend(closed);
        // One that closed after the closed ones were read is in neither: the next read looks again.
        if !waits && !kept.numbers("OPEN").iter().all(|n| has(&rows, n)) {
            kept.put_closed(None);
        }
    }

    if !waits {
        kept.retain(|n, state| rows.iter().any(|r| r.0 == n) || (!look.done && state != "OPEN"));
        let moved = rows
            .iter()
            .filter(|(n, seen)| !still_good(look, &kept, n, seen));
        let moved: Vec<Row> = moved.cloned().collect();
        for some in moved.chunks(BATCH) {
            if look.waits() {
                waits = true;
                break;
            }
            match read_again(repo, some, &mut kept)? {
                Ok(()) => kept.save(),
                Err((LIMITED, _)) => {
                    waits = true;
                    break;
                }
                Err(failure) => return Some(Err(failure)),
            }
        }
    }
    if !waits {
        waits = read_own(look, &rows, &mut kept);
    }
    kept.save();

    let (mut prs, mut missing) = (Vec::new(), Vec::new());
    for (n, _) in rows {
        match kept.pr(&n) {
            Some(pr) => prs.push(pr),
            None if waits => {}
            None => missing.push(Some(n)),
        }
    }
    let me = kept.me;
    Some(Ok((Listed { me, prs, missing }, waits)))
}

/// The closed ones: of `lists`, or when they were not asked for the kept ones, asked for now when those are
/// not good any more.
fn closed_rows(
    repo: &str,
    lists: Vec<Option<Result<Vec<Value>, ReadFailure>>>,
    kept: &mut Kept,
    waits: &mut bool,
) -> Vec<Row> {
    let lists = match (lists.is_empty(), kept.closed(KEPT_MS)) {
        (true, Some(rows)) => return rows,
        (true, None) if *waits => return Vec::new(),
        (true, None) => at_once(STATES[1..].iter(), |state| found(repo, state)),
        _ => lists,
    };
    let whole = lists.iter().all(|list| matches!(list, Some(Ok(_))));
    let rows = rows_of(&STATES[1..], lists, kept, waits);
    let rows = rows.and_then(Result::ok).unwrap_or_default();
    if whole {
        kept.put_closed(Some(&rows));
    }
    rows
}

/// The pull requests in `lists`, one for each of `states`, without my own closed ones; of a list the limit
/// cut short, the ones that were kept.
fn rows_of(
    states: &[&str],
    lists: Vec<Option<Result<Vec<Value>, ReadFailure>>>,
    kept: &Kept,
    waits: &mut bool,
) -> Option<Result<Vec<Row>, ReadFailure>> {
    let mut rows: Vec<Row> = Vec::new();
    for (state, list) in states.iter().zip(lists) {
        let some: Vec<Row> = match list {
            Some(Ok(list)) => {
                let listed = |pr: &&Value| {
                    *state == "OPEN" || user(&pr["author"]).as_ref() != Some(&kept.me)
                };
                let seen = |pr: &Value| json!([pr["updated_on"], pr["comment_count"]]);
                let some = list.iter().filter(listed);
                some.filter_map(|pr| Some((number_of(pr)?, seen(pr))))
                    .collect()
            }
            Some(Err((LIMITED, _))) => {
                *waits = true;
                let numbers = kept.numbers(state).into_iter();
                numbers.map(|n| (n, Value::Null)).collect()
            }
            // The open ones are worth having without the closed ones.
            _ if *state != "OPEN" => Vec::new(),
            Some(Err(failure)) => return Some(Err(failure)),
            None => return None,
        };
        for row in some {
            // One that closed between two of the reads is in both.
            if !rows.iter().any(|(n, _)| *n == row.0) {
                rows.push(row);
            }
        }
    }
    Some(Ok(rows))
}

/// Reads into `kept` what each of `rows` that shows is asked for by itself, and whether I may merge once
/// that is as old as a row may be; whether Bitbucket asked Mesa to wait.
fn read_own(look: &Look, rows: &[Row], kept: &mut Kept) -> bool {
    let shown = |(n, _): &&Row| kept.pr(n).is_some_and(|pr| (look.shows)(&pr, &kept.me));
    let shown: Vec<&Row> = rows.iter().filter(shown).collect();
    if shown.is_empty() {
        return false;
    }
    let mut own = Vec::new();
    for (n, _) in shown {
        let (size, conflict) = kept.lacks(n);
        if size || conflict {
            own.push(Own::new(n, size, conflict));
        }
    }
    let asks_may = look.fresh || kept.may_merge_age() >= SHOWN_MS;
    if !asks_may && own.is_empty() {
        return false;
    }
    if look.waits() {
        return true;
    }
    let (may, mut waits) = std::thread::scope(|s| {
        let may = asks_may.then(|| s.spawn(|| look.asked.may_merge(look.repo)));
        let waits = read_each(look.repo, &mut own);
        (may.map(|may| may.join().unwrap_or(Ok(None))), waits)
    });
    match may {
        None => {}
        Some(Err((LIMITED, _))) => waits = true,
        Some(may) => kept.may_merges(may),
    }
    for one in own {
        let size = one.size.and_then(Result::ok);
        let conflict = one.conflict.and_then(Result::ok);
        kept.put_own(one.number, size, conflict, one.answered);
    }
    waits
}

/// Whether what is kept of `n` is still good, as the list says `seen` of it.
fn still_good(look: &Look, kept: &Kept, n: &str, seen: &Value) -> bool {
    let (Some(age), Some(pr)) = (kept.age(n, seen), kept.pr(n)) else {
        return false;
    };
    let shows = (look.shows)(&pr, &kept.me);
    let limit = match pr.state {
        _ if shows && look.fresh => 0,
        "open" if shows || pr.facts.no_commits => SHOWN_MS,
        _ => KEPT_MS,
    };
    age < limit
}

/// Reads `some` into `kept`, and lets go of each that did not read.
fn read_again(repo: &str, some: &[Row], kept: &mut Kept) -> Option<Result<(), ReadFailure>> {
    let numbers: Vec<String> = some.iter().map(|(n, _)| n.clone()).collect();
    let found = match batch(repo, &numbers)? {
        Ok(found) => found,
        Err(failure) => return Some(Err(failure)),
    };
    for (n, seen) in some {
        let raw = found
            .prs
            .iter()
            .find(|pr| number_of(pr).as_ref() == Some(n));
        let raw = raw.filter(|raw| crate::prs::list::bitbucket::facts(raw, &kept.me).is_some());
        match raw {
            Some(raw) => {
                let parts = ["pull request comments", "pull request statuses"];
                // Commits of a fork that is gone never read, but the limit is no such matter.
                let commits = found.limited && unread(raw, "pull request commits");
                let whole = !commits && !parts.iter().any(|part| unread(raw, part));
                // Cut short by the limit, it is worth less than what was kept.
                if whole || !found.limited || !kept.has(n) {
                    kept.put(n, seen, raw, whole);
                }
            }
            None if found.limited => {}
            None => kept.retain(|other, _| other != n),
        }
    }
    Some(match found.limited {
        true => Err((LIMITED, None)),
        false => Ok(()),
    })
}
