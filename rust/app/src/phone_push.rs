//! packages/core/src/phone/push.ts: `pushTest`, a sealed test notice through the pairing's broker
//! (`phone push-test`).

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};
use crate::phone_pair::{Broke, at, broker_error, call};

/// push.ts `paired`: the confirmed pairing and the Mac's seal key; `Err` is the answer.
fn paired(call_: &Call) -> Option<Result<(Value, [u8; 32]), ExitCode>> {
    let json = call_.json;
    let profile = crate::profile::name(call_)?;
    if let Err(code) = crate::config::open(call_)? {
        return Some(Err(code));
    }
    let pairing = match crate::keyed::pairing(&profile)? {
        Err(message) => return Some(Err(fail(json, "internal", &message))),
        Ok(Some(kept)) if kept.get("phoneKey").is_some_and(crate::js_json::truthy) => kept,
        Ok(_) => {
            let message = "this profile is not paired with a phone; mesa phone pair first";
            return Some(Err(usage_error(json, message)));
        }
    };
    let text = |k: &str| pairing[k].as_str();
    match crate::phone_seal::mac_keys(text("privateKey")?, text("phoneKey")?, text("pairingId")?) {
        Err(message) => Some(Err(fail(json, "internal", &message))),
        Ok((seal, _)) => Some(Ok((pairing, seal))),
    }
}

/// `phone push-test`: the broker's answer, with the pairing's id first.
pub fn test(call_: &Call) -> Option<ExitCode> {
    let json = call_.json;
    let (pairing, seal) = match paired(call_)? {
        Err(code) => return Some(code),
        Ok(found) => found,
    };
    let (id, broker) = (pairing["pairingId"].as_str()?, pairing["broker"].as_str()?);
    let notice = crate::phone_seal::seal_notice(
        &seal,
        id,
        "Mesa",
        "Pushes from this Mac reach your phone",
        None,
    )?;
    let body = crate::js_json::compact(&json!({"kind": "input", "notice": notice}));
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
    // `{ pairingId, ...answer }`: a string's or an array's spread makes index keys only JS orders.
    let mut data = Map::new();
    data.insert("pairingId".into(), json!(id));
    match answer {
        Value::Object(fields) => data.extend(fields),
        Value::String(_) | Value::Array(_) => return None,
        _ => {}
    }
    let data = Value::Object(crate::js_json::object_order(data));
    let to = data["pairingId"].clone();
    let to = crate::phone_pair::js_text(Some(&to))?;
    Some(say_data(
        json,
        &data,
        &format!("pushed a test notice to {to}"),
    ))
}
