//! packages/core/src/phone/pair.ts `startPairing`, and `pairingStatus` and `unpair` for a kept pairing, over
//! protocol/client.ts `pairingClient`'s routes on the pairing's broker: the broker's view, a
//! phone that joined confirmed from its sealed hello, and the listener's LaunchAgent.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data};
use crate::profile::managed::rules;
use crate::shared::launch_agent::Agent;
use crate::shared::system::System;

/// `PairingError`, or another error a route's caller rethrows as it is.
pub(crate) enum Broke {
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
    pub(crate) fn gone(&self) -> bool {
        matches!(self, Broke::Status(401 | 404 | 410, ..))
    }
}

/// `String(v)` in a template: `undefined` for an absent field.
pub(crate) fn js_text(v: Option<&Value>) -> Option<String> {
    Some(v.map_or_else(
        || "undefined".into(),
        crate::sessions::host::client::js_string,
    ))
}

pub(crate) fn at(pairing_id: &str) -> String {
    format!(
        "/pairings/{}",
        crate::shared::net::http::encode_uri_component(pairing_id)
    )
}

/// A URL fetch and curl read alike: one `new URL` keeps as it is (sessions/input/browser_open.rs `href`), or
/// one whose host is a dotted IPv4 address, which URL keeps too (a broker on this Mac).
pub(crate) fn plain_url(url: &str) -> bool {
    let named = url.split_once("://").and_then(|(scheme, rest)| {
        let end = rest.find(['/', '?', '#', ':']).unwrap_or(rest.len());
        crate::phone::protocol::message::ipv4(&rest[..end])
            .then(|| format!("{scheme}://ipv4.invalid{}", &rest[end..]))
    });
    let url = named.as_deref().unwrap_or(url);
    crate::sessions::input::browser_open::href(url).as_deref() == Some(url)
}

/// Refuses the phone at `broker` when the company turned the phone off or has another Broker.
pub(crate) fn allowed(broker: &str) -> Result<(), Failure> {
    rules::on("phone.pairing")?;
    rules::broker(broker).map_err(|failure| match failure.code == rules::BLOCKED {
        true => Failure {
            message:
                "Your company uses another Mesa server now: unpair, then pair your phone again"
                    .into(),
            ..failure
        },
        false => failure,
    })
}

/// `pairingClient`'s `call`: JSON both ways, the token as a Bearer. `None` for a broker address
/// fetch and curl could read apart.
pub(crate) fn call(
    broker: &str,
    method: &str,
    path: &str,
    token: &str,
    body: Option<&str>,
) -> Option<Result<Value, Broke>> {
    let url = format!("{broker}{path}");
    if !plain_url(&url) {
        return None;
    }
    // A pairing can always be ended.
    if method != "DELETE"
        && let Err(refused) = allowed(broker)
    {
        return Some(Err(Broke::Thrown(refused.message)));
    }
    let bearer = format!("Bearer {token}");
    let mut headers = vec![("content-type", "application/json")];
    if !token.is_empty() {
        headers.push(("authorization", bearer.as_str()));
    }
    let response = match crate::shared::net::http::request(method, &url, &headers, body)? {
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
pub(crate) fn broker_error(error: &Broke, broker: &str) -> String {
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
pub(crate) fn forget(profile: &str, pairing_id: &str) -> Option<Result<(), String>> {
    match crate::profile::keyed::pairing(profile)? {
        Err(message) => Some(Err(message)),
        Ok(Some(kept)) if kept["pairingId"] == pairing_id => {
            Some(crate::shared::keychain::delete(&service(profile), "pairing")?.map(|_| ()))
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

/// `{...pairing}` of a pairing macPairing.parse read: its schema's keys, in order.
pub(crate) fn kept_fields(pairing: &Value) -> Map<String, Value> {
    KEYS.iter()
        .filter_map(|k| Some((k.to_string(), pairing.get(*k)?.clone())))
        .collect()
}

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
    let open_key = match crate::phone::protocol::seal::mac_keys(text("privateKey")?, phone_key, id)
    {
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
        let Some((seq, secret)) = crate::phone::protocol::seal::hello(&open_key, id, sealed)?
        else {
            continue;
        };
        if text("secret") != Some(secret.as_str()) {
            continue;
        }
        let mut next = kept_fields(pairing);
        next.shift_remove("secret");
        next.insert("phoneKey".into(), json!(phone_key));
        next.insert("pairedAt".into(), joined.clone());
        next.insert("takenSeq".into(), seq);
        let kept = crate::shared::formats::js_json::compact(&Value::Object(next));
        if let Err(message) = crate::shared::keychain::set(&service(profile), "pairing", &kept)? {
            return Some(Err(message));
        }
        let mut up_to = Map::new();
        if let Some(delivery_id) = delivery.get("id") {
            up_to.insert("upTo".into(), delivery_id.clone());
        }
        let body = crate::shared::formats::js_json::compact(&Value::Object(up_to));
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

/// pair.ts `macName`: the computer name, with the profile when it is not the default.
fn mac_name(computer: Option<&str>, profile: &str) -> String {
    match computer {
        None => profile.to_owned(),
        Some(c) if profile == "default" => c.to_owned(),
        Some(c) => format!("{c} ({profile})"),
    }
}

/// link.ts `formatPairingLink`: the name cut to 64 UTF-16 units, as `slice` cuts it.
fn pairing_link(broker: &str, id: &str, secret: &str, mac_key: &str, name: &str) -> String {
    use crate::shared::net::http::form_encode as e;
    let mut link = format!(
        "mesa://pair?v=1&b={}&p={}&s={}&k={}",
        e(broker),
        e(id),
        e(secret),
        e(mac_key)
    );
    if !name.is_empty() {
        let units: Vec<u16> = name.encode_utf16().take(64).collect();
        link += &format!("&n={}", e(&String::from_utf16_lossy(&units)));
    }
    link
}

/// `phone pair`: service.ts `pair` over `startPairing`. A confirmed pairing is refused; a pending
/// one is removed at its broker, whatever it answers; a new one opened at the broker with the
/// secret's hash only, kept in the Keychain, and shown as a QR; the receipt names its id.
pub fn start(call_: &Call) -> Option<ExitCode> {
    let json = call_.json;
    let profile = crate::profile::context::name(call_)?;
    if let Err(code) = crate::profile::config::open(call_)? {
        return Some(code);
    }
    // The receipt's vault is settled before the broker hears anything.
    crate::receipts::write::ready(call_)?;
    let existing = match crate::profile::keyed::pairing(&profile)? {
        Err(message) => return Some(fail(json, "internal", &message)),
        Ok(existing) => existing,
    };
    if let Some(kept) = &existing {
        if kept
            .get("phoneKey")
            .is_some_and(crate::shared::formats::js_json::truthy)
        {
            let message = format!(
                "this profile is paired with a phone ({}); mesa phone unpair first",
                js_text(kept.get("pairingId"))?
            );
            return Some(crate::cli::output::usage_error(json, &message));
        }
        let (id, broker, token) = (
            kept["pairingId"].as_str()?,
            kept["broker"].as_str()?,
            kept["macToken"].as_str()?,
        );
        let _ = call(broker, "DELETE", &at(id), token, None)?;
    }
    let broker = crate::sources::fetch::broker();
    let secret = crate::phone::protocol::seal::new_secret()?;
    let (private_key, public_key) = crate::phone::protocol::seal::new_key_pair()?;
    let body = crate::shared::formats::js_json::compact(
        &json!({"joinHash": crate::phone::protocol::seal::hash_of(&secret)}),
    );
    let created = match call(&broker, "POST", "/pairings", "", Some(&body))? {
        Err(e) => return Some(fail(json, "internal", &broker_error(&e, &broker))),
        Ok(created) => created,
    };
    // The broker's answer is taken as it is: an absent field is left out of the kept JSON and the
    // answer, and reads `undefined` in the link and the text.
    if created.is_null() {
        let message = "Cannot read properties of null (reading 'pairingId')";
        return Some(fail(json, "internal", message));
    }
    let field = |k: &str| created.as_object().and_then(|o| o.get(k)).cloned();
    let (id, token, expires) = (field("pairingId"), field("macToken"), field("expiresAt"));
    let mut pairing = Map::new();
    let mut put = |k: &str, v: Option<Value>| {
        if let Some(v) = v {
            pairing.insert(k.to_owned(), v);
        }
    };
    put("broker", Some(json!(broker)));
    put("pairingId", id.clone());
    put("macToken", token);
    put("privateKey", Some(json!(private_key)));
    put("publicKey", Some(json!(public_key)));
    put("createdAt", Some(json!(crate::shared::state::now_iso())));
    put("expiresAt", expires.clone());
    put("secret", Some(json!(secret)));
    put("sentSeq", Some(json!(0)));
    put("takenSeq", Some(json!(0)));
    let pairing = Value::Object(pairing);
    let kept = crate::shared::formats::js_json::compact(&pairing);
    if let Err(message) = crate::shared::keychain::set(&service(&profile), "pairing", &kept)? {
        return Some(fail(json, "internal", &message));
    }
    let (program, args) = match crate::shared::system::here() {
        System::Mac => ("/usr/sbin/scutil", &["--get", "ComputerName"][..]),
        System::Linux => ("/usr/bin/uname", &["-n"][..]),
    };
    let computer = crate::shared::process::run(program, args, 3)
        .filter(|ran| ran.ok)
        .map(|ran| ran.stdout.trim().to_owned())
        .filter(|name| !name.is_empty());
    let name = mac_name(computer.as_deref(), &profile);
    let id_text = js_text(id.as_ref())?;
    let qr = pairing_link(&broker, &id_text, &secret, &public_key, &name);
    let (svg, text) = crate::phone::qr::link_qr(&qr)?;
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "phone",
        summary: "Started pairing a phone".into(),
        inputs: json!({}),
        outputs: id
            .clone()
            .map_or_else(|| json!({}), |id| json!({"phone": id})),
        ..Default::default()
    };
    let recorded = crate::receipts::write::record(call_, action)?;
    let unattended = crate::shared::launch_agent::unattended();
    let recorded = crate::receipts::write::also(recorded, unattended);
    let mut data = Map::new();
    if let Some(id) = id {
        data.insert("pairingId".into(), id);
    }
    data.insert("qr".into(), json!(qr));
    if let Some(expires) = &expires {
        data.insert("expiresAt".into(), expires.clone());
    }
    data.insert("svg".into(), json!(svg));
    let until = js_text(expires.as_ref())?;
    let text = format!(
        "{text}\nScan it with the Mesa app on your phone before {until}, then run mesa phone status."
    );
    let data = Value::Object(data);
    Some(crate::receipts::write::recorded(
        json, data, &text, recorded,
    ))
}

/// `phone serve` with no confirmed pairing: `servePhone` ends before the lock. A paired one
/// holds the broker's socket and answers the phone's calls (phone/serve/mod.rs).
pub fn serve(call_: &Call) -> Option<ExitCode> {
    let json = call_.json;
    let profile = crate::profile::context::name(call_)?;
    if let Err(code) = crate::profile::config::open(call_)? {
        return Some(code);
    }
    match crate::profile::keyed::pairing(&profile)? {
        Err(message) => Some(fail(json, "internal", &message)),
        Ok(Some(kept))
            if kept
                .get("phoneKey")
                .is_some_and(crate::shared::formats::js_json::truthy) =>
        {
            let served = crate::phone::serve::serve(call_, &profile, &kept);
            served.or_else(|| {
                Some(fail(
                    json,
                    "internal",
                    "the phone pairing or profile could not be read",
                ))
            })
        }
        Ok(_) => Some(say_data(
            json,
            &json!({"ended": "not-paired"}),
            "not paired; mesa phone pair first",
        )),
    }
}

/// `phone status` for a kept pairing.
pub fn status(call_: &Call, profile: &str, pairing: &Value) -> Option<ExitCode> {
    let json = call_.json;
    let id = pairing["pairingId"].as_str()?;
    let broker = pairing["broker"].as_str()?;
    let agent = Agent::phone(call_)?;
    let me = crate::shared::self_path::me();
    let paired = pairing
        .get("phoneKey")
        .is_some_and(crate::shared::formats::js_json::truthy);
    let not_paired = || Some(say_data(json, &json!({"paired": false}), "not paired"));
    // Its listener is not started again.
    if let Err(refused) = allowed(broker) {
        if !paired {
            return Some(refused.answer(json));
        }
        let mut data = json!({"paired": true, "pairingId": id, "refused": refused.message});
        if let Some(since) = pairing.get("pairedAt") {
            data["since"] = since.clone();
        }
        let text = format!("paired {id}, but nothing reaches it: {}", refused.message);
        return Some(say_data(json, &data, &text));
    }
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
    if !crate::shared::formats::js_json::truthy(&state) {
        return not_paired();
    }
    let unreachable = state == "unreachable";
    let field = |k: &str| state.as_object().and_then(|o| o.get(k));
    let answer = |mut data: Value, listener: Value| {
        data.as_object_mut()?.extend(listener.as_object()?.clone());
        let mut text = format!("paired {id} since {}", js_text(data.get("since"))?);
        if data
            .get("phoneLastSeen")
            .is_some_and(crate::shared::formats::js_json::truthy)
        {
            text += &format!(", phone last seen {}", js_text(data.get("phoneLastSeen"))?);
        }
        if data
            .get("listenerOutdated")
            .is_some_and(crate::shared::formats::js_json::truthy)
        {
            text += &format!(
                "; the listener still runs {}",
                js_text(data.get("listenerVersion"))?
            );
        }
        Some(say_data(json, &data, &text))
    };
    if paired {
        let mut data = json!({"paired": true, "pairingId": id});
        if pairing
            .get("pairedAt")
            .is_some_and(crate::shared::formats::js_json::truthy)
        {
            data["since"] = pairing["pairedAt"].clone();
        }
        if !unreachable && field("phoneSeenAt").is_some_and(crate::shared::formats::js_json::truthy)
        {
            data["phoneLastSeen"] = field("phoneSeenAt")?.clone();
        }
        return answer(data, agent.ensure(me.as_deref())?);
    }
    if unreachable {
        return not_paired();
    }
    if field("phoneKey").is_some_and(crate::shared::formats::js_json::truthy)
        && field("joinedAt").is_some_and(crate::shared::formats::js_json::truthy)
    {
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
    if let Err(message) = crate::shared::keychain::delete(&service(profile), "pairing")? {
        return Some(fail(json, "internal", &message));
    }
    let _ = agent.uninstall();
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "phone",
        summary: "Unpaired the phone".into(),
        project: None,
        inputs: json!({}),
        outputs: json!({"phone": id}),
        ..Default::default()
    };
    let kept = crate::receipts::write::record(call_, action)?;
    let data = json!({"unpaired": true, "pairingId": id, "brokerRemoved": removed});
    let text = if removed {
        format!("unpaired {id}")
    } else {
        format!("unpaired {id} here; the broker could not be reached, so it lapses there")
    };
    Some(crate::receipts::write::recorded(json, data, &text, kept))
}

#[cfg(test)]
mod tests {
    use super::plain_url;

    #[test]
    fn plain_urls_keep_as_url_writes_them() {
        assert!(plain_url("https://broker.example.dev/pairings/P1"));
        assert!(plain_url("http://127.0.0.1:4100/pairings/P1"));
        assert!(!plain_url("http://127.000.0.1:4100/pairings/P1"));
        assert!(!plain_url("http://127.1:4100/pairings/P1"));
        assert!(!plain_url("http://127.0.0.1:80/pairings/P1"));
    }
}
