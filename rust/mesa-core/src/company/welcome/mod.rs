//! What a person of the company sees once, and that they read it. It comes from the Managed config of this
//! Mac and never from a draft.

mod to_do;
pub(super) mod told;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::managed::{self, Managed};
use to_do::{ToDo, scheduler_is_on};
use told::{Mac, Record};

fn file() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".mesa/company-welcome.json")
}

/// What the company can see and the server it uses, as one hash: when that changes a person is told
/// again.
fn fingerprint(managed: &Managed) -> String {
    let what = json!([
        managed.only("org.name"),
        managed.only("audit.sink"),
        managed.only("audit.profiles"),
        managed.only("signIn.required"),
        managed.only("broker.url"),
    ]);
    crate::shared::hash::sha256(what.to_string().as_bytes())
}

/// As a person's first screen shows `managed`. `will` is what Continue does, and `sends` what is on.
fn screen(managed: &Managed, record: Option<&Record>, to_do: &ToDo) -> Value {
    let mut data = told::told(managed, record);
    data["signIn"] = json!(managed.only("signIn.required") == true);
    data["will"] = json!(to_do.words());
    data["sends"] = json!(to_do.sends());
    data
}

/// The screen of a draft, on a Mac that is new to Mesa.
pub(super) fn preview(call: &Call, managed: &Managed) -> Value {
    let record = told::record(call, managed, Mac::New);
    let to_do = ToDo::of(record.as_ref(), |_| false);
    let mut data = screen(managed, record.as_ref(), &to_do);
    data["needs"] = needs(managed, true, managed.sets("sharing.bucket"));
    data
}

/// The keys no company's file holds, which each person gives once.
fn needs(managed: &Managed, record: bool, share: bool) -> Value {
    let key = crate::audit::sending::sink::key_kind(managed).filter(|_| record);
    json!({"recordKey": key, "shareKey": share})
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
    lines.extend(data["sends"].as_str().map(str::to_owned));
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
    let look = || {
        let record = told::record(call, &managed, Mac::This);
        let to_do = ToDo::of(record.as_ref(), scheduler_is_on);
        (record, to_do)
    };
    let (mut record, mut to_do) = look();
    if goes_on {
        to_do.run(call)?;
        (record, to_do) = look();
        let text = json!({"of": of}).to_string();
        crate::shared::state::written(&file(), text.as_bytes(), 0o600)?;
    }
    let seen = crate::shared::state::read_object(&file()).get("of") == Some(&json!(of));
    let mut data = screen(&managed, record.as_ref(), &to_do);
    data["managed"] = json!(true);
    data["seen"] = json!(seen);
    let share =
        managed.sets("sharing.bucket") && crate::sessions::share::bucket::own::wants_key(call);
    data["needs"] = needs(
        &managed,
        crate::audit::sending::sink::wants_key(&managed)?,
        share,
    );
    let text = text(&data);
    Ok((data, text))
}
