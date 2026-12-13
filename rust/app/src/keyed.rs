//! The Keychain's commands: the sources list and disconnect, the decision models' keys and the
//! model in use, the phone's pairing as the Mac keeps it, and the tickets reads of a source not
//! connected. What needs a source, the broker or a model answering over the network goes to
//! the original.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::connection::{self, SOURCES};
use crate::dispatch::Call;
use crate::keychain::failed;
use crate::output::say_data;

/// The source a tickets command reads first: Jira's site, ClickUp's Workspaces, GitHub's repos,
/// Linear's teams. A view given flags, or repos for a project (its origin read beside), go to the
/// original.
fn ticket_source(call: &Call) -> Option<&'static str> {
    let only = |allowed: &[&str]| {
        call.values
            .names()
            .iter()
            .all(|n| ["json", "profile"].contains(n) || allowed.contains(n))
    };
    match call.name.as_str() {
        "tickets locations" | "tickets saved-views" => Some("clickup"),
        "tickets repos" if only(&[]) => Some("github"),
        "tickets teams" | "tickets team" => Some("linear"),
        _ => None,
    }
}

/// decisions/keys.ts: the key each model answers with, and its service.
const KEYS: [(&str, &str); 2] = [("typesafe", "jev"), ("cloudflare", "clef")];

fn keys_service(profile: &str) -> String {
    format!("mesa-{profile}-decisions")
}

/// A stored key and when it was added, `None` for none, or the Keychain's error.
type KeyRead = Option<Result<Option<(String, Option<String>)>, String>>;

/// `decisionKeys.read`: the stored key and when it was added; an item that is not Mesa's JSON is
/// the bare key. `Ok(None)` for none (or an empty item).
fn read_key(profile: &str, provider: &str) -> KeyRead {
    let raw = match crate::keychain::get(&keys_service(profile), provider)? {
        Err(message) => return Some(Err(message)),
        Ok(None) => return Some(Ok(None)),
        Ok(Some(raw)) if raw.is_empty() => return Some(Ok(None)),
        Ok(Some(raw)) => raw,
    };
    if let Some(Some(stored)) = crate::js_json::parse(&raw) {
        let key = stored
            .get("key")
            .and_then(Value::as_str)
            .filter(|k| !k.is_empty());
        let added = stored.get("addedAt").map(|a| a.as_str().map(str::to_owned));
        // StoredSchema passes: a key, and addedAt a string or absent.
        if let (Some(key), None | Some(Some(_))) = (key, &added) {
            return Some(Ok(Some((key.to_owned(), added.flatten()))));
        }
    } else {
        // A text JSON.parse reads as other than serde_json would is the original's.
        crate::js_json::parse(&raw)?;
    }
    Some(Ok(Some((raw, None))))
}

/// The other model's key, which a removal or a first key decides by.
fn other(model: &str) -> &'static str {
    if model == "jev" { "clef" } else { "jev" }
}

fn key_of(model: &str) -> &'static str {
    KEYS.iter()
        .find(|(_, m)| *m == model)
        .map_or("", |(k, _)| k)
}

/// macPairingStore's read: whether a pairing parses (`macPairing`).
fn pairing(profile: &str) -> Option<Result<Option<Value>, String>> {
    let raw = match crate::keychain::get(&format!("mesa.{profile}.phone"), "pairing")? {
        Err(message) => return Some(Err(message)),
        Ok(None) => return Some(Ok(None)),
        Ok(Some(raw)) => raw,
    };
    let Some(value) = crate::js_json::parse(&raw)? else {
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

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let profile = crate::profile::name(call)?;
    if let Some(source) = ticket_source(call) {
        // The provider's first read finds no connection, before the profile is opened.
        return match connection::read(&profile, source)? {
            Err(message) => Some(failed(json, &message)),
            Ok(Some(_)) => None,
            Ok(None) => Some(connection::not_connected(json, source)),
        };
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    match call.name.as_str() {
        "sources list" => {
            // Promise.all: every row's read starts before the first failure answers.
            let reads: Vec<_> = SOURCES
                .iter()
                .map(|(id, _)| connection::read(&profile, id))
                .collect::<Option<_>>()?;
            let mut rows = Vec::new();
            let src = crate::source_fetch::Sources::of(call)?;
            let mut account: Option<Value>;
            for ((id, label), stored) in SOURCES.iter().zip(reads) {
                let stored = match stored {
                    Err(message) => return Some(failed(json, &message)),
                    Ok(stored) => stored,
                };
                rows.push(match stored {
                    None => json!({"id": id, "label": label, "connected": false, "status": "disconnected"}),
                    // A connected one's account is read live from the source; a failed read leaves it out.
                    Some(c) if c["status"] == "connected" && {
                        account = crate::source_calls::account(&src, id)?.ok();
                        account.is_some()
                    } => {
                        json!({"id": id, "label": label, "connected": true, "status": c["status"], "account": account.take(), "sites": c["sites"]})
                    }
                    // With no account read, the item is read again, as the read may have marked it.
                    Some(c) => {
                        let again = match connection::read(&profile, id)? {
                            Err(message) => return Some(failed(json, &message)),
                            Ok(again) => again.unwrap_or(c),
                        };
                        json!({"id": id, "label": label, "connected": true, "status": again["status"], "sites": again["sites"]})
                    }
                });
            }
            let cells: Vec<Vec<String>> = rows
                .iter()
                .map(|r| {
                    let sites = r["sites"].as_array().map(|s| {
                        s.iter()
                            .filter_map(|x| x["name"].as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    });
                    let account = r["account"]["name"].as_str().unwrap_or_default();
                    vec![
                        r["id"].as_str().unwrap_or_default().to_owned(),
                        r["status"].as_str().unwrap_or_default().to_owned(),
                        account.to_owned(),
                        sites.unwrap_or_default(),
                    ]
                })
                .collect();
            let refs: Vec<Vec<&str>> = cells
                .iter()
                .map(|r| r.iter().map(String::as_str).collect())
                .collect();
            let text = crate::columns::columns(&refs).join("\n");
            Some(say_data(json, &json!({"sources": rows}), &text))
        }
        "sources disconnect" => {
            let source = call.one("source")?;
            let removed = match connection::remove(&profile, source)? {
                Err(message) => return Some(failed(json, &message)),
                Ok(removed) => removed,
            };
            let kept = if removed {
                let action = crate::receipt_write::Action {
                    kind_type: "action",
                    kind: "connection",
                    summary: format!("Disconnected {}", connection::label(source)),
                    project: None,
                    inputs: json!({"source": source}),
                    outputs: json!({"source": source}),
                };
                crate::receipt_write::record(call, action)?
            } else {
                (Value::Null, None)
            };
            let text = if removed {
                format!("disconnected {source}")
            } else {
                format!("{source} was not connected")
            };
            let data = json!({"source": source, "removed": removed});
            Some(crate::receipt_write::recorded(json, data, &text, kept))
        }
        "decisions key list" => {
            let mut keys = Vec::new();
            let mut cells: Vec<Vec<String>> = Vec::new();
            for (provider, _) in KEYS {
                match read_key(&profile, provider)? {
                    Err(message) => return Some(failed(json, &message)),
                    Ok(None) => {
                        keys.push(json!({"provider": provider, "set": false}));
                        cells.push(vec![provider.into(), "not set".into()]);
                    }
                    Ok(Some((key, added))) => {
                        let units: Vec<u16> = key.encode_utf16().collect();
                        let last4 =
                            String::from_utf16(&units[units.len().saturating_sub(4)..]).ok()?;
                        let mut row = json!({"provider": provider, "set": true});
                        let mut line = vec![provider.to_owned(), format!("set, ending in {last4}")];
                        if let Some(added) = added.filter(|a| !a.is_empty()) {
                            let day = crate::local_time::at(crate::schema::iso_ms(&added)?)?.day();
                            line.push(format!("added {day}"));
                            row["addedAt"] = json!(added);
                        }
                        row["last4"] = json!(last4);
                        keys.push(row);
                        cells.push(line);
                    }
                }
            }
            let model = config["decisions"]["model"].as_str()?;
            let refs: Vec<Vec<&str>> = cells
                .iter()
                .map(|r| r.iter().map(String::as_str).collect())
                .collect();
            let mut lines = crate::columns::columns(&refs);
            lines.push(format!("model {model}"));
            Some(say_data(json, &json!({"keys": keys}), &lines.join("\n")))
        }
        "decisions key remove" => {
            let provider = call.one("provider")?;
            let model = KEYS.iter().find(|(k, _)| *k == provider)?.1;
            let before = config["decisions"]["model"].as_str()?.to_owned();
            let removed = match crate::keychain::delete(&keys_service(&profile), provider)? {
                Err(message) => return Some(failed(json, &message)),
                Ok(removed) => removed,
            };
            let other_set = match read_key(&profile, key_of(other(model)))? {
                Err(message) => return Some(failed(json, &message)),
                Ok(found) => found.is_some(),
            };
            let next = if before != model {
                before.clone()
            } else if other_set {
                other(model).to_owned()
            } else {
                "none".to_owned()
            };
            if next != before
                && let Err(code) =
                    crate::config_set::set_value(call, "decisions.model", json!(next))?
            {
                return Some(code);
            }
            let done = if removed {
                format!("removed {provider}")
            } else {
                format!("{provider} was not set")
            };
            let data = json!({"provider": provider, "removed": removed, "model": next});
            Some(say_data(json, &data, &format!("{done}\nmodel {next}")))
        }
        "decisions use" => {
            let model = call.one("model")?;
            if model != "none" {
                let key = key_of(model);
                match read_key(&profile, key)? {
                    Err(message) => return Some(failed(json, &message)),
                    Ok(Some(_)) => {}
                    Ok(None) => {
                        let message =
                            format!("{model} has no key: run mesa decisions key set {key}");
                        return Some(crate::output::usage_error(json, &message));
                    }
                }
            }
            let changed = config["decisions"]["model"] != model;
            if let Err(code) = crate::config_set::set_value(call, "decisions.model", json!(model))?
            {
                return Some(code);
            }
            Some(say_data(
                json,
                &json!({"model": model, "changed": changed}),
                &format!("model {model}"),
            ))
        }
        // unpair finds no pairing: nothing changed, so no receipt. One kept goes to the broker.
        "phone unpair" | "phone status" => match pairing(&profile)? {
            Err(message) => Some(failed(json, &message)),
            Ok(Some(_)) => None,
            Ok(None) if call.name == "phone unpair" => Some(say_data(
                json,
                &json!({"unpaired": false, "receipt": null}),
                "not paired",
            )),
            Ok(None) => Some(say_data(json, &json!({"paired": false}), "not paired")),
        },
        _ => None,
    }
}
