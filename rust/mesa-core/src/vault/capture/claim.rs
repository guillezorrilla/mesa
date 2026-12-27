//! vault/capture/claim.ts `claimCapture`: a session's next Vault capture claimed on its record,
//! under its lock, before its run starts, so one session has one capture run in flight; the claim
//! keeps the mark its run reads past (`through`) and the one it leaves (`upTo`).

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::vault::capture::input::Input;

/// STALE_CLAIM_MS: a claim with no run this old may be claimed again.
const STALE_CLAIM_MS: i64 = 10 * 60 * 1000;

type Record = Map<String, Value>;

/// `captureInFlight`: a claim with a run, or one with none younger than STALE_CLAIM_MS;
/// `None` when its time does not read here.
fn in_flight(s: &Record, now: i64) -> Option<bool> {
    let c = &s.get("capture").cloned().unwrap_or(Value::Null);
    if c["state"] != "running" {
        return Some(false);
    }
    if c.get("run")
        .is_some_and(|r| r.as_str().is_some_and(|r| !r.is_empty()))
    {
        return Some(true);
    }
    Some(now - crate::shared::formats::schema::iso_ms(c["at"].as_str()?)? <= STALE_CLAIM_MS)
}

/// `captureMark`: its own last capture's mark, else that of the session it resumed, and on back.
fn mark(dir: &Path, s: &Record) -> Option<(Option<String>, Option<u64>)> {
    let mut seen: Vec<String> = Vec::new();
    let mut at = Some(s.clone());
    while let Some(r) = at {
        let id = r["id"].as_str()?.to_string();
        if seen.contains(&id) {
            break;
        }
        let c = r.get("capture").cloned().unwrap_or(Value::Null);
        if let Some(through) = c["through"].as_str() {
            return Some((Some(through.to_string()), c["throughCount"].as_u64()));
        }
        if c["state"] == "done" {
            return Some((Some(c["at"].as_str()?.to_string()), None));
        }
        seen.push(id);
        at = match r.get("resumedFrom").and_then(Value::as_str) {
            Some(from) => crate::sessions::record::store::find(dir, from)?.ok()?,
            None => None,
        };
    }
    Some((None, None))
}

/// `claimCapture` of `s` needing `min` newer messages: the claimed record and its run's input,
/// or why it was refused; `None` when this port is unsure (before anything is written).
pub fn claim(
    dir: &Path,
    home: &str,
    secrets: &[String],
    s: &Record,
    min: usize,
) -> Option<Result<(Record, Input), String>> {
    let id = s["id"].as_str()?;
    let running = format!("session {id}'s capture is running; wait for it to land");
    if in_flight(s, crate::shared::state::now_ms())? {
        return Some(Err(running));
    }
    if crate::vault::capture::from_slack::asked(dir, home, s)? {
        return Some(Err(format!(
            "session {id} was asked from Slack, and what is said there is never saved to the vault"
        )));
    }
    let (through, skip) = mark(dir, s)?;
    let input = crate::vault::capture::input::input(
        home,
        secrets,
        &Value::Object(s.clone()),
        through.as_deref(),
        skip,
        None,
    )?;
    let Some(input) = input else {
        return Some(Err(match &through {
            Some(t) => format!("session {id} has no message newer than its last capture ({t})"),
            None => format!(
                "session {id} has no conversation to capture: its agent's transcript is not on this machine"
            ),
        }));
    };
    if input.count < min {
        return Some(Err(format!(
            "session {id} has {} messages newer than its last capture, fewer than {min}",
            input.count
        )));
    }
    let before = s.get("capture").map(|c| c["at"].clone());
    let mut claimed = false;
    let mut unsure = false;
    let record = crate::sessions::record::store::edit(dir, id, |r| {
        let now = crate::shared::state::now_ms();
        let Some(flight) = in_flight(r, now) else {
            unsure = true;
            return true;
        };
        if flight || r.get("capture").map(|c| c["at"].clone()) != before {
            return true;
        }
        claimed = true;
        let mut capture = Map::new();
        capture.insert("at".into(), json!(crate::shared::state::iso(now)));
        capture.insert("state".into(), json!("running"));
        if let Some(t) = &through {
            capture.insert("through".into(), json!(t));
        }
        if let Some(n) = skip {
            capture.insert("throughCount".into(), json!(n));
        }
        capture.insert("spanHash".into(), json!(input.digest));
        capture.insert("spanSize".into(), json!(input.size));
        if let Some(u) = &input.up_to {
            capture.insert("upToCount".into(), json!(input.tied));
            capture.insert("upTo".into(), json!(u));
        }
        r.insert(
            "capture".into(),
            crate::vault::capture::land::ordered(&capture),
        );
        true
    })?;
    if unsure {
        return None;
    }
    Some(if claimed {
        Ok((record, input))
    } else {
        Err(running)
    })
}

/// Bind only the claim that supplied this run's stdin. A quick run may have landed already.
pub(super) fn bind(dir: &Path, claimed: &Record, run: &str) -> Option<()> {
    let id = claimed["id"].as_str()?;
    crate::sessions::record::store::edit(dir, id, |r| {
        if r.get("capture") == claimed.get("capture")
            && let Some(Value::Object(c)) = r.get_mut("capture")
        {
            c.insert("run".into(), json!(run));
            let bound = super::land::ordered(c);
            r.insert("capture".into(), bound);
        }
        true
    })?;
    Some(())
}
