//! The profile's `bot-proposals.yaml`: each proposal as it was made, and what became of it.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::bots::proposals::{kinds, outcome};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::schema::*;
use crate::shared::yaml_list;

const HEADER: &str =
    "What Mesa's bots propose: answer one with mesa bots apply or mesa bots decline.";
/// How long a proposal waits for an answer.
const DAYS: i64 = 7;
/// How many answered ones are kept, the newest.
const CLOSED: usize = 200;

fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("bot-proposals.yaml")
}

fn schema() -> S {
    list(obj(vec![
        ("id", text()),
        // The bot's id: its name may change.
        ("bot", text()),
        ("kind", Enum(kinds::KINDS)),
        ("from", Any),
        ("to", Any),
        ("widens", Bool),
        ("reason", text()),
        ("at", Time),
        ("expiresAt", Time),
        (
            "state",
            Enum(&["open", "applied", "declined", "expired", "undone"]),
        ),
        // The session that proposed it.
        ("session", text()),
        ("answeredAt", opt(Time)),
        ("answer", opt(text())),
    ]))
}

pub(crate) fn list_all(call: &Call) -> Result<Vec<Value>, Failure> {
    yaml_list::read(&file(call), &schema())
}

/// The proposals that wait for an answer.
pub(crate) fn open(call: &Call) -> Result<Vec<Value>, Failure> {
    let mut all = list_all(call)?;
    let now = crate::shared::state::now_ms();
    all.retain(|p| is_open(p) && !is_late(p, now));
    Ok(all)
}

pub(crate) fn is_open(proposal: &Value) -> bool {
    proposal["state"] == "open"
}

fn is_late(proposal: &Value, now: i64) -> bool {
    let until = proposal["expiresAt"].as_str().and_then(iso_ms);
    until.is_some_and(|until| until <= now)
}

pub(crate) fn unknown(id: &str) -> Failure {
    let message = format!("no proposal {id}; see mesa bots proposals --all");
    Failure::new("not_found", message)
}

pub(crate) fn get(call: &Call, id: &str) -> Result<Value, Failure> {
    let found = list_all(call)?.into_iter().find(|p| p["id"] == id);
    found.ok_or_else(|| unknown(id))
}

/// `change` made to the proposals under the file's lock; the oldest answered ones past `CLOSED` go.
pub(crate) fn update<T>(
    call: &Call,
    change: impl FnOnce(&mut Vec<Value>) -> Result<T, Failure>,
) -> Result<T, Failure> {
    yaml_list::update(&file(call), &schema(), HEADER, |all| {
        let out = change(all)?;
        let closed = all.iter().filter(|p| !is_open(p)).count();
        let mut drop = closed.saturating_sub(CLOSED);
        all.retain(|p| {
            let goes = drop > 0 && !is_open(p);
            drop -= usize::from(goes);
            !goes
        });
        Ok(out)
    })
}

/// When a proposal is made or asked again, and when it expires.
pub(crate) fn dated(proposal: &mut Value) {
    let now = crate::shared::state::now_ms();
    proposal["at"] = json!(crate::shared::state::iso(now));
    let until = now + DAYS * 24 * 3_600_000;
    proposal["expiresAt"] = json!(crate::shared::state::iso(until));
}

/// A new proposal with its id; refused when the same one waits already.
pub(crate) fn add(call: &Call, mut proposal: Value) -> Result<Value, Failure> {
    update(call, |all| {
        let same = |p: &&Value| {
            is_open(p)
                && ["bot", "kind", "to"]
                    .iter()
                    .all(|key| p[*key] == proposal[*key])
        };
        if let Some(same) = all.iter().find(same) {
            let id = same["id"].as_str().unwrap_or_default();
            let message = format!("{id} proposes that already and waits for the person");
            return Err(Failure::new("usage", message));
        }
        let numbers = all
            .iter()
            .filter_map(|p| p["id"].as_str()?.strip_prefix('p')?.parse::<u64>().ok());
        proposal["id"] = json!(format!("p{}", numbers.max().unwrap_or(0) + 1));
        all.push(proposal.clone());
        Ok(proposal)
    })
}

/// Every open proposal past its time marked expired, and its bot told.
pub(crate) fn expire(call: &Call) -> Result<(), Failure> {
    let now = crate::shared::state::now_ms();
    let late = |p: &Value| is_open(p) && is_late(p, now);
    if !list_all(call)?.iter().any(late) {
        return Ok(());
    }
    let expired = update(call, |all| {
        let mut expired = Vec::new();
        for proposal in all.iter_mut().filter(|p| late(p)) {
            proposal["state"] = json!("expired");
            proposal["answeredAt"] = json!(crate::shared::state::iso(now));
            expired.push(proposal.clone());
        }
        Ok(expired)
    })?;
    for proposal in &expired {
        // A report that cannot be kept leaves the proposal expired all the same.
        let _ = outcome::tell(call, proposal);
    }
    Ok(())
}
