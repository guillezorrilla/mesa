//! Prepare one complete photo turn before handing it to the guarded send.
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::cli::dispatch::Call;
use crate::sessions::input::{image, send};
use crate::shared::{formats, state};

/// Claude reads quoted file paths, as in mesa image send. A Terminal agent also
/// receives text only. Chat can give Codex and Antigravity the images themselves.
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
    if !super::supports_photos(row) {
        return Err("Photos require a live Claude Code, Codex or Antigravity session.".into());
    }
    let root = crate::profile::context::path(call, "root").ok_or("no profile")?;
    let dir = format!("{root}/phone-images");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|_| "Could not create the phone photos folder.")?;
    let mut paths = vec![save(&dir, first)?];
    for extra in asked["extraImages"].as_array().into_iter().flatten() {
        paths.push(save(&dir, extra.as_str().ok_or("invalid photo")?)?);
    }
    let mut text = formats::schema::js_trim(note).to_owned();
    if row["view"] == "structured" && row["agent"] != "claude" {
        if text.is_empty() {
            text = "Look at the attached images.".into();
        }
        return Ok((text, paths));
    }
    for path in paths {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(&format!("Read this image as visual input: {}", json!(path)));
    }
    Ok((text, vec![]))
}

/// Only the listener names the file. Recheck the bytes with the desktop image reader.
fn save(dir: &str, encoded: &str) -> Result<String, String> {
    let bytes = formats::base64url::node_decode(encoded);
    let revision = format!("{:x}", Sha256::digest(&bytes));
    let path = format!("{dir}/{}.jpg", &revision[..16]);
    state::written(Path::new(&path), &bytes, 0o600).map_err(|e| e.message)?;
    if image::read_image(&path).map_err(|e| e.message)?.0 != bytes {
        return Err("The photo changed. Attach it again.".into());
    }
    Ok(path)
}

/// Keep phone receipts and the send gate. A send ID also prevents a concurrent
/// switch to Terminal from silently dropping the attachments.
pub(super) fn send(
    call: &Call,
    id: &str,
    text: &str,
    yes: bool,
    images: &[String],
) -> Result<Value, Value> {
    let mut call = call.clone();
    call.values = call.values.with("via", "phone");
    let send_id =
        state::uuid().ok_or_else(|| json!({"message":"Cannot identify this photo reply"}))?;
    let flags = send::Flags {
        no_from: true,
        yes,
        images,
        send_id: Some(&send_id),
        ..Default::default()
    };
    match send::sent_with(&call, id, text, None, flags) {
        Some(Ok(done)) => Ok(Value::Object(done.result)),
        Some(Err(send::Refused::Failed(e))) => {
            Err(json!({"code":e.code,"message":e.message,"details":e.details}))
        }
        None => Err(json!({"message":"Cannot confirm photo delivery"})),
    }
}
