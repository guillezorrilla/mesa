//! A request one bot passes to another that the person picked for it (ADR-0067): the other works on it
//! in a separate chat of its own, and its answer is the next prompt of the chat that asked. What was
//! asked is kept in `bot-passes.json`.

pub(crate) mod command;
pub(crate) mod turns;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::{Change, now_ms};

/// How many bots can wait one for the other, and how many requests one passes in a day: a bot that
/// asks again at each answer ends there.
const DEPTH: usize = 3;
const A_DAY: usize = 20;
const DAY_MS: i64 = 86_400_000;
/// How many are kept.
const KEPT: usize = 200;
/// How often the answer is tried to be given to a bot whose chat does not open.
const TRIES: u64 = 5;

fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("bot-passes.json")
}

fn unread() -> Failure {
    Failure::internal("the requests between bots do not read")
}

fn of(state: &Value) -> Vec<Value> {
    state["passes"].as_array().cloned().unwrap_or_default()
}

pub(crate) fn all(call: &Call) -> Result<Vec<Value>, Failure> {
    let state = crate::shared::state::read_json(&file(call)).ok_or_else(unread)?;
    Ok(state.as_ref().map(of).unwrap_or_default())
}

/// `f` on the requests, kept.
fn change<T>(call: &Call, f: impl FnOnce(&mut Vec<Value>) -> T) -> Result<T, Failure> {
    crate::shared::state::change_json::<T, ()>(&file(call), |now| {
        let mut passes = now.map(of).unwrap_or_default();
        let out = f(&mut passes);
        let old = passes.len().saturating_sub(KEPT);
        passes.drain(..old);
        Change::Next(json!({"passes": passes}), out)
    })
    .and_then(Result::ok)
    .ok_or_else(unread)
}

/// `f` on the request `id`.
fn edit<T>(call: &Call, id: &str, f: impl FnOnce(&mut Value) -> T) -> Result<Option<T>, Failure> {
    change(call, |passes| {
        passes.iter_mut().find(|pass| pass["id"] == id).map(f)
    })
}

pub(crate) fn is_open(pass: &Value) -> bool {
    pass["state"] == "asked"
}

/// Whether an answer is still to come to the session `id`, which then has more to say.
pub(crate) fn awaited(call: &Call, id: &str) -> bool {
    let waits =
        |pass: &Value| pass["fromSession"] == id && (is_open(pass) || pass.get("toldAt").is_none());
    all(call).is_ok_and(|passes| passes.iter().any(waits))
}

/// The bots that `next` names in its `passTo`, by id: others only, and each once.
pub(crate) fn picked(next: &mut Value, bots: &[Value]) -> Result<(), Failure> {
    let mut ids: Vec<Value> = Vec::new();
    for name in next["passTo"].as_array().into_iter().flatten() {
        let name = name.as_str().unwrap_or_default();
        let at = store::position(bots, name).or(bots.iter().position(|bot| bot["id"] == name));
        let id = &bots[at.ok_or_else(|| store::unknown(name))?]["id"];
        if *id == next["id"] {
            return Err(Failure::usage("a bot passes no work to itself"));
        }
        if !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    if let Some(next) = next.as_object_mut() {
        match ids.is_empty() {
            true => next.shift_remove("passTo"),
            false => next.insert("passTo".into(), json!(ids)),
        };
    }
    Ok(())
}

/// The bots that wait for the answer to a request `from` passes now, in the chat that works on `within`;
/// refused when `to` is one, as the two would wait for each other, and past the limits.
fn chain(
    passes: &[Value],
    from: &Value,
    to: &Value,
    within: Option<&Value>,
) -> Result<Vec<Value>, String> {
    let mut chain: Vec<Value> = within
        .and_then(|pass| pass["chain"].as_array())
        .cloned()
        .unwrap_or_default();
    chain.push(from["id"].clone());
    let name = to["name"].as_str().unwrap_or_default();
    if chain.contains(&to["id"]) {
        return Err(format!(
            "{name} waits for this answer itself, so it cannot be asked"
        ));
    }
    if chain.len() > DEPTH {
        return Err(format!(
            "{DEPTH} bots wait one for the other already: answer with what you have"
        ));
    }
    let today = |pass: &&Value| {
        let at = pass["at"].as_str().and_then(iso_ms).unwrap_or_default();
        pass["from"] == from["id"] && now_ms() - at < DAY_MS
    };
    if passes.iter().filter(today).count() >= A_DAY {
        return Err(format!(
            "you passed {A_DAY} requests in 24 hours, which is the limit: tell the person what is left"
        ));
    }
    Ok(chain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chain_of_bots_neither_loops_nor_goes_deep() {
        let bot = |id: &str| json!({"id": id, "name": id});
        let of =
            |from: &str, to: &str, within: Option<&Value>| chain(&[], &bot(from), &bot(to), within);
        assert_eq!(of("a", "b", None).unwrap(), [json!("a")]);
        let first = json!({"chain": ["a"]});
        assert_eq!(
            of("b", "c", Some(&first)).unwrap(),
            [json!("a"), json!("b")]
        );
        assert!(
            of("b", "a", Some(&first))
                .unwrap_err()
                .contains("waits for this")
        );
        let deep = json!({"chain": ["a", "b", "c"]});
        assert!(
            of("d", "e", Some(&deep))
                .unwrap_err()
                .contains("3 bots wait")
        );
        let now = crate::shared::state::now_iso();
        let many = vec![json!({"from": "a", "at": now}); A_DAY];
        assert!(
            chain(&many, &bot("a"), &bot("b"), None)
                .unwrap_err()
                .contains("20 requests")
        );
        assert!(chain(&many, &bot("b"), &bot("a"), None).is_ok());
    }
}
