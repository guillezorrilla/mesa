//! `mesa advisor log`: what advisors were asked and said.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::advisor::review::pull::runs_on;
use crate::bots::advisor::{overdue, store};
use crate::bots::store as bots;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// `review` as a person reads it: its advisor by name, and whether a report waits for it.
pub(crate) fn shown(review: &Value, all: &[Value]) -> Value {
    let mut shown = review.clone();
    let advisor = bots::by_id(all, &review["advisor"]);
    shown["advisor"] = advisor.map_or(json!("a removed bot"), |bot| bot["name"].clone());
    if let Some(shown) = shown.as_object_mut() {
        shown.shift_remove("report");
    }
    shown
}

pub(crate) fn list(call: &Call) -> Result<ExitCode, Failure> {
    let all = bots::list(call)?;
    let advisor = match call.one("name") {
        Some(name) => Some(bots::get(call, name)?["id"].clone()),
        None => None,
    };
    overdue::pass_on(call);
    let mut rows = store::list_all(call)?;
    rows.retain(|s| {
        advisor
            .as_ref()
            .is_none_or(|advisor| s["advisor"] == *advisor)
    });
    rows.reverse();
    let rows: Vec<Value> = rows.iter().map(|s| shown(s, &all)).collect();
    let lines: Vec<String> = rows.iter().map(line).collect();
    let text = match lines.is_empty() {
        true => "no advisor was asked anything yet".to_owned(),
        false => lines.join("\n"),
    };
    Ok(say_data(call.json, &json!(rows), &text))
}

/// An entry of the log on one line: when, what, who said what, and why.
fn line(s: &Value) -> String {
    let text = |key: &str| s[key].as_str().unwrap_or_default();
    let what = match text("kind") {
        store::PULL => format!("#{}", s["pr"]),
        _ => crate::shared::text::untrusted::short(text("text"), 80).unwrap_or_default(),
    };
    let mut said: Vec<String> = Vec::new();
    said.extend(s["answer"].as_str().map(str::to_owned));
    said.extend(
        s["recommendation"]
            .as_str()
            .map(|r| format!("recommends {r}")),
    );
    said.extend(
        s["correction"]["text"]
            .as_str()
            .map(|c| format!("corrected: {c}")),
    );
    if text("kind") == store::PULL && s["reviewer"].is_object() {
        said.push(format!(
            "reviewed by {}, written by {}",
            runs_on(&s["reviewer"]),
            runs_on(&s["author"])
        ));
    }
    said.extend(s["reason"].as_str().map(str::to_owned));
    let by = match s.get("person") {
        Some(_) => "you",
        None => text("advisor"),
    };
    format!(
        "{}  {}  {} {}  {what}  {by}  {}  {}",
        text("at"),
        text("id"),
        text("project"),
        text("kind"),
        text("state"),
        said.join("; ")
    )
}
