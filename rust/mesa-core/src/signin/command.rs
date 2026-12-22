//! `mesa sign-in`, `sign-in status`, `sign-in cancel` and `sign-out`.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::audit::event::{self, Event};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::managed::{self, Managed};
use crate::shared::state::iso;
use crate::signin::connect;
use crate::signin::kept;
use crate::signin::lock;
use crate::signin::provider::{self, Provider};

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let (data, text) = match call.name.as_str() {
        "sign-in" => sign_in(call)?,
        "sign-in cancel" => {
            let cancelled = connect::cancel();
            let text = match cancelled {
                true => "the sign-in was cancelled",
                false => "no sign-in waits for the browser",
            };
            (json!({"cancelled": cancelled}), text.to_owned())
        }
        "sign-out" => sign_out(call)?,
        _ => {
            let managed = managed::current()?;
            if let Some(managed) = &managed {
                crate::signin::keep(call, managed, call.values.given("check"));
            }
            let data = status(managed.as_ref());
            let text = described(&data);
            (data, text)
        }
    };
    Ok(say_data(call.json, &data, &text))
}

/// Sends the person to a sign-in's address, in the browser unless `--no-open`.
pub(crate) fn browser(call: &Call) -> impl Fn(&str) -> Result<(), Failure> {
    |url: &str| {
        if !call.json {
            eprintln!("Sign in in your browser. If it does not open, go to:\n{url}");
        }
        if !call.values.given("no-open") {
            // The link is there to copy when no browser opens.
            let _ = crate::sessions::input::browser_open::open_external(url);
        }
        Ok(())
    }
}

fn sign_in(call: &Call) -> Result<(Value, String), Failure> {
    crate::profile::context::person_only("Signing in")?;
    let managed = managed::current()?;
    let provider = managed.as_ref().and_then(provider::of);
    let (Some(managed), Some(provider)) = (managed, provider) else {
        return Err(Failure::usage(
            "no company asks for a sign-in on this Mac, and Mesa needs none",
        ));
    };
    let by = json!({"provider": provider.id()});
    let kept = connect::sign_in(&managed, &provider, browser(call)).inspect_err(|failed| {
        let reason = failed.details.as_ref().map(|details| &details["reason"]);
        if let Some(reason) = reason.and_then(Value::as_str) {
            let event = Event {
                action: "signin.refused",
                result: "refused",
                reason: Some(reason),
                data: by.clone(),
                ..Event::default()
            };
            event::note(call, event);
        }
    })?;
    let mut data = by;
    data["company"] = json!(kept.person.company);
    // Once, so that who reads the log can tell whose id it is.
    data["email"] = json!(kept.person.email);
    let event = Event {
        action: "signin.in",
        target: Some(&kept.person.stamp()),
        data,
        ..Event::default()
    };
    event::note(call, event);
    let data = status(Some(&managed));
    let text = described(&data);
    Ok((data, text))
}

fn sign_out(call: &Call) -> Result<(Value, String), Failure> {
    crate::profile::context::person_only("Signing out")?;
    connect::cancel();
    let removed = kept::locked(|| {
        let was = kept::read()?;
        kept::remove().map(|removed| (was, removed))
    });
    let (was, removed) = removed
        .unwrap_or_else(|| Err(kept::BUSY.into()))
        .map_err(Failure::internal)?;
    if let Some(kept) = &was {
        let event = Event {
            action: "signin.out",
            target: Some(&kept.person.stamp()),
            reason: Some("asked"),
            data: json!({"company": kept.person.company}),
            ..Event::default()
        };
        event::note(call, event);
    }
    let text = match removed {
        true => "signed out; the sign-in is gone from this Mac's Keychain",
        false => "nobody was signed in",
    };
    Ok((json!({"signedOut": removed}), text.to_owned()))
}

/// How the sign-in stands. Never a token.
fn status(managed: Option<&Managed>) -> Value {
    let mut data = json!({"provider": null, "required": false, "locked": null, "person": null,
        "checkedAt": null, "goodUntil": null, "lastError": null, "waiting": null, "problem": null});
    let Some((managed, provider)) = managed.and_then(|m| Some((m, provider::of(m)?))) else {
        return data;
    };
    data["provider"] = shown(&provider);
    data["required"] = json!(lock::required(managed));
    data["problem"] = json!(provider.usable().err().map(|refused| refused.message));
    data["waiting"] = json!(connect::link().map(|url| json!({"url": url})));
    let (kept, standing) = lock::standing(&provider, managed);
    if let Err(why) = standing
        && lock::required(managed)
    {
        let message = crate::signin::words::locked(why, managed);
        data["locked"] = json!({"reason": why.code(), "message": message});
    }
    if let Some(kept) = kept.filter(|kept| provider.is_of(kept)) {
        data["person"] = json!({"id": kept.person.stamp(), "name": kept.person.name,
            "email": kept.person.email, "company": kept.person.company});
        data["checkedAt"] = json!(iso(kept.checked));
        data["goodUntil"] = json!(iso(kept.checked + lock::grace(managed)));
        data["lastError"] = json!(kept.failed);
    }
    data
}

fn shown(provider: &Provider) -> Value {
    json!({"id": provider.id(), "name": provider.name(), "tested": provider.tested()})
}

fn described(status: &Value) -> String {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    if status["provider"].is_null() {
        return "no company asks for a sign-in on this Mac".into();
    }
    let untested = match status["provider"]["tested"] == true {
        true => "",
        false => " (untested)",
    };
    let mut lines = vec![format!(
        "provider: {}{untested}, {}",
        text(&status["provider"]["name"]),
        match status["required"] == true {
            true => "required",
            false => "not required",
        }
    )];
    let person = &status["person"];
    if person.is_object() {
        let named = [&person["email"], &person["name"], &person["id"]];
        let named = named.into_iter().find(|value| value.is_string());
        lines.push(format!(
            "signed in: {}, of {}",
            text(named.unwrap_or(&Value::Null)),
            text(&person["company"])
        ));
        lines.push(format!("last checked: {}", text(&status["checkedAt"])));
    }
    if status["locked"].is_object() {
        lines.push(text(&status["locked"]["message"]));
    }
    if status["lastError"].is_string() {
        let why = text(&status["lastError"]);
        lines.push(format!("the last check did not work: {why}"));
    }
    if status["problem"].is_string() {
        lines.push(text(&status["problem"]));
    }
    lines.join("\n")
}
