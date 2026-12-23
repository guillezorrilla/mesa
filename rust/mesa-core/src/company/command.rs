//! `mesa company`: the setup and each of its steps. Whatever changes it, tries something or writes the
//! file is a person's to do. Answers come on stdin, so that none is in the terminal's history.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::draft::{self, Draft};
use super::hand_over;
use super::parts::{self, Part};
use super::{checks, message, products, secrets, steps, welcome};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::context::{current, person_only};

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let (data, text) = match call.name.as_str() {
        "company" => {
            let draft = Draft::read(call)?;
            shown(call, draft.as_ref())
        }
        "company parts" => pick(call)?,
        "company set" => set(call)?,
        "company check" => check(call)?,
        "company later" => changed(call, |draft| {
            let part = Part::named(call.arg("part"))?;
            draft.parts.retain(|picked| *picked != part);
            draft.later.retain(|later| *later != part);
            draft.later.push(part);
            draft
                .later
                .sort_by_key(|p| Part::ALL.iter().position(|q| q == p));
            Ok(())
        })?,
        "company checked" => changed(call, |draft| steps::check(call, draft))?,
        "company sent" => changed(call, |draft| steps::send(call, draft, call.arg("to")))?,
        "company message" => {
            let draft = Draft::required(call)?;
            let to = steps::to_whom(call.arg("to"))?;
            if !steps::is_checked(call, &draft) {
                return Err(steps::unchecked());
            }
            let whole = hand_over::whole(call, &draft)?;
            let mut all = message::all(&draft, &whole);
            if let Some(product) = call.values.value("for").filter(|_| !all["macs"].is_null()) {
                let product = products::named(product).map_err(Failure::usage)?;
                all["macs"] = json!(message::macs(&draft, &whole, Some(product)));
            }
            let text = all[to]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| Failure::usage("Your Macs need nothing: you only share skills."))?;
            (
                json!({"to": to, "message": text, "link": all["link"]}),
                text,
            )
        }
        "company team" => team(call)?,
        "company preview" => {
            let managed = hand_over::whole(call, &Draft::required(call)?)?;
            let screen = welcome::preview(call, &managed);
            let text = format!(
                "Preview. Nothing changed on this Mac.\n\n{}",
                welcome::text(&screen)
            );
            let settings = managed.listed();
            (
                json!({"preview": true, "screen": screen, "settings": settings}),
                text,
            )
        }
        "company file" => {
            person_only("Making your company's file")?;
            let mut draft = Draft::required(call)?;
            if let Some(product) = call.values.value("for") {
                let product = products::named(product).map_err(Failure::usage)?;
                draft.product = Some(product.into());
                draft.save(call)?;
            }
            hand_over::write(call, &mut draft)?
        }
        "company key" => {
            person_only("Giving your company's key")?;
            secrets::keep_share_key(&current(call), piped()?.trim())?;
            let text = "The company's key is in this Mac's Keychain.".to_owned();
            (json!({"kept": true}), text)
        }
        // "company welcome", the last the unit routes here.
        _ => welcome::answer(call)?,
    };
    Ok(say_data(call.json, &data, &text))
}

fn piped() -> Result<String, Failure> {
    let none = || Failure::usage("pipe it in: nothing came on stdin");
    let piped = crate::cli::piped::read_stdin().ok_or_else(none)?;
    String::from_utf8(piped).map_err(|_| Failure::usage("what was piped in is no text"))
}

/// The setup after `change`, which is a person's to make.
fn changed(
    call: &Call,
    change: impl FnOnce(&mut Draft) -> Result<(), Failure>,
) -> Result<(Value, String), Failure> {
    person_only("Setting Mesa up for a company")?;
    let mut draft = Draft::required(call)?;
    change(&mut draft)?;
    draft.save(call)?;
    Ok(shown(call, Some(&draft)))
}

/// The setup as it stands. Never a secret.
fn shown(call: &Call, draft: Option<&Draft>) -> (Value, String) {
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
        (Some(_), _) => {
            "Everything is filled in: mesa company preview, then mesa company file".into()
        }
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

fn listed(draft: &Draft) -> String {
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

/// `mesa company parts`: which there are, or the ones to set up from now on.
fn pick(call: &Call) -> Result<(Value, String), Failure> {
    let picked = call.rest("parts");
    if picked.is_empty() && !call.values.given("name") {
        let draft = Draft::read(call)?;
        let text = listed(draft.as_ref().unwrap_or(&Draft::default()));
        return Ok((shown(call, draft.as_ref()).0, text));
    }
    person_only("Setting Mesa up for a company")?;
    let mut draft = Draft::begun(call)?;
    if let Some(name) = call.values.value("name") {
        draft.name = crate::shared::untrusted::clean(name)
            .chars()
            .take(60)
            .collect();
    }
    if draft.name.is_empty() {
        return Err(
            Failure::usage("Type your company's name: --name \"Your company\".")
                .with(json!({"field": "name"})),
        );
    }
    let all: Result<Vec<Part>, Failure> = picked.iter().map(|id| Part::named(id)).collect();
    let all = all?;
    if !all.is_empty() {
        draft.parts = Part::ALL.into_iter().filter(|p| all.contains(p)).collect();
        draft.later.retain(|part| !all.contains(part));
    }
    for part in draft.parts.clone() {
        if let Some(first) = part.first().filter(|_| draft.of(part).is_empty()) {
            draft.answer(part, first);
        }
    }
    draft.save(call)?;
    Ok(shown(call, Some(&draft)))
}

/// `mesa company set <part>`: the answers of a step, all of them, as JSON on stdin.
fn set(call: &Call) -> Result<(Value, String), Failure> {
    person_only("Setting Mesa up for a company")?;
    let part = Part::named(call.arg("part"))?;
    let mut draft = Draft::required(call)?;
    let given: Option<Map<String, Value>> = serde_json::from_str(&piped()?).ok();
    let mut given = given.ok_or_else(|| {
        Failure::usage(r#"pipe the answers in as JSON, such as {"guardrail": "strict"}"#)
    })?;
    let secret = given.shift_remove("signIn.clientSecret");
    let secret = secret.as_ref().and_then(Value::as_str).map(str::trim);
    let answers = part.answers(call, given)?;
    draft.answer(part, answers);
    if part == Part::Server {
        // It was asked just now, or it would not be an answer.
        draft.pass(part);
    }
    draft.later.retain(|later| *later != part);
    if !draft.has(part) {
        draft.parts.push(part);
        draft
            .parts
            .sort_by_key(|p| Part::ALL.iter().position(|q| q == p));
    }
    draft.looked_at(call, &[part], super::draft::Secrets::Told)?;
    let own_google = draft.settings.get("signIn.provider") == Some(&json!("google"))
        && draft.settings.contains_key("signIn.clientId");
    if part == Part::SignIn && own_google {
        match secret.filter(|secret| !secret.is_empty()) {
            Some(secret) => {
                secrets::keep_google(&current(call), secret)?;
                draft.passed.shift_remove(part.id());
                // It is in the file and in no answer that is kept, so the file on the Macs is an old one.
                draft.checked = Value::Null;
                draft.sent.clear();
            }
            None => drop(secrets::google(&current(call))?),
        }
    }
    draft.save(call)?;
    Ok(shown(call, Some(&draft)))
}

/// `mesa company check <part>`: tried for real, from this Mac.
fn check(call: &Call) -> Result<(Value, String), Failure> {
    person_only("Trying your company's setup")?;
    let part = Part::named(call.arg("part"))?;
    let mut draft = Draft::required(call)?;
    if draft.of(part).is_empty() {
        return Err(Failure::usage(format!(
            "{} has no answers yet.",
            part.title()
        )));
    }
    let (mut data, text) = checks::tried(call, &draft, part)?;
    // It may have waited for a browser: only the mark goes on top of what is there now.
    let tried = draft.of(part);
    draft = Draft::required(call)?;
    if draft.of(part) == tried {
        draft.pass(part);
        draft.save(call)?;
    }
    data["part"] = json!(part.id());
    data["passed"] = json!(true);
    data["message"] = json!(text);
    Ok((data, text))
}

/// `mesa company team <name>`: a setup of its own for a team, which starts as everyone's.
fn team(call: &Call) -> Result<(Value, String), Failure> {
    person_only("Setting Mesa up for a team")?;
    let name = call.arg("team");
    if call.values.given("remove") {
        draft::valid(name)?;
        if !draft::teams(call).iter().any(|team| team == name) {
            return Err(Failure::new("not_found", format!("no team {name}")));
        }
        Draft {
            team: name.into(),
            ..Draft::default()
        }
        .remove(call)?;
        let text = format!("The setup of {name} is gone. A file you made of it still works.");
        return Ok((json!({"removed": name, "teams": draft::teams(call)}), text));
    }
    let draft = Draft::required(call)?.copied(call, name)?;
    draft.save(call)?;
    Ok(shown(call, Some(&draft)))
}
