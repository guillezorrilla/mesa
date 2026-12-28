//! One photo turn, retained in the phone queue until its host can take it.
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::cli::dispatch::Call;
use crate::sessions::input::{image, send};
use crate::shared::{formats, state};

/// Only the listener names files. Queue their revisions, never a caller's paths.
fn path(dir: &str, revision: &str) -> String {
    format!("{dir}/{}.jpg", &revision[..16])
}

fn folder(call: &Call) -> String {
    format!(
        "{}/phone-images",
        crate::profile::context::path_of(call, "root")
    )
}

/// Claude and Terminal agents read quoted local paths. Queue edits also use
/// this form because the phone takes the draft back as plain text.
pub(crate) fn quoted(call: &Call, note: &str, revisions: &[String]) -> String {
    let mut text = note.to_owned();
    let dir = folder(call);
    for revision in revisions {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(&format!(
            "Read this image as visual input: {}",
            json!(path(&dir, revision))
        ));
    }
    text
}

pub(super) fn prepare(
    call: &Call,
    row: &Value,
    asked: &Value,
) -> Result<(String, Vec<String>), String> {
    let note = asked["text"].as_str().unwrap_or_default();
    let Some(first) = asked["image"].as_str().filter(|s| !s.is_empty()) else {
        if !asked["extraImages"].is_null() {
            return Err("the first photo is missing".into());
        }
        return Ok((note.to_owned(), vec![]));
    };
    if !super::interactive_agent(row) {
        return Err("Photos require a live Claude Code, Codex or Antigravity session.".into());
    }
    let dir = folder(call);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|_| "Could not create the phone photos folder.")?;
    let mut revisions = vec![save(&dir, first)?];
    for extra in asked["extraImages"].as_array().into_iter().flatten() {
        revisions.push(save(&dir, extra.as_str().ok_or("invalid photo")?)?);
    }
    let note = formats::schema::js_trim(note);
    if row["view"] == "structured" {
        return Ok((note.to_owned(), revisions));
    }
    Ok((quoted(call, note, &revisions), vec![]))
}

fn save(dir: &str, encoded: &str) -> Result<String, String> {
    let bytes = formats::base64url::node_decode(encoded);
    let revision = format!("{:x}", Sha256::digest(&bytes));
    let file = path(dir, &revision);
    state::written(Path::new(&file), &bytes, 0o600).map_err(|e| e.message)?;
    verify(&file, &revision)?;
    Ok(revision)
}

fn verify(file: &str, revision: &str) -> Result<(), String> {
    let bytes = image::read_image(file).map_err(|e| e.message)?.0;
    if format!("{:x}", Sha256::digest(bytes)) != revision {
        return Err("The photo changed. Attach it again.".into());
    }
    Ok(())
}

/// Recheck bytes at handoff. The host checks for a new turn under its own
/// lock. A view switch also refuses the send instead of losing its images.
pub(crate) fn send(
    call: &Call,
    row: &Value,
    note: &str,
    yes: bool,
    revisions: &[String],
    send_id: &str,
) -> Result<Value, Value> {
    let id = row["id"].as_str().unwrap_or_default();
    let dir = folder(call);
    let mut paths = Vec::new();
    for revision in revisions {
        let file = path(&dir, revision);
        verify(&file, revision).map_err(|message| json!({"message":message}))?;
        paths.push(file);
    }
    let text = if row["agent"] == "claude" {
        paths.clear();
        quoted(call, note, revisions)
    } else if note.is_empty() {
        "Look at the attached images.".to_owned()
    } else {
        note.to_owned()
    };
    let mut call = call.clone();
    call.values = call.values.with("via", "phone");
    let flags = send::Flags {
        no_from: true,
        yes,
        images: &paths,
        send_id: Some(send_id),
        delivery: Some("next"),
        ..Default::default()
    };
    match send::sent_with(&call, id, &text, None, flags) {
        Some(Ok(done)) => Ok(Value::Object(done.result)),
        Some(Err(send::Refused::Failed(e)))
            if e.details
                .as_ref()
                .is_some_and(|d| d["safeNoSend"] == true && d["busy"] == true) =>
        {
            Err(json!({"busy":true}))
        }
        Some(Err(send::Refused::Failed(e))) => {
            Err(json!({"code":e.code,"message":e.message,"details":e.details}))
        }
        None => Err(json!({"message":"Cannot confirm photo delivery","unanswered":true})),
    }
}
