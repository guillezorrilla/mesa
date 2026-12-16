//! The profile's `bot-signoffs.yaml`: each pull request a lead was asked about, and its verdict.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::schema::*;
use crate::shared::yaml_list;

const HEADER: &str = "What Mesa's leads said of each pull request: see mesa bots signoffs.";
/// How many verdicts are kept, the newest.
const DONE: usize = 200;
/// What a lead can say of a pull request.
pub(crate) const VERDICTS: &[&str] = &["signed-off", "changes", "needs-you"];

fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("bot-signoffs.yaml")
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
        // The lead's id: its name may change.
        ("lead", text()),
        ("project", text()),
        ("pr", PosInt),
        ("url", text()),
        ("title", text()),
        ("head", opt(text())),
        (
            "state",
            Enum(&["waiting", "signed-off", "changes", "needs-you"]),
        ),
        ("reason", opt(text())),
        ("forced", opt(list(text()))),
        ("author", runner()),
        ("reviewer", opt(runner())),
        ("at", Time),
        ("comment", opt(text())),
        // The author's report, kept from its parent until there is a verdict.
        ("report", opt(Any)),
    ]))
}

pub(crate) fn list_all(call: &Call) -> Result<Vec<Value>, Failure> {
    yaml_list::read(&file(call), &schema())
}

pub(crate) fn waits(signoff: &Value) -> bool {
    signoff["state"] == "waiting"
}

/// Whether `signoff` is of the pull request `pr` of `project`.
fn is_of(signoff: &Value, project: &str, pr: f64) -> bool {
    signoff["project"] == project && signoff["pr"].as_f64() == Some(pr)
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
        for signoff in all {
            for who in ["author", "reviewer"] {
                if signoff.get(who).is_some_and(|runner| runner["bot"] == was) {
                    signoff[who]["bot"] = json!(now);
                }
            }
        }
        Ok(())
    })
}

/// `signoff` kept, in the place of one of the same pull request that waits; its id.
pub(crate) fn put(call: &Call, mut signoff: Value) -> Result<Value, Failure> {
    yaml_list::update(&file(call), &schema(), HEADER, |all| {
        let numbers = all
            .iter()
            .filter_map(|s| s["id"].as_str()?.strip_prefix('s')?.parse::<u64>().ok());
        signoff["id"] = json!(format!("s{}", numbers.max().unwrap_or(0) + 1));
        signoff["at"] = json!(crate::shared::state::now_iso());
        let project = signoff["project"].as_str().unwrap_or_default();
        let pr = signoff["pr"].as_f64().unwrap_or_default();
        all.retain(|s| !(waits(s) && is_of(s, project, pr)));
        all.push(signoff.clone());
        let mut drop = all
            .iter()
            .filter(|s| !waits(s))
            .count()
            .saturating_sub(DONE);
        all.retain(|s| {
            let goes = drop > 0 && !waits(s);
            drop -= usize::from(goes);
            !goes
        });
        Ok(signoff)
    })
}
