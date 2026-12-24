//! One more GitHub account on this machine. gh makes the newest one its active one, so the one that was is put
//! back at once; what it was is written down first, so that a Mesa that ends in between does it at its next look.

use super::accounts::{self, One};
use crate::agents::sign_in::run::PERSON;
use crate::agents::sign_in::talk::{Said, Talk, Why};
use crate::code::account::Login;
use crate::code::hosts::Host;
use crate::code::notes::Notes;
use crate::code::{settings, sign_in};
use crate::shared::process::run;
use crate::shared::state::now_ms;

const BEFORE: &str = "mesa.before";

fn active(all: &[One]) -> Option<&str> {
    all.iter().find(|one| one.active).map(|one| &*one.name)
}

pub fn add(host: &Host, talk: &Talk) -> Result<(), Why> {
    let before = accounts::look(host).ok_or(Why::Old)?;
    let used = active(&before);
    settings::turn_on(host).ok_or(Why::Settings)?;
    if let Some(used) = used {
        // One that has ended can be the one that signs in.
        let known = before.iter().filter(|one| one.login == Login::Works);
        let words: Vec<String> = [now_ms().to_string(), used.to_owned()]
            .into_iter()
            .chain(known.map(|one| one.name.clone()))
            .collect();
        settings::change(host, |notes| notes.set(BEFORE, Some(&words.join(" "))))
            .ok_or(Why::Settings)?;
    }
    let done = sign_in::login(host, talk);
    if done.is_ok() {
        talk.say(&Said::Checking);
    }
    let after = accounts::all().ok_or(Why::Old)?;
    if let Some(used) = used
        && active(&after) != Some(used)
        && !switched(host, used)
    {
        // The note stays, for the next look.
        return Err(Why::Settings);
    }
    settings::change(host, |notes| notes.set(BEFORE, None)).ok_or(Why::Settings)?;
    done?;
    let was = |name: &str| before.iter().find(|one| one.name == name);
    let added = after.iter().find(|one| was(&one.name).is_none());
    if let Some(added) = added {
        settings::change(host, |notes| {
            notes.add("mesa.login", &added.name);
            notes.count(after.len());
        })
        .ok_or(Why::Settings)?;
        return Ok(());
    }
    // One that had ended works again.
    let mended = after.iter().any(|one| {
        one.login == Login::Works && was(&one.name).is_some_and(|was| was.login != Login::Works)
    });
    mended.then_some(()).ok_or(Why::Same)
}

fn switched(host: &Host, to: &str) -> bool {
    let args = ["auth", "switch", "--hostname", host.host, "--user", to];
    run("gh", &args, 30).is_some_and(|ran| ran.ok)
}

/// Puts back what `add` could not: whether gh was told. One that the person made active since stays.
pub fn repair(host: &Host, all: &[One]) -> bool {
    let notes = Notes::of(host);
    let Some(before) = notes.get(BEFORE) else {
        return false;
    };
    let mut words = before.split(' ');
    let at: i64 = words.next().and_then(|at| at.parse().ok()).unwrap_or(0);
    let used = words.next().unwrap_or_default();
    let known: Vec<&str> = words.collect();
    // While the sign-in may still be going on. A new one long after it may be the person's own.
    let soon = now_ms() - at < 2 * PERSON.as_millis() as i64;
    let new = active(all).filter(|name| *name != used && !known.contains(name));
    let back = new.is_some() && all.iter().any(|one| one.name == used);
    if (back && !switched(host, used)) || (!back && soon) {
        return false;
    }
    settings::change(host, |notes| {
        notes.set(BEFORE, None);
        if let Some(new) = new.filter(|_| soon) {
            notes.add("mesa.login", new);
        }
    });
    back
}
