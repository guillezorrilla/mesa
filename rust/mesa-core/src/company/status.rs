//! The setup as `mesa company` shows it: each part, what an admin should know of their answers, and what
//! comes next.

use serde_json::{Value, json};

use super::draft::{self, Draft};
use super::parts::{self, Part};
use super::{hand_over, message, products, steps};
use crate::cli::dispatch::Call;

/// The setup as it stands. Never a secret.
pub(super) fn shown(call: &Call, draft: Option<&Draft>) -> (Value, String) {
    let none = Draft::default();
    let begun = draft.is_some();
    let draft = draft.unwrap_or(&none);
    let rows: Vec<Value> = Part::ALL
        .iter()
        .map(|part| {
            json!({"id": part.id(), "title": part.title(), "about": part.about(),
                "picked": draft.has(*part), "done": hand_over::done(call, draft, *part),
                "passed": draft.has_passed(*part), "answers": draft.of(*part),
                "notes": notes(draft, *part)})
        })
        .collect();
    let whole = hand_over::whole(call, draft).ok();
    let data = json!({
        "begun": begun, "name": draft.name, "team": draft.team, "teams": draft::teams(call),
        "parts": rows, "ask": parts::asks(|key| draft.settings.get(key)),
        "ready": whole.is_some(), "locks": message::locks(draft), "steps": steps::all(call, draft),
        "library": steps::library(draft).map(|at| json!({"host": at.host.name(),
            "repository": at.repository(), "access": at.access_page()})),
        "messages": whole.as_ref().map(|managed| message::all(draft, managed)),
        "product": draft.product, "products": products::all(),
        "secret": whole.as_ref().and_then(hand_over::secrets),
        "untested": whole.as_ref().map(hand_over::untested).unwrap_or_default(),
    });
    if !begun {
        let text = "Nothing is set up yet. Pick parts: mesa company parts rules library --name \"Your company\"";
        return (data, format!("{text}\n{}", listed(&none)));
    }
    let alone = draft.parts == [Part::Library];
    let next = match (
        &whole,
        rows.iter()
            .find(|r| r["picked"] == true && r["done"] == false),
    ) {
        (Some(_), _) if alone => format!(
            "Nothing is locked: rules, sign-in and the activity record need device management.\nSend your people this invitation:\n{}",
            draft.settings["library.invitation"]
                .as_str()
                .unwrap_or_default()
        ),
        (Some(_), _) => steps::after_file(call, draft).unwrap_or_else(|| {
            "Everything is filled in: mesa company preview, then mesa company file".into()
        }),
        (_, Some(row)) => format!(
            "Next: mesa company set {}",
            row["id"].as_str().unwrap_or_default()
        ),
        _ => "Pick at least one part: mesa company parts".to_owned(),
    };
    let lines = rows.iter().filter(|row| row["picked"] == true).map(|row| {
        let state = match (row["done"] == true, row["passed"] == true) {
            (_, true) => "done, and it works",
            (true, _) => "done",
            _ => "not finished",
        };
        let notes = row["notes"].as_array().into_iter().flatten();
        let notes = notes.filter_map(Value::as_str);
        let line = format!("  {}: {state}", row["title"].as_str().unwrap_or_default());
        notes.fold(line, |text, note| format!("{text}\n    ! {note}"))
    });
    let lines: Vec<String> = lines.collect();
    let text = format!("Mesa for {}\n{}\n{next}", draft.name, lines.join("\n"));
    (data, text)
}

pub(super) fn listed(draft: &Draft) -> String {
    let rows = Part::ALL.iter().map(|part| {
        let mark = if draft.has(*part) { "x" } else { " " };
        format!("  [{mark}] {}: {}", part.id(), part.about())
    });
    rows.collect::<Vec<_>>().join("\n")
}

/// What an admin should know of an answer they gave.
fn notes(draft: &Draft, part: Part) -> Vec<&'static str> {
    let answers = draft.of(part);
    let mut said = Vec::new();
    match part {
        Part::Record => {
            if answers
                .get("audit.sink")
                .is_some_and(|s| s["dir"].is_string())
            {
                said.push("Whoever can open the folder can read, change or delete the record, so give access to the right people only. A change shows; it is not stopped.");
            }
            let profiles = answers.get("audit.profiles").and_then(Value::as_array);
            if profiles.is_some_and(|names| names.iter().any(|name| name == "default")) {
                said.push("People's first profile also has their personal work, and all of it is sent, what they did before today too.");
            }
        }
        Part::SignIn if answers.contains_key("signIn.clientId") => {
            if answers.get("signIn.provider") == Some(&json!("google")) {
                said.push("Everyone with this file can read the secret.");
            }
        }
        Part::Sharing if answers.contains_key("sharing.bucket") => {
            said.push("Your provider may charge for the storage. Each person adds a key once.");
        }
        Part::Server if !answers.is_empty() => {
            said.push("A Mac that used Mesa's server before has to unpair and pair its phone, and connect its ticket tools again.");
            said.push("Phone notifications do not arrive with a server of your own yet.");
            said.push("Shared sessions open in Mesa, not in a browser.");
        }
        _ => {}
    }
    said
}
