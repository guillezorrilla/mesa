//! packages/core/src/phone/protocol/envelope.ts and chunk.ts: what a sealed box holds
//! (`phoneMessage`, checked as zod checks it), sealing one message as this side's `seq`th, opening
//! one from the other side, and a message over one box cut into parts and put back together.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::phone::protocol::rpc::{int_in, js_len};

/// `z.ipv4()`: four decimal octets, no leading zeros.
pub(crate) fn ipv4(text: &str) -> bool {
    let octets: Vec<&str> = text.split('.').collect();
    octets.len() == 4
        && octets.iter().all(|o| {
            !o.is_empty()
                && o.len() <= 3
                && o.bytes().all(|b| b.is_ascii_digit())
                && (o.len() == 1 || !o.starts_with('0'))
                && o.parse::<u16>().is_ok_and(|n| n <= 255)
        })
}

/// `phoneMessage.safeParse`: the message as zod gives it back (known fields only), or `None`.
pub fn message(raw: &Value) -> Option<Value> {
    let map = raw.as_object()?;
    let kind = map.get("kind")?.as_str()?;
    let text = |k: &str| map.get(k).filter(|v| v.is_string()).cloned();
    let mut out = Map::new();
    out.insert("kind".into(), Value::from(kind));
    match kind {
        "hello" => {
            out.insert("secret".into(), text("secret")?);
        }
        "text" => {
            let t = text("text")?;
            (js_len(t.as_str()?) <= 4000).then_some(())?;
            out.insert("text".into(), t);
        }
        "request" => {
            let id = text("id")?;
            (1..=64).contains(&js_len(id.as_str()?)).then_some(())?;
            out.insert("id".into(), id);
            out.insert(
                "call".into(),
                crate::phone::protocol::rpc::call(map.get("call")?)?,
            );
        }
        "response" => {
            out.insert("id".into(), text("id")?);
            if let Some(result) = map.get("result") {
                out.insert("result".into(), result.clone());
            }
            if let Some(error) = map.get("error") {
                out.insert("error".into(), error.is_string().then(|| error.clone())?);
            }
        }
        // shortcut: an update is checked only as far as its arrays, not each row's fields; the
        // Mac never acts on one, so only whether its seq is taken could differ. Check every
        // field (rpc.ts updateMessage) if a phone ever sends one.
        "update" => {
            for k in ["rows", "gone", "order"] {
                out.insert(k.into(), map.get(k).filter(|v| v.is_array())?.clone());
            }
            for k in ["gone", "order"] {
                out[k]
                    .as_array()?
                    .iter()
                    .all(Value::is_string)
                    .then_some(())?;
            }
            if let Some(watched) = map.get("watched") {
                out.insert(
                    "watched".into(),
                    watched.is_array().then(|| watched.clone())?,
                );
            }
        }
        "part" => {
            let id = text("id")?;
            (js_len(id.as_str()?) <= 64).then_some(())?;
            let n = map
                .get("n")
                .filter(|n| int_in(n, 0.0, 9_007_199_254_740_991.0))?;
            let of = map.get("of").filter(|n| int_in(n, 2.0, MAX_PARTS as f64))?;
            out.insert("id".into(), id);
            out.insert("n".into(), n.clone());
            out.insert("of".into(), of.clone());
            out.insert("data".into(), text("data")?);
        }
        "direct" => {
            for field in ["probe", "verifies"] {
                if let Some(value) = map.get(field) {
                    out.insert(field.into(), Value::Bool(value.as_bool()?));
                }
            }
            if let Some(proof) = map.get("proof") {
                (1..=128).contains(&js_len(proof.as_str()?)).then_some(())?;
                out.insert("proof".into(), proof.clone());
            }
            if let Some(port) = map.get("port") {
                int_in(port, 1.0, 65_535.0).then_some(())?;
                out.insert("port".into(), port.clone());
            }
            if let Some(hosts) = map.get("hosts") {
                let list = hosts.as_array()?;
                let fine = list.len() <= 8 && list.iter().all(|h| h.as_str().is_some_and(ipv4));
                fine.then_some(())?;
                out.insert("hosts".into(), hosts.clone());
            }
        }
        _ => return None,
    }
    Some(Value::Object(out))
}

/// What `openMessage` makes of a box.
pub enum Opened {
    Unreadable,
    Replayed,
    Message { seq: u64, message: Value },
}

/// `openMessage(keys, box, lastSeq)`.
pub fn open_message(key: &[u8; 32], pairing_id: &str, sealed: &str, last_seq: u64) -> Opened {
    let Some(text) = crate::phone::protocol::seal::open(key, pairing_id, sealed) else {
        return Opened::Unreadable;
    };
    // shortcut: a text JSON.parse and serde_json could read apart is taken as unreadable.
    let Some(Some(raw)) = crate::shared::formats::js_json::parse(&text) else {
        return Opened::Unreadable;
    };
    let seq = raw
        .get("seq")
        .filter(|s| int_in(s, 1.0, 9_007_199_254_740_991.0));
    let head = raw.get("v").and_then(Value::as_f64) == Some(1.0)
        && raw.get("at").is_some_and(Value::is_string);
    let (Some(seq), true, Some(message)) = (seq.and_then(Value::as_f64), head, message(&raw))
    else {
        return Opened::Unreadable;
    };
    let seq = seq as u64;
    if seq <= last_seq {
        return Opened::Replayed;
    }
    Opened::Message { seq, message }
}

/// `sealMessage`: `{v: 1, seq, at, ...message}` sealed with a random nonce.
pub fn seal_message(
    key: &[u8; 32],
    pairing_id: &str,
    seq: u64,
    at_ms: i64,
    message: &Value,
) -> Option<String> {
    let mut whole = Map::new();
    whole.insert("v".into(), json!(1));
    whole.insert("seq".into(), json!(seq));
    whole.insert("at".into(), json!(crate::shared::state::iso(at_ms)));
    for (k, v) in message.as_object()? {
        whole.insert(k.clone(), v.clone());
    }
    crate::phone::protocol::seal::seal(
        key,
        pairing_id,
        &crate::shared::formats::js_json::compact(&Value::Object(whole)),
    )
}

// --- chunk.ts ---

/// The most UTF-8 bytes a message's JSON may have and still seal into one box.
const BOX_BYTES: usize = 6000;
/// Bytes of payload per part.
const PART_BYTES: usize = 4096;
const MAX_PARTS: usize = 150;
/// How long a payload's parts may take to all come.
pub const PART_TIMEOUT_MS: i64 = 8000;

/// `fitsOneBox`.
pub fn fits_one_box(json: &str) -> bool {
    json.len() <= BOX_BYTES
}

/// `splitParts`: the parts that carry `json`, or the error it throws past MAX_PARTS.
pub fn split_parts(id: &str, json: &str) -> Result<Vec<Value>, String> {
    let bytes = json.as_bytes();
    let of = bytes.len().div_ceil(PART_BYTES);
    if of > MAX_PARTS {
        return Err(format!(
            "a phone message of {} bytes is over 600 KB",
            bytes.len()
        ));
    }
    Ok(bytes
        .chunks(PART_BYTES)
        .enumerate()
        .map(|(n, slice)| {
            json!({"kind": "part", "id": id, "n": n, "of": of,
                "data": crate::shared::formats::base64url::encode(slice)})
        })
        .collect())
}

struct Gathering {
    since: i64,
    of: usize,
    data: Vec<Option<Vec<u8>>>,
}

/// `partJoiner`: parts put back together, a payload still missing one dropped past the timeout.
#[derive(Default)]
pub struct Joiner {
    open: HashMap<String, Gathering>,
}

impl Joiner {
    /// `add`: the payload's text once its last part is in.
    pub fn add(&mut self, part: &Value, now: i64) -> Option<String> {
        let data = crate::shared::formats::base64url::decode(part["data"].as_str()?)?;
        let (n, of) = (part["n"].as_f64()? as usize, part["of"].as_f64()? as usize);
        if n >= of {
            return None;
        }
        let id = part["id"].as_str()?.to_owned();
        let entry = self.open.entry(id.clone()).or_insert_with(|| Gathering {
            since: now,
            of,
            data: vec![None; of],
        });
        if entry.of != of {
            return None;
        }
        entry.data[n] = Some(data);
        if entry.data.iter().any(Option::is_none) {
            return None;
        }
        let whole: Vec<u8> = self
            .open
            .remove(&id)?
            .data
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        // TextDecoder: invalid sequences replaced, a leading BOM dropped.
        let text = String::from_utf8_lossy(&whole);
        Some(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
    }

    /// `expire`: drops the payloads past the timeout.
    pub fn expire(&mut self, now: i64) {
        self.open
            .retain(|_, entry| now - entry.since <= PART_TIMEOUT_MS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_go_back_together_in_any_order() {
        let json = "x".repeat(9000);
        let parts = split_parts("r1", &json).unwrap();
        assert_eq!(parts.len(), 3);
        let mut joiner = Joiner::default();
        assert_eq!(joiner.add(&parts[2], 0), None);
        assert_eq!(joiner.add(&parts[0], 0), None);
        assert_eq!(joiner.add(&parts[1], 0).as_deref(), Some(json.as_str()));
        joiner.add(&parts[0], 0);
        joiner.expire(PART_TIMEOUT_MS + 1);
        assert_eq!(joiner.add(&parts[1], PART_TIMEOUT_MS + 1), None);
        assert!(split_parts("big", &"y".repeat(4096 * 150 + 1)).is_err());
    }

    #[test]
    fn messages_check_as_zod_checks_them() {
        assert!(message(&json!({"kind": "direct", "hosts": ["10.0.0.1"]})).is_some());
        assert!(message(&json!({"kind": "direct", "hosts": ["10.0.0.01"]})).is_none());
        assert!(message(&json!({"kind": "direct", "port": 0})).is_none());
        assert!(message(&json!({"kind": "direct", "proof": 1})).is_none());
        assert!(message(&json!({"kind": "direct", "proof": "x".repeat(129)})).is_none());
        assert!(
            message(&json!({"kind": "request", "id": "", "call": {"method": "sessions"}}))
                .is_none()
        );
        assert!(message(&json!({"kind": "response", "id": "a", "error": null})).is_none());
        assert!(
            message(&json!({"kind": "part", "id": "a", "n": 0, "of": 1, "data": ""})).is_none()
        );
    }
}
