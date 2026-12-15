//! The Keychain's commands: the sources list and disconnect, the decision models' keys and the
//! model in use, and the phone's pairing as the Mac keeps it. What needs the broker or a model
//! answering over the network goes to the original.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::shared::keychain::failed;
use crate::sources::connection::{self, SOURCES};
use crate::sources::fetch::Sources;

/// decisions/keys.ts: the key each model answers with, and its service.
const KEYS: [(&str, &str); 2] = [("typesafe", "jev"), ("cloudflare", "clef")];

pub fn keys_service(profile: &str) -> String {
    format!("mesa-{profile}-decisions")
}

/// A stored key and when it was added, `None` for none, or the Keychain's error.
type KeyRead = Option<Result<Option<Stored>, String>>;

/// A stored key and when it was added, each a JS string (crate::shared::js_json::units).
pub type Stored = (Value, Option<Value>);

/// `decisionKeys.read`: the stored key and when it was added; an item that is not Mesa's JSON is
/// the bare key. `Ok(None)` for none (or an empty item).
pub(crate) fn read_key(profile: &str, provider: &str) -> KeyRead {
    match crate::shared::keychain::get(&keys_service(profile), provider)? {
        Err(message) => Some(Err(message)),
        Ok(None) => Some(Ok(None)),
        Ok(Some(raw)) => Some(Ok(stored_of(raw)?)),
    }
}

/// StoredSchema's reading of an item's text: `None` inside for an empty one, and `None` for one
/// nested past the js-json unit's depth.
pub fn stored_of(raw: String) -> Option<Option<Stored>> {
    use crate::shared::js_json::units;
    if raw.is_empty() {
        return Some(None);
    }
    if let Some(stored) = crate::shared::js_json::parse_js(&raw) {
        let key = stored
            .get("key")
            .filter(|k| units(k).is_some_and(|u| !u.is_empty()));
        let added = stored.get("addedAt").map(|a| units(a).map(|_| a.clone()));
        // StoredSchema passes: a key, and addedAt a string or absent.
        if let (Some(key), None | Some(Some(_))) = (key, &added) {
            return Some(Some((key.clone(), added.flatten())));
        }
    } else {
        crate::shared::js_json::parse(&raw)?;
    }
    Some(Some((Value::String(raw), None)))
}

/// `decisionKeys.list` with each row's line (keys.ts `line`): never the key, its last 4
/// characters and the day it was added.
#[allow(clippy::type_complexity)]
pub fn key_rows(profile: &str) -> Option<Result<(Vec<Value>, Vec<Vec<String>>), String>> {
    let mut keys = Vec::new();
    let mut cells: Vec<Vec<String>> = Vec::new();
    // Promise.all: both items are read before the first failure answers.
    let reads: Vec<_> = KEYS
        .iter()
        .map(|(provider, _)| read_key(profile, provider))
        .collect::<Option<_>>()?;
    for ((provider, _), read) in KEYS.into_iter().zip(reads) {
        match read {
            Err(message) => return Some(Err(message)),
            Ok(stored) => {
                let (row, line) = key_row(provider, stored)?;
                keys.push(row);
                cells.push(line);
            }
        }
    }
    Some(Ok((keys, cells)))
}

/// `decisionKeys.list`'s reads alone (Promise.all): both items, then the first failure.
pub fn read_both(profile: &str) -> Option<Result<(), String>> {
    let service = keys_service(profile);
    let reads: Vec<_> = KEYS
        .iter()
        .map(|(provider, _)| crate::shared::keychain::get(&service, provider))
        .collect::<Option<_>>()?;
    Some(reads.into_iter().try_for_each(|r| r.map(drop)))
}

/// One provider's row of `decisionKeys.list` and its line.
pub fn key_row(provider: &str, stored: Option<Stored>) -> Option<(Value, Vec<String>)> {
    use crate::shared::js_json::{lossy, units};
    let Some((key, added)) = stored else {
        return Some((
            json!({"provider": provider, "set": false}),
            vec![provider.into(), "not set".into()],
        ));
    };
    let units = units(&key)?;
    // `key.slice(-4)`: half a surrogate pair stays in the row and prints as U+FFFD in the line.
    let last4 = ::js_json::string(&units[units.len().saturating_sub(4)..]);
    let mut row = json!({"provider": provider, "set": true});
    let shown = lossy(&last4).unwrap_or_default();
    let mut line = vec![provider.to_owned(), format!("set, ending in {shown}")];
    // A lone surrogate is no date's (added_day), as U+FFFD is not.
    if let Some(added) = added.filter(|a| a.as_str() != Some("")) {
        line.push(format!("added {}", added_day(&lossy(&added)?)?));
        row["addedAt"] = added;
    }
    row["last4"] = json!(last4);
    Some((row, line))
}

/// keys.ts `line`'s `localDay(new Date(addedAt))`: an ISO time, a date alone (UTC) or a local
/// `YYYY-MM-DDTHH:mm[:ss]`; NaN's fields for a text with no digit, which V8 reads as no date (as
/// vault/daily.rs judges it). `None` for any other form, which V8's legacy parser reads.
fn added_day(added: &str) -> Option<String> {
    if !added.bytes().any(|b| b.is_ascii_digit()) {
        return Some("0NaN-NaN-NaN".into());
    }
    let date_only = match added.len() {
        4 => format!("{added}-01-01T00:00:00Z"),
        7 => format!("{added}-01T00:00:00Z"),
        10 => format!("{added}T00:00:00Z"),
        _ => String::new(),
    };
    // `+HH:MM` after the seconds: the time in UTC less the offset.
    let offset = || {
        let (head, zone) = added.split_at(added.len() - 6);
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let minutes = zone[1..3].parse::<i64>().ok()? * 60 + zone[4..6].parse::<i64>().ok()?;
        Some(crate::shared::schema::iso_ms(&format!("{head}Z"))? - sign * minutes * 60_000)
    };
    let ms = match crate::shared::schema::iso_ms(added)
        .or_else(|| crate::shared::schema::iso_ms(&date_only))
    {
        Some(ms) => ms,
        None if crate::shared::schema::iso_offset(added) => offset()?,
        None if crate::receipts::store::local_form(added) => {
            crate::receipts::store::started_ms(added)??
        }
        None => return None,
    };
    Some(crate::shared::local_time::at(ms)?.day())
}

/// `hasKey`: whether `model`'s key is in the Keychain, its item read as it is.
pub fn has_key(profile: &str, model: &str) -> Option<Result<bool, String>> {
    let raw = crate::shared::keychain::get(&keys_service(profile), key_of(model))?;
    Some(raw.map(|raw| raw.is_some_and(|r| !r.is_empty())))
}

/// The other model's key, which a removal or a first key decides by.
pub fn other(model: &str) -> &'static str {
    if model == "jev" { "clef" } else { "jev" }
}

pub fn key_of(model: &str) -> &'static str {
    KEYS.iter()
        .find(|(_, m)| *m == model)
        .map_or("", |(k, _)| k)
}

/// macPairingStore's read: whether a pairing parses (`macPairing`).
pub fn pairing(profile: &str) -> Option<Result<Option<Value>, String>> {
    let raw = match crate::shared::keychain::get(&format!("mesa.{profile}.phone"), "pairing")? {
        Err(message) => return Some(Err(message)),
        Ok(None) => return Some(Ok(None)),
        Ok(Some(raw)) => raw,
    };
    let Some(value) = crate::shared::js_json::parse(&raw)? else {
        return Some(Ok(None));
    };
    let text = |k: &str| value.get(k).is_some_and(Value::is_string);
    let maybe = |k: &str| value.get(k).is_none_or(Value::is_string);
    let seq = |k: &str| {
        value
            .get(k)
            .and_then(Value::as_f64)
            .is_some_and(|n| n >= 0.0 && n.fract() == 0.0 && n <= 9_007_199_254_740_991.0)
    };
    let valid = [
        "broker",
        "pairingId",
        "macToken",
        "privateKey",
        "publicKey",
        "createdAt",
        "expiresAt",
    ]
    .iter()
    .all(|k| text(k))
        && ["secret", "phoneKey", "pairedAt"].iter().all(|k| maybe(k))
        && seq("sentSeq")
        && seq("takenSeq");
    Some(Ok(valid.then_some(value)))
}

/// service.ts `row` past its read: a connected one's account read live from the source, left out
/// when that read fails, and then the item read again, as the read may have marked it.
fn row_of(src: &Sources, id: &str, stored: Option<Value>) -> Option<Result<Value, String>> {
    let label = connection::label(id);
    let Some(c) = stored else {
        return Some(Ok(
            json!({"id": id, "label": label, "connected": false, "status": "disconnected"}),
        ));
    };
    if c["status"] == "connected"
        && let Ok(account) = crate::sources::calls::account(src, id)?
    {
        return Some(Ok(
            json!({"id": id, "label": label, "connected": true, "status": c["status"], "account": account, "sites": c["sites"]}),
        ));
    }
    let again = match connection::read(&src.profile, id)? {
        Err(message) => return Some(Err(message)),
        Ok(again) => again.unwrap_or(c),
    };
    Some(Ok(
        json!({"id": id, "label": label, "connected": true, "status": again["status"], "sites": again["sites"]}),
    ))
}

/// service.ts `row`: one source as `mesa sources list` shows it.
pub fn row(src: &Sources, id: &str) -> Option<Result<Value, String>> {
    match connection::read(&src.profile, id)? {
        Err(message) => Some(Err(message)),
        Ok(stored) => row_of(src, id, stored),
    }
}

/// sources.ts' `line`: a row's id, status, account and sites (`siteNames`).
pub fn line(r: &Value) -> Vec<String> {
    let sites = r["sites"].as_array().map(|s| {
        s.iter()
            .filter_map(|x| x["name"].as_str())
            .collect::<Vec<_>>()
            .join(", ")
    });
    vec![
        r["id"].as_str().unwrap_or_default().to_owned(),
        r["status"].as_str().unwrap_or_default().to_owned(),
        r["account"]["name"].as_str().unwrap_or_default().to_owned(),
        sites.unwrap_or_default(),
    ]
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(keyed(call).unwrap_or_else(|code| code))
}

/// The Keychain's answer that this port did not read (`None` from shared/keychain.rs) as an error.
fn unread<T>(json: bool, read: Option<Result<T, String>>) -> Result<T, ExitCode> {
    match read {
        Some(Ok(value)) => Ok(value),
        Some(Err(message)) => Err(failed(json, &message)),
        None => Err(failed(json, "the Keychain's answer could not be read")),
    }
}

fn keyed(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let profile = crate::profile::context::current(call);
    let config = crate::profile::config::loaded(call)?;
    // ConfigSchema defaults the model; a config that loaded has one.
    let model_now = config["decisions"]["model"]
        .as_str()
        .unwrap_or("none")
        .to_owned();
    match call.name.as_str() {
        "sources list" => {
            // Promise.all: every row's read starts before the first failure answers.
            let reads: Vec<_> = SOURCES
                .iter()
                .map(|(id, _)| connection::read(&profile, id))
                .collect();
            let mut rows = Vec::new();
            let src = crate::sources::fetch::Sources::of(call)
                .ok_or_else(|| failed(json, "the sources' settings could not be read"))?;
            for ((id, _), stored) in SOURCES.iter().zip(reads) {
                let stored = unread(json, stored)?;
                rows.push(unread(json, row_of(&src, id, stored))?);
            }
            let cells: Vec<Vec<String>> = rows.iter().map(line).collect();
            let refs: Vec<Vec<&str>> = cells
                .iter()
                .map(|r| r.iter().map(String::as_str).collect())
                .collect();
            let text = crate::cli::columns::columns(&refs).join("\n");
            Ok(say_data(json, &json!({"sources": rows}), &text))
        }
        "sources disconnect" => {
            let source = call.arg("source");
            let removed = unread(json, connection::remove(&profile, source))?;
            let kept = if removed {
                let action = crate::receipts::write::Action {
                    kind_type: "action",
                    kind: "connection",
                    summary: format!("Disconnected {}", connection::label(source)),
                    project: None,
                    inputs: json!({"source": source}),
                    outputs: json!({"source": source}),
                    ..Default::default()
                };
                // A receipt that cannot be written is the warning recorder.ts gives.
                crate::receipts::write::record(call, action).unwrap_or_else(|| {
                    let warning = "no receipt: the receipt could not be written";
                    (Value::Null, Some(warning.to_owned()))
                })
            } else {
                (Value::Null, None)
            };
            let text = if removed {
                format!("disconnected {source}")
            } else {
                format!("{source} was not connected")
            };
            let data = json!({"source": source, "removed": removed});
            Ok(crate::receipts::write::recorded(json, data, &text, kept))
        }
        "decisions key list" => {
            let (keys, cells) = unread(json, key_rows(&profile))?;
            let model = &model_now;
            let refs: Vec<Vec<&str>> = cells
                .iter()
                .map(|r| r.iter().map(String::as_str).collect())
                .collect();
            let mut lines = crate::cli::columns::columns(&refs);
            lines.push(format!("model {model}"));
            Ok(say_data(json, &json!({"keys": keys}), &lines.join("\n")))
        }
        "decisions key remove" => {
            let provider = call.arg("provider");
            // keys.ts `keyProvider`.
            let Some(&(_, model)) = KEYS.iter().find(|(k, _)| *k == provider) else {
                let names: Vec<&str> = KEYS.iter().map(|(k, _)| *k).collect();
                let message = format!("unknown key {provider}; one of {}", names.join(", "));
                return Err(crate::cli::output::usage_error(json, &message));
            };
            let before = model_now.clone();
            let removed = unread(
                json,
                crate::shared::keychain::delete(&keys_service(&profile), provider),
            )?;
            let other_set = unread(json, has_key(&profile, other(model)))?;
            let next = if before != model {
                before.clone()
            } else if other_set {
                other(model).to_owned()
            } else {
                "none".to_owned()
            };
            if next != before {
                set_model(call, &next)?;
            }
            let done = if removed {
                format!("removed {provider}")
            } else {
                format!("{provider} was not set")
            };
            let data = json!({"provider": provider, "removed": removed, "model": next});
            Ok(say_data(json, &data, &format!("{done}\nmodel {next}")))
        }
        "decisions use" => {
            let model = call.arg("model");
            if model != "none" && !unread(json, has_key(&profile, model))? {
                let key = key_of(model);
                let message = format!("{model} has no key: run mesa decisions key set {key}");
                return Err(crate::cli::output::usage_error(json, &message));
            }
            let changed = model_now != model;
            set_model(call, model)?;
            Ok(say_data(
                json,
                &json!({"model": model, "changed": changed}),
                &format!("model {model}"),
            ))
        }
        // "phone unpair" and "phone status", the rest the unit routes here. unpair finds no
        // pairing: nothing changed, so no receipt. One kept goes to the broker.
        _ => match unread(json, pairing(&profile))? {
            Some(kept) => {
                let answered = if call.name == "phone unpair" {
                    crate::phone::pair::unpair(call, &profile, &kept)
                } else {
                    crate::phone::pair::status(call, &profile, &kept)
                };
                answered.ok_or_else(|| failed(json, "the phone's broker could not be reached"))
            }
            None if call.name == "phone unpair" => Ok(say_data(
                json,
                &json!({"unpaired": false, "receipt": null}),
                "not paired",
            )),
            None => Ok(say_data(json, &json!({"paired": false}), "not paired")),
        },
    }
}

/// `config.set('decisions.model', model)` as the decision models set it.
fn set_model(call: &Call, model: &str) -> Result<(), ExitCode> {
    crate::profile::config_set::set_value(call, "decisions.model", json!(model)).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last4_keeps_half_a_pair_as_js_does() {
        // '\u{1F600}abc'.slice(-4) is the low half and abc.
        let (row, line) = key_row("typesafe", Some((json!("\u{1F600}abc"), None))).unwrap();
        assert_eq!(
            crate::shared::js_json::compact(&row),
            format!(
                "{{\"provider\":\"typesafe\",\"set\":true,\"last4\":\"{}ude00abc\"}}",
                '\\'
            )
        );
        assert_eq!(line[1], "set, ending in \u{fffd}abc");
        let raw = format!("{{\"key\":\"x{}ud800\"}}", '\\');
        let (key, _) = stored_of(raw).unwrap().unwrap();
        assert_eq!(
            crate::shared::js_json::units(&key),
            Some(vec![0x78, 0xd800])
        );
    }
}
