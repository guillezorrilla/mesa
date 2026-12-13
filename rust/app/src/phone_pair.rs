//! packages/core/src/phone/pair.ts `pairingStatus` and `unpair` for a kept pairing, over
//! protocol/client.ts `pairingClient`'s routes on the pairing's broker: the broker's view, a
//! phone that joined confirmed from its sealed hello, and the listener's LaunchAgent.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::launch_agent::Agent;
use crate::output::{fail, say_data};

/// `PairingError`, or another error a route's caller rethrows as it is.
enum Broke {
    /// The HTTP status (0: unreachable), the error the broker named, and its reason.
    Status(u16, String, Option<String>),
    Thrown(String),
}

impl Broke {
    fn message(&self) -> String {
        match self {
            Broke::Status(status, code, reason) => {
                let why = reason.as_ref().map_or(String::new(), |r| format!(" ({r})"));
                format!("the broker answered {status} {code}{why}")
            }
            Broke::Thrown(message) => message.clone(),
        }
    }

    /// `isGone`: the broker holds no such pairing any more.
    fn gone(&self) -> bool {
        matches!(self, Broke::Status(401 | 404 | 410, ..))
    }
}

/// JS truthiness of a field that may be missing.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `String(v)` in a template; `None` for an object or array, whose text only JS knows.
fn js_text(v: Option<&Value>) -> Option<String> {
    Some(match v {
        None => "undefined".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => crate::js_json::number_text(n.as_f64()?),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Null) => "null".into(),
        Some(_) => return None,
    })
}

fn at(pairing_id: &str) -> String {
    format!(
        "/pairings/{}",
        crate::http::encode_uri_component(pairing_id)
    )
}

/// `pairingClient`'s `call`: JSON both ways, the token as a Bearer. `None` for a broker address
/// fetch and curl could read apart.
fn call(
    broker: &str,
    method: &str,
    path: &str,
    token: &str,
    body: Option<&str>,
) -> Option<Result<Value, Broke>> {
    let url = format!("{broker}{path}");
    if crate::browser_open::href(&url).as_deref() != Some(url.as_str()) {
        return None;
    }
    let bearer = format!("Bearer {token}");
    let mut headers = vec![("content-type", "application/json")];
    if !token.is_empty() {
        headers.push(("authorization", bearer.as_str()));
    }
    let response = match crate::http::request(method, &url, &headers, body)? {
        Err(_) => return Some(Err(Broke::Status(0, "unreachable".into(), None))),
        Ok(r) => r,
    };
    let read = if response.status == 204 {
        json!({})
    } else {
        response.json()?.unwrap_or_else(|| json!({}))
    };
    if response.ok() {
        return Some(Ok(read));
    }
    if read.is_null() {
        let message = "Cannot read properties of null (reading 'error')";
        return Some(Err(Broke::Thrown(message.into())));
    }
    let code = match read.get("error") {
        None | Some(Value::Null) => "failed".to_owned(),
        found => js_text(found)?,
    };
    let reason = read
        .get("reason")
        .and_then(Value::as_str)
        .filter(|r| !r.is_empty());
    Some(Err(Broke::Status(
        response.status,
        code,
        reason.map(str::to_owned),
    )))
}

/// `brokerError`: a broker failure as the person reads it.
fn broker_error(error: &Broke, broker: &str) -> String {
    match error {
        Broke::Status(0, ..) => format!("couldn't reach the broker at {broker}"),
        Broke::Status(429, ..) => "the broker is busy, wait a minute and try again".into(),
        Broke::Status(_, code, _) if code == "not_configured" => {
            format!("the broker at {broker} does not take phone pairings")
        }
        other => other.message(),
    }
}

fn service(profile: &str) -> String {
    format!("mesa.{profile}.phone")
}

/// `macPairingStore.forget`: the pairing goes only if it is still the kept one.
fn forget(profile: &str, pairing_id: &str) -> Option<Result<(), String>> {
    match crate::keyed::pairing(profile)? {
        Err(message) => Some(Err(message)),
        Ok(Some(kept)) if kept["pairingId"] == pairing_id => {
            Some(crate::keychain::delete(&service(profile), "pairing")?.map(|_| ()))
        }
        Ok(_) => Some(Ok(())),
    }
}

/// The schema's keys, in the order `macPairing.parse` gives them.
const KEYS: [&str; 12] = [
    "broker",
    "pairingId",
    "macToken",
    "privateKey",
    "publicKey",
    "createdAt",
    "expiresAt",
    "secret",
    "phoneKey",
    "pairedAt",
    "sentSeq",
    "takenSeq",
];

/// `confirm`: a joined phone's hello must open with its key and carry the QR's secret; then the
/// pairing is kept without the secret and the box acked. `Err` is the message thrown.
fn confirm(
    profile: &str,
    pairing: &Value,
    phone_key: &str,
    joined: &Value,
) -> Option<Result<bool, String>> {
    let text = |k: &str| pairing[k].as_str();
    let (id, broker, token) = (text("pairingId")?, text("broker")?, text("macToken")?);
    let open_key = match crate::phone_seal::mac_keys(text("privateKey")?, phone_key, id) {
        Err(message) => return Some(Err(message)),
        Ok((_, open_key)) => open_key,
    };
    let inbox = format!("{}/messages", at(id));
    let read = match call(broker, "GET", &inbox, token, None)? {
        Err(e) => return Some(Err(e.message())),
        Ok(read) => read,
    };
    // shortcut: a reply with no messages array, or a delivery with no box text, throws a TypeError
    // in core whose wording only node has: those go to the original.
    for delivery in read.get("messages")?.as_array()? {
        let sealed = delivery.get("box")?.as_str()?;
        let Some((seq, secret)) = crate::phone_seal::hello(&open_key, id, sealed)? else {
            continue;
        };
        if text("secret") != Some(secret.as_str()) {
            continue;
        }
        let mut next: Map<String, Value> = KEYS
            .iter()
            .filter_map(|k| Some((k.to_string(), pairing.get(*k)?.clone())))
            .collect();
        next.shift_remove("secret");
        next.insert("phoneKey".into(), json!(phone_key));
        next.insert("pairedAt".into(), joined.clone());
        next.insert("takenSeq".into(), seq);
        let kept = crate::js_json::compact(&Value::Object(next));
        if let Err(message) = crate::keychain::set(&service(profile), "pairing", &kept)? {
            return Some(Err(message));
        }
        let mut up_to = Map::new();
        if let Some(delivery_id) = delivery.get("id") {
            up_to.insert("upTo".into(), delivery_id.clone());
        }
        let body = crate::js_json::compact(&Value::Object(up_to));
        if let Err(e) = call(
            broker,
            "POST",
            &format!("{}/ack", at(id)),
            token,
            Some(&body),
        )? {
            return Some(Err(e.message()));
        }
        return Some(Ok(true));
    }
    Some(Ok(false))
}

/// `phone status` for a kept pairing.
pub fn status(call_: &Call, profile: &str, pairing: &Value) -> Option<ExitCode> {
    let json = call_.json;
    let id = pairing["pairingId"].as_str()?;
    let broker = pairing["broker"].as_str()?;
    let agent = Agent::phone(call_)?;
    let me = crate::original::self_words();
    let paired = truthy(pairing.get("phoneKey"));
    let not_paired = || Some(say_data(json, &json!({"paired": false}), "not paired"));
    let state = match call(broker, "GET", &at(id), pairing["macToken"].as_str()?, None)? {
        Ok(state) => state,
        Err(e) if e.gone() => {
            if let Err(message) = forget(profile, id)? {
                return Some(fail(json, "internal", &message));
            }
            return not_paired();
        }
        // The catch's own word, as a body of "unreachable" would read too.
        Err(_) if paired => json!("unreachable"),
        Err(e) => return Some(fail(json, "internal", &broker_error(&e, broker))),
    };
    if !truthy(Some(&state)) {
        return not_paired();
    }
    let unreachable = state == "unreachable";
    let field = |k: &str| state.as_object().and_then(|o| o.get(k));
    let answer = |mut data: Value, listener: Value| {
        data.as_object_mut()?.extend(listener.as_object()?.clone());
        let mut text = format!("paired {id} since {}", js_text(data.get("since"))?);
        if truthy(data.get("phoneLastSeen")) {
            text += &format!(", phone last seen {}", js_text(data.get("phoneLastSeen"))?);
        }
        if truthy(data.get("listenerOutdated")) {
            text += &format!(
                "; the listener still runs {}",
                js_text(data.get("listenerVersion"))?
            );
        }
        Some(say_data(json, &data, &text))
    };
    if paired {
        let mut data = json!({"paired": true, "pairingId": id});
        if truthy(pairing.get("pairedAt")) {
            data["since"] = pairing["pairedAt"].clone();
        }
        if !unreachable && truthy(field("phoneSeenAt")) {
            data["phoneLastSeen"] = field("phoneSeenAt")?.clone();
        }
        return answer(data, agent.ensure(me.as_deref())?);
    }
    if unreachable {
        return not_paired();
    }
    if truthy(field("phoneKey")) && truthy(field("joinedAt")) {
        // The listener may need this CLI's words: known before anything is written.
        me.as_ref()?;
        let joined = field("joinedAt")?;
        match confirm(profile, pairing, field("phoneKey")?.as_str()?, joined)? {
            Err(message) => return Some(fail(json, "internal", &message)),
            Ok(true) => {
                let mut data = json!({"paired": true, "pairingId": id, "since": joined});
                if let Some(seen) = field("phoneSeenAt") {
                    data["phoneLastSeen"] = seen.clone();
                }
                return answer(data, agent.ensure(me.as_deref())?);
            }
            Ok(false) => {}
        }
    }
    let expires = pairing["expiresAt"].as_str()?;
    let data = json!({"paired": false, "pending": true, "pairingId": id, "expiresAt": expires});
    let text = format!("waiting for the phone to scan {id} (until {expires})");
    Some(say_data(json, &data, &text))
}

/// `phone unpair` for a kept pairing: the broker told, the Keychain item gone even when it
/// cannot be, then the listener's LaunchAgent; a receipt names the pairing.
pub fn unpair(call_: &Call, profile: &str, pairing: &Value) -> Option<ExitCode> {
    let json = call_.json;
    let id = pairing["pairingId"].as_str()?;
    let broker = pairing["broker"].as_str()?;
    let agent = Agent::phone(call_)?;
    let removed = match call(
        broker,
        "DELETE",
        &at(id),
        pairing["macToken"].as_str()?,
        None,
    )? {
        Ok(_) => true,
        Err(e) => e.gone(),
    };
    if let Err(message) = crate::keychain::delete(&service(profile), "pairing")? {
        return Some(fail(json, "internal", &message));
    }
    let _ = agent.uninstall();
    let action = crate::receipt_write::Action {
        kind_type: "action",
        kind: "phone",
        summary: "Unpaired the phone".into(),
        project: None,
        inputs: json!({}),
        outputs: json!({"phone": id}),
    };
    let kept = crate::receipt_write::record(call_, action)?;
    let data = json!({"unpaired": true, "pairingId": id, "brokerRemoved": removed});
    let text = if removed {
        format!("unpaired {id}")
    } else {
        format!("unpaired {id} here; the broker could not be reached, so it lapses there")
    };
    Some(crate::receipt_write::recorded(json, data, &text, kept))
}
