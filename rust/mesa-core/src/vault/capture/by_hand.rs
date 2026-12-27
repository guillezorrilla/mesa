//! `mesa vault capture <id>` (vault/capture/by-hand.ts `captureByHand`): an interactive
//! session's capture now, live or ended: claimed (vault/capture/claim.rs), one vault-capture run over its
//! messages since its last capture, waited for (sessions/run/skill.rs), landed as any capture run is
//! (vault/capture/land.rs), then the notes it saved, or why none; exit 1 when it failed.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::args::Parsed;
use crate::cli::dispatch::{Bound, Call};
use crate::cli::output::{say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let dir = crate::profile::context::path_of(call, "sessions");
    let about = match crate::sessions::record::store::record(Path::new(&dir), id) {
        Ok(about) => about,
        Err(failure) => return Some(failure.answer(json)),
    };
    let kind = about["kind"].as_str().unwrap_or_default();
    if kind != "interactive" {
        let message = format!("session {id} is a {kind}: only an agent's conversation is captured");
        return Some(usage_error(json, &message));
    }
    // ConfigSchema requires the vault.
    let vault = config["vault"].as_str().unwrap_or_default();
    if let Err(code) = crate::vault::daily::require_log(json, Path::new(vault))? {
        return Some(code);
    }
    crate::vault::capture::land::ready(vault)?;
    let home = std::env::home_dir().unwrap_or_default();
    let home = home.to_string_lossy();
    let secrets = crate::decisions::guardrail::secrets(Some(&config))?;
    let (claimed, input) =
        match crate::vault::capture::claim::claim(Path::new(&dir), &home, &secrets, &about, 1)? {
            Ok(claim) => claim,
            Err(refused) => return Some(usage_error(json, &refused)),
        };
    let claimed_at = claimed
        .get("capture")
        .map(|c| c["at"].clone())
        .unwrap_or_default();
    // runSkill(VAULT_CAPTURE, { session: id, input, yes: true }), as `mesa run` builds its call.
    let run_call = Call {
        name: "run".into(),
        args: vec![
            ("skill".into(), Bound::One("vault-capture".into())),
            ("args".into(), Bound::Rest(Vec::new())),
        ],
        values: Parsed::of(vec![
            ("session".into(), Some(id.into())),
            ("yes".into(), None),
        ]),
        json,
    };
    let unclaimed = |r: &Map<String, Value>| {
        let c = r.get("capture").unwrap_or(&Value::Null);
        c["state"] == "running" && c.get("run").is_none() && c["at"] == claimed_at
    };
    let run = crate::sessions::run::skill::RunInput {
        skill: "vault-capture",
        project: None,
        session: Some(id),
        agent: about["agent"].as_str(),
        args: &[],
        input: Some(input.text),
        code: None,
        model: None,
        flags: true,
        detached: false,
        yes: false,
        automation: None,
    };
    let waited = crate::sessions::run::skill::run_text(&run_call, config.clone(), &run, &|id| {
        super::claim::bind(Path::new(&dir), &claimed, id)
    });
    let data = match waited {
        Some(Ok(done)) => done,
        Some(Err(failure)) => {
            let code = failure.answer(call.json);
            // A run that never started leaves the claim with no run: release it, saying why.
            if let Some(now) = crate::sessions::record::store::get(Path::new(&dir), id)
                && unclaimed(&now)
                && let Some((code, message)) = crate::cli::output::last_failure()
            {
                crate::vault::capture::land::failed(
                    &dir,
                    &config,
                    &crate::profile::context::current(call),
                    &claimed,
                    &code,
                    &message,
                );
            }
            return Some(code);
        }
        None => {
            // Nothing started: the claim goes back as it was, for the original to take.
            let before = about.get("capture").cloned();
            crate::sessions::record::store::edit(Path::new(&dir), id, |r| {
                if unclaimed(r) {
                    match &before {
                        Some(c) => r.insert("capture".into(), c.clone()),
                        None => r.remove("capture"),
                    };
                }
                true
            });
            return None;
        }
    };
    let run = data["session"].as_str().unwrap_or_default().to_string();
    let capture = match crate::sessions::record::store::record(Path::new(&dir), id) {
        Ok(now) => now.get("capture").cloned().unwrap_or(Value::Null),
        Err(failure) => return Some(failure.answer(json)),
    };
    let mine = (capture["run"] == run.as_str()).then_some(&capture);
    let ok = mine.is_some_and(|c| c["state"] == "done");
    let reason = (!ok).then(|| {
        mine.and_then(|c| c["reason"].as_str())
            .or(data.get("reason").and_then(Value::as_str))
            .unwrap_or("the capture did not land")
            .to_string()
    });
    let notes = mine.map_or(json!([]), |c| c.get("notes").cloned().unwrap_or(json!([])));
    let mut out = Map::new();
    out.insert("session".into(), json!(id));
    out.insert("run".into(), json!(run));
    out.insert("ok".into(), json!(ok));
    out.insert("notes".into(), notes.clone());
    if let Some(r) = &reason {
        out.insert("reason".into(), json!(r));
    }
    out.insert(
        "receipt".into(),
        data.get("receipt").cloned().unwrap_or(Value::Null),
    );
    let saved: Vec<String> = notes
        .as_array()
        .into_iter()
        .flatten()
        .map(|n| format!("saved {}", n.as_str().unwrap_or_default()))
        .collect();
    let mut text = match &reason {
        Some(r) => format!("capture failed ({r}): run {run}"),
        None if saved.is_empty() => format!("nothing to save: run {run}"),
        None => saved.join("\n"),
    };
    if let Some(w) = data.get("warning") {
        out.insert("warning".into(), w.clone());
        text = format!("{text}\nwarning: {}", w.as_str().unwrap_or_default());
    }
    let code = say_data(json, &Value::Object(out), &text);
    Some(if ok { code } else { ExitCode::from(1) })
}
