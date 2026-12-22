//! What a person of the company sees once, and what their Continue does: makes the profile the company
//! collects from when the Mac has none, and turns on the scheduler that sends the record. It comes from
//! the Managed config of this Mac and never from a draft.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use super::told::{self, listed};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::managed::{self, Managed};

fn file() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".mesa/company-welcome.json")
}

/// What the company can see, as one hash: when that changes a person is told again.
fn fingerprint(managed: &Managed) -> String {
    let what = json!([
        managed.only("org.name"),
        managed.only("audit.sink"),
        managed.only("audit.profiles"),
        managed.only("signIn.required"),
    ]);
    crate::audit::sha256(what.to_string().as_bytes())
}

/// Mesa itself on `profile`: its answer, or why it gave none.
fn mesa(profile: &str, args: &[&str]) -> Result<Value, Failure> {
    let me = crate::shared::self_path::me().unwrap_or_default();
    let [program, before @ ..] = &me[..] else {
        return Err(Failure::internal("Mesa does not find itself"));
    };
    let ran = Command::new(program)
        .args(before)
        .args(["--profile", profile])
        .args(args)
        .arg("--json")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Failure::internal(e.to_string()))?;
    let said: Value = serde_json::from_slice(&ran.stdout).unwrap_or_default();
    match ran.status.success() {
        true => Ok(said),
        false => Err(Failure::internal(
            said["error"]["message"]
                .as_str()
                .unwrap_or("Mesa could not finish this")
                .to_owned(),
        )),
    }
}

/// What Continue has still to do: the profile to make, and the ones whose scheduler is off.
struct ToDo {
    make: Option<String>,
    turn_on: Vec<String>,
}

impl ToDo {
    fn of(call: &Call, managed: &Managed, is_on: impl Fn(&str) -> bool) -> ToDo {
        let Some(record) = told::record(call, managed) else {
            return ToDo {
                make: None,
                turn_on: Vec::new(),
            };
        };
        let make = match record.here.is_empty() {
            true => record.profiles.first().cloned(),
            false => None,
        };
        let on = record.here.into_iter().filter(|name| !is_on(name));
        ToDo {
            turn_on: on.chain(make.clone()).collect(),
            make,
        }
    }

    fn words(&self) -> Vec<String> {
        let make = self.make.as_ref().map(|name| {
            format!("Mesa makes a profile called {name} for your work, with its own notes.")
        });
        let names: Vec<&str> = self.turn_on.iter().map(String::as_str).collect();
        let send = (!names.is_empty()).then(|| {
            format!(
                "Mesa's scheduler goes on for {}: it sends the record once an hour, also when Mesa's window is closed.",
                listed(&names)
            )
        });
        make.into_iter().chain(send).collect()
    }
}

fn scheduler_is_on(profile: &str) -> bool {
    mesa(profile, &["automations", "status"]).is_ok_and(|said| said["data"]["installed"] == true)
}

/// As a person's first screen shows `managed`. `will` is what Continue does.
fn screen(call: &Call, managed: &Managed, to_do: &ToDo) -> Value {
    let mut data = told::told(call, managed);
    data["signIn"] = json!(managed.only("signIn.required") == true);
    data["will"] = json!(to_do.words());
    data
}

/// The screen of a draft, on a Mac where nothing was turned on yet.
pub(super) fn preview(call: &Call, managed: &Managed) -> Value {
    screen(call, managed, &ToDo::of(call, managed, |_| false))
}

pub(super) fn text(data: &Value) -> String {
    let company = data["company"].as_str().unwrap_or_default();
    let mut lines = vec![format!("{company} manages Mesa on this Mac")];
    let parts = [
        ("What it set", "sets"),
        ("What it can see", "sees"),
        ("What it cannot see", "hides"),
        ("When you continue", "will"),
    ];
    for (title, key) in parts {
        let rows = data[key].as_array().into_iter().flatten();
        let rows: Vec<String> = rows
            .filter_map(Value::as_str)
            .map(|row| format!("  {row}"))
            .collect();
        match (rows.is_empty(), key) {
            (true, "sees") => lines.push("It gets no record of your work.".into()),
            (true, _) => {}
            (false, _) => {
                lines.push(format!("{title}:"));
                lines.extend(rows);
            }
        }
    }
    lines.join("\n")
}

/// `mesa company welcome`: what this Mac's person is told, and with `--continue` that they read it.
pub(super) fn answer(call: &Call) -> Result<(Value, String), Failure> {
    let goes_on = call.values.given("continue");
    if goes_on {
        crate::profile::context::person_only("Continuing past your company's page")?;
    }
    let Some(managed) = managed::current()? else {
        let text = "No company manages Mesa on this Mac.".to_owned();
        return Ok((json!({"managed": false, "seen": true}), text));
    };
    let of = fingerprint(&managed);
    let to_do = ToDo::of(call, &managed, scheduler_is_on);
    if goes_on {
        if let Some(name) = &to_do.make {
            mesa(name, &["profile", "create", name, "--new-vault"])?;
        }
        for name in &to_do.turn_on {
            mesa(name, &["automations", "install"])?;
        }
        let text = json!({"of": of}).to_string();
        crate::shared::state::written(&file(), text.as_bytes(), 0o600)?;
    }
    let seen = crate::shared::state::read_object(&file()).get("of") == Some(&json!(of));
    let left = match goes_on {
        true => ToDo::of(call, &managed, scheduler_is_on),
        false => to_do,
    };
    let mut data = screen(call, &managed, &left);
    data["managed"] = json!(true);
    data["seen"] = json!(seen);
    // Keys no company's file holds, which each person gives once.
    data["needs"] = json!({
        "recordKey": crate::audit::sink::wants_key(&managed)?,
        "shareKey": managed.sets("sharing.bucket")
            && crate::sessions::share::own::wants_key(call),
    });
    let text = text(&data);
    Ok((data, text))
}
