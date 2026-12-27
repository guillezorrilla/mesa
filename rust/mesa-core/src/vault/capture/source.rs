//! Reopen a captured conversation locally. The session keeps hashes and the
//! message boundary, never a second copy of the conversation.
use crate::{
    cli::dispatch::Call,
    profile::context,
    sessions::record::{privacy, store},
    shared::hash::sha256,
    vault::{
        reading::{note, search},
        save,
    },
};
use serde_json::{Map, Value, json};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

type Record = Map<String, Value>;

pub(super) fn remember(vault: &Path, session: &mut Record, claim: &Value, done: &Record) {
    let (Some(notes), Some(digest), Some(size)) = (
        done.get("notes").and_then(Value::as_array),
        claim["spanHash"].as_str(),
        claim["spanSize"].as_u64(),
    ) else {
        return;
    };
    for path in notes.iter().filter_map(Value::as_str) {
        if save::scope(&vault.to_string_lossy(), path) != Some(Ok(true)) {
            continue;
        }
        let Ok(bytes) = fs::read(vault.join(path)) else {
            continue;
        };
        let mut proof = json!({"version":sha256(&bytes),"digest":digest,"size":size});
        for (key, field) in [("through", "after"), ("throughCount", "skip")] {
            if let Some(v) = claim.get(key) {
                proof[field] = v.clone();
            }
        }
        let sources = session.entry("captureSources").or_insert_with(|| json!({}));
        sources[sha256(path.as_bytes())] = proof;
    }
}

struct Capture {
    record: Value,
    proof: Value,
    body: String,
}

fn verified(call: &Call, vault: &str, path: &str) -> Option<Capture> {
    if context::agent().is_some() || !path.starts_with("wiki/") {
        return None;
    }
    if save::scope(vault, path) != Some(Ok(true))
        || !crate::vault::reading::list::exact_path(vault, path)
    {
        return None;
    }
    let file = fs::read_to_string(Path::new(vault).join(path)).ok()?;
    let (fields, body) = note::note(&file)?;
    let id = fields["session"].as_str()?;
    let dir = context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let record = store::find(dir, id)?.ok()??;
    let about = Value::Object(record);
    let proof = &about["captureSources"][sha256(path.as_bytes())];
    if fields["source"] != "mesa"
        || about["kind"] != "interactive"
        || fields["project"] != about["project"]
        || proof["version"] != sha256(file.as_bytes())
        || about.get("fromShare").is_some()
        || about.get("bot").is_some()
        || about["permissionMode"] == crate::agents::permission_modes::SHARED
        || privacy::protected(dir, id)
        || fields
            .get(crate::vault::reading::decision::LESSON_SOURCE)
            .is_some()
        || crate::vault::tidy::supersede::replaced_by(vault, &fields).is_some()
    {
        return None;
    }
    Some(Capture {
        proof: proof.clone(),
        record: about,
        body: body.to_owned(),
    })
}

// Offer lookup only for unchanged local captures. Transcript access waits for an explicit request.
pub(crate) fn version(call: &Call, vault: &str, read: &Record) -> Option<Value> {
    if read.get("frontmatter")?.get("source")? != "mesa"
        || read["frontmatter"].get("session").is_none()
    {
        return None;
    }
    let capture = verified(call, vault, read["path"].as_str()?)?;
    (read["body"] == capture.body).then(|| capture.proof["version"].clone())
}

pub(crate) fn open(call: &Call, config: &Value, path: &str) -> Option<Value> {
    let Capture {
        record: about,
        proof,
        body,
    } = verified(call, config["vault"].as_str()?, path)?;
    let dir = context::path_of(call, "sessions");
    let home = context::home();
    if super::from_slack::asked_before(
        Path::new(&dir),
        &home,
        about.as_object()?,
        Some(Instant::now() + Duration::from_secs(3)),
        &mut Default::default(),
    )? {
        return None;
    }
    let secrets = crate::decisions::guardrail::secrets(Some(config))?;
    let input = super::input::input(
        &home,
        &secrets,
        &about,
        proof["after"].as_str(),
        proof["skip"].as_u64(),
        Some(proof["size"].as_u64()? as usize),
    )??;
    if proof["digest"] != input.digest || proof["size"] != input.size {
        return None;
    }
    let content = body.split("\n\nProject: [[projects/").next()?;
    let mut words = search::content_words(&crate::vault::map::clip(content, 1000));
    words.retain(|w| !matches!(w.as_str(), "user" | "assistant" | "rationale"));
    let excerpt = search::passage(&input.conversation, "", &words)?;
    if excerpt.shared.is_empty() {
        return None;
    }
    Some(
        json!({"session":about["id"],"version":proof["version"],"through":input.up_to,"excerpt":excerpt.text,"matched":excerpt.shared}),
    )
}
