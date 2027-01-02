//! The profile's `bot-look-around.yaml`: for each bot when it looks around, how the last look went, and
//! what it suggested with what the person made of each.

use serde_json::{Value, json};

use crate::bots::entries::Entries;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::*;
use crate::shared::formats::yaml_list;

pub(crate) const KEPT: Entries = Entries {
    file: "bot-look-around.yaml",
    header: "When each bot looks around and what it suggested: see mesa bots look <name>.",
    schema,
    blank: |bot| json!({"bot": bot["id"], "every": "off", "weekdays": true, "suggestions": []}),
};
/// How many settled suggestions of a bot are kept, so that none is made twice; each dismissed one is.
const SETTLED: usize = 300;

/// When it looks: each choice with its hours. None is at night.
pub(crate) const EVERY: [(&str, &str); 3] =
    [("4h", "8,12,16,20"), ("twice", "8,13"), ("morning", "8")];
/// The longest focus.
pub(crate) const FOCUS_CHARS: usize = 500;

fn schema() -> S {
    let suggestion = obj(vec![
        ("id", text()),
        ("at", Time),
        // What it is about, and how that stood then: the same of both is never suggested again.
        ("thing", text()),
        ("stands", text()),
        ("source", text()),
        ("title", text()),
        ("why", text()),
        ("ask", text()),
        ("url", opt(text())),
        ("session", opt(text())),
        ("item", opt(text())),
        ("answer", opt(Enum(&["started", "dismissed", "passed"]))),
    ]);
    let last = obj(vec![
        ("at", Time),
        ("outcome", Enum(&["found", "nothing", "skipped", "failed"])),
        ("reason", opt(text())),
        ("unread", opt(list(text()))),
    ]);
    let ran = obj(vec![("at", Time), ("session", text())]);
    list(obj(vec![
        ("bot", text()),
        (
            "every",
            def(Enum(&["off", "4h", "twice", "morning"]), json!("off")),
        ),
        ("weekdays", def(Bool, json!(true))),
        ("focus", opt(text())),
        // When the schedule last had its turn, or was turned on.
        ("since", opt(Time)),
        ("last", opt(last)),
        // The last look that used the agent, which its cost is read from.
        ("ran", opt(ran)),
        ("suggestions", def(list(suggestion), json!([]))),
    ]))
}

/// When `entry` looks around; none while it is off.
pub(crate) fn cron_of(entry: &Value) -> Option<String> {
    let (_, hours) = EVERY.iter().find(|(every, _)| entry["every"] == *every)?;
    let days = if entry["weekdays"] == true {
        "1-5"
    } else {
        "*"
    };
    Some(format!("0 {hours} * * {days}"))
}

pub(crate) fn is_open(suggestion: &Value) -> bool {
    suggestion.get("answer").is_none()
}

/// The suggestions of `entry` that wait for the person, newest first.
pub(crate) fn open(entry: &Value) -> Vec<Value> {
    let all = entry["suggestions"].as_array().into_iter().flatten().rev();
    all.filter(|each| is_open(each)).cloned().collect()
}

/// Whether `entry` had a suggestion about `thing` as it stands now, or the person wants none about it.
/// One that stopped waiting unanswered may be made again, as what waits again is news.
pub(crate) fn had(entry: &Value, thing: &Value) -> bool {
    let mut all = entry["suggestions"].as_array().into_iter().flatten();
    all.any(|each| {
        each["thing"] == thing["thing"]
            && each["answer"] != "passed"
            && (each["answer"] == "dismissed" || each["stands"] == thing["stands"])
    })
}

/// Adds `found` to `entry`, numbered and dated.
pub(crate) fn add(entry: &mut Value, found: Vec<Value>) {
    let mut all = entry["suggestions"].as_array().cloned().unwrap_or_default();
    for mut each in found {
        each["id"] = json!(format!("s{}", yaml_list::next_number(&all, 's')));
        each["at"] = json!(crate::shared::state::now_iso());
        all.push(each);
    }
    yaml_list::keep_newest(&mut all, SETTLED, |each| {
        is_open(each) || each["answer"] == "dismissed"
    });
    entry["suggestions"] = json!(all);
}

/// Settles the open suggestion `id` of `bot` with the person's `answer`, and gives it.
pub(crate) fn settle(call: &Call, bot: &Value, id: &str, answer: &str) -> Result<Value, Failure> {
    KEPT.update(call, bot, |entry| {
        let mut all = entry["suggestions"].as_array_mut().into_iter().flatten();
        let found = all.find(|each| each["id"] == id && is_open(each));
        let found = found.ok_or_else(|| {
            let name = bot["name"].as_str().unwrap_or_default();
            let message = format!("no suggestion {id} waits; see mesa bots look {name}");
            Failure::new("not_found", message)
        })?;
        found["answer"] = json!(answer);
        Ok(found.clone())
    })?
}
