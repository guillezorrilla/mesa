//! packages/core/src/phone/push.ts: `pushPending`, the Inbox's new question, permission and finished
//! notices sealed for the paired phone when `phone.push` allows it now (`phone push`, and first in
//! `notifications deliver`), and `pushTest`, a sealed test notice (`phone push-test`).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::phone::pair::{Broke, at, broker_error, call};
use crate::profile::managed::rules;

/// push.ts `paired`: the confirmed pairing and the Mac's seal key; `Err` is the answer.
fn paired(call_: &Call) -> Option<Result<(Value, [u8; 32]), ExitCode>> {
    let json = call_.json;
    let profile = crate::profile::context::name(call_)?;
    if let Err(code) = crate::profile::config::open(call_)? {
        return Some(Err(code));
    }
    let pairing = match crate::profile::keyed::pairing(&profile)? {
        Err(message) => return Some(Err(fail(json, "internal", &message))),
        Ok(Some(kept))
            if kept
                .get("phoneKey")
                .is_some_and(crate::shared::formats::js_json::truthy) =>
        {
            kept
        }
        Ok(_) => {
            let message = "this profile is not paired with a phone; mesa phone pair first";
            return Some(Err(usage_error(json, message)));
        }
    };
    let text = |k: &str| pairing[k].as_str();
    match crate::phone::protocol::seal::mac_keys(
        text("privateKey")?,
        text("phoneKey")?,
        text("pairingId")?,
    ) {
        Err(message) => Some(Err(fail(json, "internal", &message))),
        Ok((seal, _)) => Some(Ok((pairing, seal))),
    }
}

/// `{ pairingId, ...answer }`: a string spreads its UTF-16 units (a character past the BMP into two
/// lone surrogates, as js_json markers) and an array its items, under index keys, which JavaScript
/// orders first.
fn spread(id: &str, answer: Value) -> Value {
    let mut data = Map::new();
    data.insert("pairingId".into(), json!(id));
    match answer {
        Value::Object(fields) => data.extend(fields),
        Value::String(text) => {
            for (i, unit) in text.encode_utf16().enumerate() {
                data.insert(
                    i.to_string(),
                    crate::shared::formats::js_json::string(&[unit]),
                );
            }
        }
        Value::Array(items) => {
            for (i, item) in items.into_iter().enumerate() {
                data.insert(i.to_string(), item);
            }
        }
        _ => {}
    }
    Value::Object(crate::shared::formats::js_json::object_order(data))
}

/// `phone push-test`: the broker's answer, with the pairing's id first.
pub fn test(call_: &Call) -> Option<ExitCode> {
    let json = call_.json;
    let (pairing, seal) = match paired(call_)? {
        Err(code) => return Some(code),
        Ok(found) => found,
    };
    let (id, broker) = (pairing["pairingId"].as_str()?, pairing["broker"].as_str()?);
    let notice = crate::phone::protocol::seal::seal_notice(
        &seal,
        id,
        "Mesa",
        "Pushes from this Mac reach your phone",
        None,
    )?;
    let body =
        crate::shared::formats::js_json::compact(&json!({"kind": "input", "notice": notice}));
    let path = format!("{}/push", at(id));
    let answer = match call(
        broker,
        "POST",
        &path,
        pairing["macToken"].as_str()?,
        Some(&body),
    )? {
        Err(Broke::Status(_, code, _)) if code == "no_device" => {
            let message = "the phone has not allowed notifications yet: open Mesa on it";
            return Some(usage_error(json, message));
        }
        Err(e) => return Some(fail(json, "internal", &broker_error(&e, broker))),
        Ok(answer) => answer,
    };
    let data = spread(id, answer);
    let to = data["pairingId"].clone();
    let to = crate::phone::pair::js_text(Some(&to))?;
    Some(say_data(
        json,
        &data,
        &format!("pushed a test notice to {to}"),
    ))
}

/// away.ts `idleSeconds`: HIDIdleTime's nanoseconds as seconds.
fn idle_seconds(ioreg: &str) -> Option<f64> {
    ioreg
        .match_indices("\"HIDIdleTime\" = ")
        .find_map(|(at, key)| {
            let rest = &ioreg[at + key.len()..];
            let digits = &rest[..rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len())];
            (!digits.is_empty()).then(|| digits.parse::<f64>().ok().map(|n| n / 1e9))?
        })
}

/// away.ts `isAway`: the screen locked, or no input for `minutes`; a probe that fails is at the desk.
fn away(minutes: f64) -> bool {
    // Nobody sits at a machine that is reached over SSH.
    if crate::shared::system::linux() {
        return true;
    }
    let ioreg =
        |args: &[&str]| crate::shared::process::run("/usr/sbin/ioreg", args, 5).filter(|r| r.ok);
    let hid = ioreg(&["-c", "IOHIDSystem", "-d", "4"]);
    let root = ioreg(&["-n", "Root", "-d", "1"]);
    let locked = |text: &str| {
        text.contains("\"IOConsoleLocked\" = Yes")
            || text.contains("\"CGSSessionScreenIsLocked\"=Yes")
    };
    if root.is_some_and(|r| locked(&r.stdout)) {
        return true;
    }
    hid.and_then(|r| idle_seconds(&r.stdout))
        .is_some_and(|idle| idle >= minutes * 60.0)
}

/// push.ts `failure`: a broker's answer, or the thrown error as `String(error)` reads.
fn failure(error: &Broke) -> String {
    match error {
        Broke::Status(status, code, reason) => {
            let why = reason.as_ref().map_or(String::new(), |r| format!(" ({r})"));
            format!("{status} {code}{why}")
        }
        Broke::Thrown(message) => format!("TypeError: {message}"),
    }
}

/// `pushPending`: `{status, pushed, failed}`, or the MesaError's code and message.
pub fn pushed(call_: &Call) -> Option<Result<Value, (&'static str, String)>> {
    let file = crate::profile::context::path(call_, "config")?;
    let Some(config) = crate::profile::config::load(Path::new(&file))? else {
        return Some(Err((
            "not_found",
            crate::profile::config::not_found(Path::new(&file)),
        )));
    };
    let phone = &config["phone"];
    let outcome = |status: &str, pushed: Vec<String>, failed: Vec<Value>| {
        Some(Ok(
            json!({"status": status, "pushed": pushed, "failed": failed}),
        ))
    };
    if phone["push"] == "never" || rules::off("phone.pairing") {
        return outcome("off", vec![], vec![]);
    }
    let minutes = phone["awayAfter"].as_f64()?;
    let since = crate::shared::state::iso(
        crate::shared::state::now_ms() - (minutes * 60_000.0) as i64 - 600_000,
    );
    let items =
        crate::notifications::inbox::pending_pushes(call_, &since, phone["finished"] == true)?;
    if items.is_empty() {
        return outcome("none", vec![], vec![]);
    }
    let profile = crate::profile::context::name(call_)?;
    let pairing = match crate::profile::keyed::pairing(&profile)? {
        Err(message) => return Some(Err(("internal", message))),
        Ok(Some(kept))
            if kept
                .get("phoneKey")
                .is_some_and(crate::shared::formats::js_json::truthy) =>
        {
            kept
        }
        Ok(_) => return outcome("unpaired", vec![], vec![]),
    };
    let text = |k: &str| pairing[k].as_str();
    let (id, broker, token) = (text("pairingId")?, text("broker")?, text("macToken")?);
    let seal =
        match crate::phone::protocol::seal::mac_keys(text("privateKey")?, text("phoneKey")?, id) {
            Err(message) => return Some(Err(("internal", message))),
            Ok((seal, _)) => seal,
        };
    let paired_at = pairing
        .get("pairedAt")
        .and_then(Value::as_str)
        .unwrap_or("");
    let fresh: Vec<&Value> = items
        .iter()
        .filter(|item| {
            crate::shared::text::collate::js_cmp(item["at"].as_str().unwrap_or_default(), paired_at)
                .is_ge()
        })
        .collect();
    if fresh.is_empty() {
        return outcome("none", vec![], vec![]);
    }
    if phone["push"] == "away" && !away(minutes) {
        return outcome("at-desk", vec![], vec![]);
    }
    // Every notice is sealed before the claim, so nothing past it hands the call back.
    let sessions = crate::profile::context::path(call_, "sessions")?;
    let mut sends = Vec::new();
    for item in fresh.iter().rev() {
        let session = item["session"].as_str()?;
        let project = match crate::sessions::record::store::find(Path::new(&sessions), session)? {
            Err(()) => return None,
            Ok(record) => {
                record.and_then(|r| r.get("project").and_then(Value::as_str).map(str::to_owned))
            }
        };
        let label = project
            .as_deref()
            .map_or("General", crate::sessions::record::store::project_label);
        let title = item
            .get("sessionTitle")
            .and_then(Value::as_str)
            .unwrap_or("A session");
        let body = format!("{label}: {}", item["title"].as_str()?);
        let notice =
            crate::phone::protocol::seal::seal_notice(&seal, id, title, &body, Some(session))?;
        let kind = if item["kind"] == "finished" || item["kind"] == "automation" {
            "finished"
        } else {
            "input"
        };
        let body =
            crate::shared::formats::js_json::compact(&json!({"kind": kind, "notice": notice}));
        sends.push((item["id"].as_str()?.to_owned(), body));
    }
    let url = format!("{broker}{}/push", at(id));
    if !crate::phone::pair::plain_url(&url) {
        return None;
    }
    let claimed = crate::notifications::inbox::claim_pushes(
        call_,
        fresh
            .iter()
            .filter_map(|i| i["id"].as_str().map(str::to_owned))
            .collect(),
    )?;
    let (mut pushed, mut failed) = (Vec::new(), Vec::new());
    for (item, body) in sends.into_iter().filter(|(item, _)| claimed.contains(item)) {
        // shortcut: curl that does not start or answers what JSON.parse reads apart, past the
        // claim, hands back a call the original finds nothing left to push for.
        match call(
            broker,
            "POST",
            &format!("{}/push", at(id)),
            token,
            Some(&body),
        )? {
            Ok(_) => pushed.push(item),
            Err(e) => failed.push(json!({"id": item, "error": failure(&e)})),
        }
    }
    let status = match (pushed.is_empty(), failed.is_empty()) {
        (true, true) => "none",
        (_, false) => "failed",
        _ => "pushed",
    };
    outcome(status, pushed, failed)
}

/// `phone push`.
pub fn push(call_: &Call) -> Option<ExitCode> {
    let json = call_.json;
    let data = match pushed(call_)? {
        Err((code, message)) => return Some(fail(json, code, &message)),
        Ok(data) => data,
    };
    let (status, done, failed) = (
        data["status"].as_str()?,
        data["pushed"].as_array()?.len(),
        data["failed"].as_array()?.len(),
    );
    let text = match status {
        "pushed" | "failed" if failed > 0 => format!("pushed {done}, {failed} failed"),
        "pushed" | "failed" => format!("pushed {done}"),
        other => other.to_owned(),
    };
    Some(say_data(json, &data, &text))
}

#[cfg(test)]
mod twin {
    /// The fuzz twin of `spread` against `{ pairingId, ...answer }` in node:
    /// `PUSH_TWIN=<cases.jsonl>`, each `[the answer's JSON, JSON.stringify of the spread]`; an
    /// answer js_json::parse cannot hold counts apart.
    #[test]
    #[ignore]
    fn spread_against_node() {
        let path = std::env::var("PUSH_TWIN").unwrap();
        let (mut ok, mut unsure, mut bad) = (0, 0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (answer, node): (String, String) = serde_json::from_str(line).unwrap();
            let Some(Some(value)) = crate::shared::formats::js_json::parse(&answer) else {
                unsure += 1;
                continue;
            };
            let got = crate::shared::formats::js_json::compact(&super::spread("pid", value));
            if got == node {
                ok += 1;
            } else {
                bad.push(format!("{answer}: rust {got} node {node}"));
            }
        }
        eprintln!(
            "{}",
            serde_json::json!({"ok": ok, "unsure": unsure, "bad": bad.len()})
        );
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(8)]);
    }
}
