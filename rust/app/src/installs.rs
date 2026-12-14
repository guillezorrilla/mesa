//! installs/service.ts `installsService`: `mesa installs` and `installs on|off`, the anonymous
//! install count's record in ~/.mesa/install.json. The front door's original is not the app's
//! single executable (`ctx.release` unset), so off never asks the broker to erase.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, say_data, usage_error};

/// `read`: the record as InstallSchema parses it (unknown keys dropped), or none.
fn read(file: &Path) -> Option<Map<String, Value>> {
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let found = crate::js_json::parse(&text)??;
    let found = found.as_object()?;
    let id = found
        .get("id")?
        .as_str()
        .filter(|id| crate::schema::uuid(id))?;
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
    crate::js_json::stringify(&Value::Object(install.clone()), "  ") + "\n"
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(answered(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn answered(call: &Call) -> Result<ExitCode, Failure> {
    let json = call.json;
    // node's homedir(): HOME, else the account's home.
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .or_else(|| std::env::home_dir().map(Into::into))
        .unwrap_or_default();
    let dir = Path::new(&home).join(".mesa");
    let file = dir.join("install.json");
    let found = read(&file);
    let Some(state) = call.one("state") else {
        let data = json!({
            "id": found.as_ref().map(|f| f["id"].clone()),
            "enabled": found.as_ref().is_none_or(|f| f["enabled"] == true),
            "lastSentAt": found.as_ref().and_then(|f| f.get("sent")).map(|s| s["at"].clone()),
        });
        let text = match (data["enabled"] == true, data["id"].as_str()) {
            (true, Some(id)) => format!(
                "The anonymous install count is on (ID {id}). Turn it off with: mesa installs off"
            ),
            (true, None) => {
                "The anonymous install count is on. Turn it off with: mesa installs off".into()
            }
            (false, _) => "The anonymous install count is off.".into(),
        };
        return Ok(say_data(json, &data, &text));
    };
    if state != "on" && state != "off" {
        return Ok(usage_error(json, "state must be on or off"));
    }
    let enabled = state == "on";
    // `ensure`: the record, made with a new ID the first time; a racer's is kept.
    let install = match found {
        Some(found) => found,
        None => {
            let shown = dir.display().to_string();
            std::fs::create_dir_all(&dir)
                .map_err(|e| Failure::internal(crate::state::node_error(&e, "mkdir", &shown)))?;
            let id = crate::state::uuid()
                .ok_or_else(|| Failure::internal("randomUUID: no random bytes to read"))?;
            let mut made = Map::new();
            made.insert("id".into(), json!(id));
            made.insert("enabled".into(), json!(enabled));
            let created = crate::state::create_atomic(&file, text(&made).as_bytes(), 0o666);
            let shown = file.display().to_string();
            if created.ok_or_else(|| Failure::internal(format!("{shown}: could not be written")))? {
                made
            } else {
                read(&file).unwrap_or(made)
            }
        }
    };
    let mut next = install.clone();
    next.insert("enabled".into(), json!(enabled));
    if !enabled {
        next.shift_remove("sent");
    }
    crate::state::written(&file, text(&next).as_bytes(), 0o666)?;
    let last = if enabled {
        install.get("sent").map_or(Value::Null, |s| s["at"].clone())
    } else {
        Value::Null
    };
    let data = json!({"id": install["id"], "enabled": enabled, "lastSentAt": last});
    let text = if enabled {
        "The anonymous install count is on."
    } else {
        "The anonymous install count is off."
    };
    Ok(say_data(json, &data, text))
}
