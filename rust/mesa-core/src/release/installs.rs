//! The anonymous install count (ADR-0026): one random ID per Mac in ~/.mesa/install.json, sent with
//! Mesa's version and channel at most once a day beside the update check, and `mesa installs`, the
//! switch that stops it and erases what the broker kept.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::profile::managed::rules;

/// How long a ping or an erase may take: the update check runs one beside its feed reads.
const TIMEOUT_S: u64 = 5;
const DAY_MS: i64 = 86_400_000;

fn record() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".mesa/install.json")
}

/// The record as InstallSchema parses it (unknown keys dropped), or none.
fn read(file: &Path) -> Option<Map<String, Value>> {
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let found = crate::shared::formats::js_json::parse(&text)??;
    let found = found.as_object()?;
    let id = found
        .get("id")?
        .as_str()
        .filter(|id| crate::shared::formats::schema::uuid(id))?;
    let enabled = found.get("enabled")?.as_bool()?;
    let mut out = Map::new();
    out.insert("id".into(), json!(id));
    out.insert("enabled".into(), json!(enabled));
    match found.get("sent") {
        None => {}
        Some(sent) => {
            let at = sent.get("at")?.as_str()?;
            let version = sent.get("version")?.as_str()?;
            out.insert("sent".into(), json!({"at": at, "version": version}));
        }
    }
    Some(out)
}

/// `JSON.stringify(install, null, 2)` and a newline.
fn text(install: &Map<String, Value>) -> String {
    crate::shared::formats::js_json::stringify(&Value::Object(install.clone()), "  ") + "\n"
}

/// Whether the count may be sent, with the record this Mac has: the one place that decides.
fn may_send(install: Option<&Map<String, Value>>) -> bool {
    crate::shared::assets::released()
        && std::env::var("MESA_NO_INSTALL_PING").as_deref() != Ok("1")
        && install.is_none_or(|i| i["enabled"] == true)
        && !rules::off("installs")
}

/// Whether this Mac's count is sent, for `mesa doctor`.
pub(crate) fn sends() -> bool {
    may_send(read(&record()).as_ref())
}

/// Never sent, or a day ago.
fn due(install: &Map<String, Value>, now: i64) -> bool {
    let at = install.get("sent").and_then(|sent| sent["at"].as_str());
    let at = at.and_then(crate::shared::formats::schema::iso_ms);
    at.is_none_or(|at| now - at >= DAY_MS)
}

/// One request to the broker's install routes: whether it took it (204).
fn ask(method: &str, path: &str, body: Option<&str>) -> bool {
    let url = format!("{}/installs{path}", crate::sources::fetch::broker());
    let content = [("content-type", "application/json")];
    let headers: &[(&str, &str)] = if body.is_some() { &content } else { &[] };
    crate::shared::net::http::request_within(method, &url, headers, body, Some(TIMEOUT_S))
        .is_some_and(|answer| answer.is_ok_and(|r| r.status == 204))
}

fn erase(install: &Map<String, Value>) -> bool {
    let id = install["id"].as_str().unwrap_or_default();
    ask("DELETE", &format!("/{id}"), None)
}

/// Sends the count when it may be sent and is due. A failure waits for the next update check.
pub fn ping(channel: &str) {
    let file = record();
    if !may_send(read(&file).as_ref()) || ensure(&file, true).is_err() {
        return;
    }
    // Read back: another mesa may have made it, turned off. One that does not read sends nothing.
    let Some(install) = read(&file) else {
        return;
    };
    let now = crate::shared::state::now_ms();
    if !may_send(Some(&install)) || !due(&install, now) {
        return;
    }
    let version = crate::cli::table::table().version.as_str();
    let body = json!({"id": install["id"], "version": version, "channel": channel});
    if ask(
        "POST",
        "",
        Some(&crate::shared::formats::js_json::compact(&body)),
    ) {
        crate::shared::state::locked(&file, || {
            if let Some(mut latest) = read(&file).filter(|i| i["enabled"] == true) {
                let at = crate::shared::state::iso(now);
                latest.insert("sent".into(), json!({"at": at, "version": version}));
                let _ = crate::shared::state::written(&file, text(&latest).as_bytes(), 0o666);
            }
        });
    }
    // Turned off while the ping was on its way: erase what it recorded, its answer lost or not.
    if read(&file).is_some_and(|i| i["enabled"] == false) {
        erase(&install);
    }
}

/// The record, or a new ID (`true`) when there is none or it does not read; a racer's is kept.
fn ensure(file: &Path, enabled: bool) -> Result<(Map<String, Value>, bool), Failure> {
    if let Some(found) = read(file) {
        return Ok((found, false));
    }
    let dir = file.parent().unwrap_or(file);
    std::fs::create_dir_all(dir).map_err(|e| {
        let shown = dir.display().to_string();
        Failure::internal(crate::shared::state::node_error(&e, "mkdir", &shown))
    })?;
    let id = crate::shared::state::uuid()
        .ok_or_else(|| Failure::internal("randomUUID: no random bytes to read"))?;
    let mut made = Map::new();
    made.insert("id".into(), json!(id));
    made.insert("enabled".into(), json!(enabled));
    let created = crate::shared::state::create_atomic(file, text(&made).as_bytes(), 0o666)
        .ok_or_else(|| Failure::internal(format!("{}: could not be written", file.display())))?;
    let racer = if created { None } else { read(file) };
    Ok(racer.map_or((made, true), |found| (found, false)))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(answered(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn answered(call: &Call) -> Result<ExitCode, Failure> {
    let json = call.json;
    match call.one("state") {
        None => Ok(status(json)),
        Some(state @ ("on" | "off")) => switch(json, state == "on"),
        Some(_) => Ok(usage_error(json, "state must be on or off")),
    }
}

fn status(json: bool) -> ExitCode {
    let found = read(&record());
    let data = json!({
        "id": found.as_ref().map(|f| f["id"].clone()),
        "enabled": found.as_ref().is_none_or(|f| f["enabled"] == true) && !rules::off("installs"),
        "lastSentAt": found.as_ref().and_then(|f| f.get("sent")).map(|s| s["at"].clone()),
    });
    let text = match (data["enabled"] == true, data["id"].as_str()) {
        (true, Some(id)) => {
            format!(
                "The anonymous install count is on (ID {id}). Turn it off with: mesa installs off"
            )
        }
        (true, None) => {
            "The anonymous install count is on. Turn it off with: mesa installs off".into()
        }
        (false, _) => "The anonymous install count is off.".into(),
    };
    say_data(json, &data, &text)
}

/// Turns the count on or off; off also asks the broker to erase this install, unless it is a
/// development build or the ID was made just now, so the broker never had it.
fn switch(json: bool, enabled: bool) -> Result<ExitCode, Failure> {
    if enabled {
        rules::on("installs")?;
    }
    let file = record();
    let (install, made) = ensure(&file, enabled)?;
    // Locked, so a ping that lands now cannot write the record back as it was.
    crate::shared::state::locked(&file, || {
        let mut next = read(&file).unwrap_or_else(|| install.clone());
        next.insert("enabled".into(), json!(enabled));
        if !enabled {
            next.shift_remove("sent");
        }
        crate::shared::state::written(&file, text(&next).as_bytes(), 0o666)
    })
    .unwrap_or_else(|| {
        let lock = file.with_extension("json.lock");
        Err(crate::shared::state::locked_by(
            "The install count",
            &lock,
            "installs",
        ))
    })?;
    let last = install.get("sent").filter(|_| enabled);
    let last = last.map_or(Value::Null, |s| s["at"].clone());
    let mut data = json!({"id": install["id"], "enabled": enabled, "lastSentAt": last});
    let mut text = "The anonymous install count is on.";
    if !enabled {
        text = "The anonymous install count is off.";
        if !made && crate::shared::assets::released() {
            let erased = erase(&install);
            data["erased"] = json!(erased);
            text = if erased {
                "The anonymous install count is off, and the broker erased this install."
            } else {
                "The anonymous install count is off. The erase didn't reach the broker; run mesa installs off again when online."
            };
        }
    }
    Ok(say_data(json, &data, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_once_a_day() {
        let sent = json!({"sent": {"at": "2026-10-14T12:00:00.000Z", "version": "1.0.0"}});
        let sent = sent.as_object().unwrap();
        let at = |text: &str| crate::shared::formats::schema::iso_ms(text).unwrap();
        assert!(due(&Map::new(), 0));
        assert!(!due(sent, at("2026-10-15T11:59:59.999Z")));
        assert!(due(sent, at("2026-10-15T12:00:00.000Z")));
    }
}
