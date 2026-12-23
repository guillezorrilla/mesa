//! The profile's `advisor-log.yaml`: each question, plan and pull request an advisor was asked
//! about, and what it or the person said.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::*;
use crate::shared::formats::yaml_list;

const HEADER: &str = "What Mesa's advisors were asked and said: see mesa advisor log.";
/// How many settled entries are kept, the newest.
const DONE: usize = 200;
pub(crate) const QUESTION: &str = "question";
pub(crate) const PLAN: &str = "plan";
pub(crate) const PULL: &str = "pull-request";
/// What an advisor can say of a pull request.
pub(crate) const VERDICTS: &[&str] = &["signed-off", "changes", "needs-you"];

fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("advisor-log.yaml")
}

fn schema() -> S {
    let runner = || {
        obj(vec![
            ("session", text()),
            ("bot", opt(text())),
            ("agent", text()),
            ("model", opt(text())),
        ])
    };
    list(obj(vec![
        ("id", text()),
        // The advisor's id: its name may change.
        ("advisor", text()),
        ("kind", Enum(&[QUESTION, PLAN, PULL])),
        ("project", text()),
        // The question or the plan, and the answers the asker offered.
        ("text", opt(text())),
        ("options", opt(list(text()))),
        ("pr", opt(PosInt)),
        ("url", opt(text())),
        ("title", opt(text())),
        ("head", opt(text())),
        (
            "state",
            Enum(&[
                "waiting",
                "needs-you",
                "answered",
                "go",
                "change",
                "signed-off",
                "changes",
            ]),
        ),
        ("reason", opt(text())),
        // What was answered, and what the advisor would answer when it leaves it to the person.
        ("answer", opt(text())),
        ("recommendation", opt(text())),
        // When the person settled it, and what they put in the place of the advisor's answer.
        ("person", opt(Time)),
        ("correction", opt(obj(vec![("text", text()), ("at", Time)]))),
        ("forced", opt(list(text()))),
        ("author", runner()),
        ("reviewer", opt(runner())),
        ("asked", opt(Time)),
        ("at", Time),
        ("comment", opt(text())),
        // The author's report, kept from its parent until there is a verdict.
        ("report", opt(Any)),
    ]))
}

/// The longest reason an answer or a verdict has.
pub(super) const REASON_CHARS: usize = 1_000;

/// `given` as an entry keeps it, without what is secret: refused unless it has 1 to `most` characters.
pub(crate) fn said(
    config: &Value,
    what: &str,
    given: &str,
    most: usize,
) -> Result<String, Failure> {
    let given = crate::shared::formats::schema::js_trim(given);
    let chars = given.chars().count();
    if chars == 0 || chars > most {
        return Err(Failure::usage(format!(
            "{what} has 1 to {most} characters, not {chars}"
        )));
    }
    Ok(crate::vault::save::Redactor::of(config).whole(given))
}

pub(crate) fn list_all(call: &Call) -> Result<Vec<Value>, Failure> {
    yaml_list::read(&file(call), &schema())
}

pub(crate) fn waits(review: &Value) -> bool {
    review["state"] == "waiting"
}

/// Whether `entry` is the person's to settle.
pub(crate) fn needs_person(entry: &Value) -> bool {
    entry["state"] == "needs-you" && entry.get("person").is_none()
}

/// Why `review` got its verdict: what forces it to the person, then the advisor's reason.
pub(crate) fn why(review: &Value) -> Vec<&str> {
    let forced = review["forced"].as_array().into_iter().flatten();
    let mut why: Vec<&str> = forced.filter_map(Value::as_str).collect();
    why.extend(review["reason"].as_str());
    why
}

/// Whether `review` is of the pull request `pr` of `project`.
fn is_of(review: &Value, project: &str, pr: f64) -> bool {
    review["project"] == project && review["pr"].as_f64() == Some(pr)
}

/// The newest of `all` on the pull request `pr` of `project`.
pub(crate) fn last<'a>(all: &'a [Value], project: &str, pr: f64) -> Option<&'a Value> {
    all.iter().rev().find(|s| is_of(s, project, pr))
}

/// The bot `was` is `now` in each record of what it wrote or reviewed.
pub(crate) fn rename(call: &Call, was: &str, now: &str) -> Result<(), Failure> {
    if !file(call).exists() {
        return Ok(());
    }
    yaml_list::update(&file(call), &schema(), HEADER, |all| {
        for review in all {
            for who in ["author", "reviewer"] {
                if review.get(who).is_some_and(|runner| runner["bot"] == was) {
                    review[who]["bot"] = json!(now);
                }
            }
        }
        Ok(())
    })
}

/// The entry `id`.
pub(crate) fn get(call: &Call, id: &str) -> Result<Value, Failure> {
    let found = list_all(call)?.into_iter().find(|s| s["id"] == id);
    found.ok_or_else(|| Failure::new("not_found", format!("no entry {id}; see mesa advisor log")))
}

/// Whether `new` takes the place of `old`, which nobody settled: the same pull request, or the
/// plan of the same session.
fn replaces(new: &Value, old: &Value) -> bool {
    if new["kind"] != old["kind"] {
        return false;
    }
    match new["kind"].as_str() {
        Some(PULL) => {
            let project = new["project"].as_str().unwrap_or_default();
            waits(old) && is_of(old, project, new["pr"].as_f64().unwrap_or_default())
        }
        Some(PLAN) => {
            (waits(old) || needs_person(old))
                && new["author"]["session"] == old["author"]["session"]
        }
        _ => false,
    }
}

/// `entry` kept with its id and time, in the place of one it replaces.
pub(crate) fn put(call: &Call, mut entry: Value) -> Result<Value, Failure> {
    yaml_list::update(&file(call), &schema(), HEADER, |all| {
        entry["id"] = json!(format!("a{}", yaml_list::next_number(all, 'a')));
        entry["at"] = json!(crate::shared::state::now_iso());
        let replaced = all.iter().find(|old| replaces(&entry, old));
        let asked = replaced.filter(|_| entry["kind"] == PULL);
        let asked = asked.and_then(|old| old.get("asked").cloned());
        entry["asked"] = asked.unwrap_or_else(|| entry["at"].clone());
        all.retain(|old| !replaces(&entry, old));
        all.push(entry.clone());
        let open = |s: &Value| waits(s) || needs_person(s) && s["kind"] != PULL;
        yaml_list::keep_newest(all, DONE, open);
        Ok(entry)
    })
}

/// `change` made to the entry `id` while `when` holds for it: the entry then, or none when
/// another mesa settled it first.
pub(crate) fn settle(
    call: &Call,
    id: &Value,
    when: impl Fn(&Value) -> bool,
    change: impl FnOnce(&mut Value),
) -> Result<Option<Value>, Failure> {
    yaml_list::update(&file(call), &schema(), HEADER, |all| {
        let entry = all.iter_mut().find(|s| s["id"] == *id && when(s));
        Ok(entry.map(|entry| {
            change(entry);
            entry["at"] = json!(crate::shared::state::now_iso());
            entry.clone()
        }))
    })
}
