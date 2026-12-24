//! The person goes over to the machine: the bots and Automations that came with the move and are on here
//! pause here first, and only then start there, so none is ever on in both.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::ends::found;
use super::there::There;
use super::wire::Ask;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::store;
use crate::profile::moves::copy::Shelves;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::journal::{self, Journal, On, State};
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::side::Side;

/// What runs the Automations there, as a row of what failed names it.
const SERVICE: &str = "Automations";

/// The ones of `list` that are on in `side` and came with `journal`, by the name each is called.
fn on(side: &Side, journal: &Journal, list: List) -> Result<BTreeMap<String, String>, Failure> {
    let came = |key: &String| {
        let shelf = Shelf::List(list, key.clone());
        journal.kept.iter().any(|k| k.shelf == shelf && k.checked)
    };
    let runs = |entry: &Value| match list {
        List::Bots => !crate::bots::store::is_paused(entry),
        _ => entry["enabled"] == true,
    };
    let all = lists::all(side, list)?.into_iter();
    let all = all.filter(|(key, entry)| came(key) && runs(entry));
    Ok(all
        .map(|(key, entry)| (key, entry["name"].as_str().unwrap_or_default().to_owned()))
        .collect())
}

pub(super) fn run(call: &Call, name: &str) -> Result<Value, Failure> {
    let side = Side::here(call)?;
    let machine = store::find(name)?;
    journal::alone(&side, || {
        let mut journal = found(&side, name)?;
        super::ends::not_undoing(&journal, name)?;
        if journal.state != State::Copied {
            let message =
                format!("the copy was cut off: run mesa machines move {name} again first");
            return Err(Failure::usage(message));
        }
        // A machine that does not answer stops nothing here.
        let mut there = There::open(&machine)?;
        let seen = there.ask(&Ask::Look {
            folders: Vec::new(),
            id: journal.mark(),
        })?;
        if super::ends::made_again(&journal, &seen) {
            return Err(Failure::usage(format!(
                "{name} is another machine than the copy went to: run mesa machines move {name} again first"
            )));
        }
        let bots = on(&side, &journal, List::Bots)?;
        let rules = on(&side, &journal, List::Automations)?;
        let mut own = journal.machine.take().unwrap_or_default();
        let ever = own.on.take().unwrap_or_default();
        // An earlier run may have paused some and not started them. The others a person may have stopped there.
        let mut all = std::mem::take(&mut own.waits);
        all.bots.extend(bots.values().cloned());
        all.automations.extend(rules.values().cloned());
        // As they came, or as a person changed them there since.
        let of = |list, names: &BTreeSet<String>| {
            let keys = names.iter().map(|name| name.to_lowercase());
            keys.map(|key| Shelf::List(list, key)).collect::<Vec<_>>()
        };
        let shelves = [
            of(List::Bots, &all.bots),
            of(List::Automations, &all.automations),
        ]
        .concat();
        let before = there.prints(&shelves)?;
        let selves = |there: &mut There| -> Result<Vec<Option<String>>, Failure> {
            there.ask(&Ask::Selves {
                shelves: shelves.clone(),
            })
        };
        let came_as = selves(&mut there)?;
        own.on = Some(On {
            bots: ever.bots.union(&all.bots).cloned().collect(),
            automations: ever.automations.union(&all.automations).cloned().collect(),
        });
        for ((shelf, print), own_print) in shelves.iter().zip(before).zip(came_as) {
            let came = journal.kept.iter().find(|k| k.shelf == *shelf);
            if came.is_some_and(|k| print.as_ref() == Some(&k.becomes))
                && !own.starts.iter().any(|(s, _)| s == shelf)
                && let Some(own_print) = own_print
            {
                own.starts.push((shelf.clone(), own_print));
            }
        }
        own.waits = all.clone();
        // A person may have taken away since what was put there.
        own.service |= !rules.is_empty();
        own.used = false;
        journal.machine = Some(own.clone());
        journal.save(&side)?;

        // One whose workers carry on here, or whose turn does, is not started there: it would be on in both.
        let mut busy = Vec::new();
        let here = lists::all(&side, List::Bots)?;
        let here: Vec<&str> = here.values().filter_map(|b| b["name"].as_str()).collect();
        for name in all.bots.iter().filter(|name| here.contains(&name.as_str())) {
            let paused = crate::bots::home::pause::one(&side.call, name)?;
            let why = match paused["running"].as_array().map_or(0, Vec::len) {
                0 => paused["warning"].as_str().map(str::to_owned),
                n => Some(format!("{n} of its workers still run on this Mac")),
            };
            if let Some(why) = why {
                let why = format!("{why}: it is paused here, start it there once that ended");
                busy.push(json!({"kind": "bot", "name": name, "why": why}));
            }
        }
        if !rules.is_empty() {
            crate::automations::rules::update(&side.path("automations"), |own| {
                for rule in own
                    .iter_mut()
                    .filter(|r| rules.contains_key(&lists::key(r)))
                {
                    rule["enabled"] = json!(false);
                }
                Ok(())
            })?;
        }
        for list in [List::Bots, List::Automations] {
            if let Some(name) = on(&side, &journal, list)?.values().next() {
                return Err(Failure::internal(format!(
                    "{name} is still on here, so nothing was started on {}",
                    machine.name
                )));
            }
        }

        let failed = started(&mut there, &all, own.service, busy).map_err(|failure| {
            Failure::new(
                failure.code,
                format!(
                    "They are paused on this Mac, and not all are known to be on on {0}. Run mesa machines moves use {0} again. ({1})",
                    machine.name, failure.message
                ),
            )
        })?;
        // Before the journal forgets what it was to start: when this is lost, the same is done again.
        let after = there.prints(&shelves)?.into_iter().zip(selves(&mut there)?);
        // One that a person removed there is not tried again.
        own.used = failed.iter().all(|f| f["gone"] == true);
        let waits = |kind: &str, name: &str| {
            let mut failed = failed.iter();
            failed.any(|f| f["kind"] == kind && f["name"] == name && f["gone"] != true)
        };
        own.service = waits("service", SERVICE);
        own.waits.bots.retain(|name| waits("bot", name));
        own.waits
            .automations
            .retain(|name| waits("automation", name));
        let starts = std::mem::take(&mut own.starts);
        journal.machine = Some(own);
        // That they are on there is this move's doing, so taking it back removes them too.
        let mut here = Shelves::of(&side);
        for (shelf, (after, now)) in shelves.iter().zip(after) {
            let as_it_came = |(s, came): &(Shelf, String)| s == shelf && now.as_ref() == Some(came);
            if !starts.iter().any(as_it_came) {
                continue;
            }
            let kept = journal.kept.iter_mut().find(|k| k.shelf == *shelf);
            if let (Some(kept), Some(after)) = (kept, after) {
                kept.becomes = after;
                // Paused here is what this copy is of, so copying more leaves it on there.
                kept.was = here.print(shelf)?.unwrap_or_default();
            }
        }
        journal.save(&side)?;
        Ok(json!({
            "machine": machine.name,
            "bots": all.bots,
            "automations": all.automations,
            "failed": failed,
        }))
    })
}

/// Why a command for one bot or Automation was not done there, and whether that one is not there.
pub(super) fn refused(there: &mut There, args: &[&str]) -> Result<Option<(String, bool)>, Failure> {
    let (why, code) = match there.run(args, String::new()) {
        Ok(said) => {
            let mut items = said["items"].as_array().into_iter().flatten();
            let Some(bad) = items.find(|item| item["ok"] == false) else {
                return Ok(None);
            };
            let why = bad["error"]["message"].as_str();
            let why = why.unwrap_or("Mesa there did not do it").to_owned();
            (why, bad["error"]["code"].clone())
        }
        Err(failure) if failure.code == "machine_refused" => {
            let code = failure.details.map(|d| d["code"].clone());
            (failure.message, code.unwrap_or_default())
        }
        Err(failure) => return Err(failure),
    };
    Ok(Some((
        crate::machines::link::plain(&why),
        code == "not_found",
    )))
}

/// Starts them there but the `busy` ones, and with `rules` what runs the Automations; `{name, why}` of each that did not start.
fn started(
    there: &mut There,
    all: &On,
    rules: bool,
    busy: Vec<Value>,
) -> Result<Vec<Value>, Failure> {
    let waits: Vec<Value> = busy.iter().map(|b| b["name"].clone()).collect();
    let mut failed = busy;
    let mut run = |kind: &str, name: &str, args: &[&str]| -> Result<(), Failure> {
        if let Some((why, gone)) = refused(there, args)? {
            failed.push(json!({"kind": kind, "name": name, "gone": gone, "why": why}));
        }
        Ok(())
    };
    for name in &all.automations {
        run("automation", name, &["automations", "enable", "--", name])?;
    }
    if rules {
        run("service", SERVICE, &["automations", "install"])?;
    }
    for name in all.bots.iter().filter(|n| !waits.contains(&json!(n))) {
        run("bot", name, &["bots", "resume", "--", name])?;
    }
    Ok(failed)
}
