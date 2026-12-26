//! Stage a paste under the profile. Recheck the session and image bytes at delivery.
use crate::cli::{dispatch::Call, output::Failure};
use crate::sessions::input::image::read_image;
use crate::shared::{formats::base64url, state};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Serialize, Deserialize)]
pub(super) struct File {
    name: String,
    path: String,
    session: String,
    profile: String,
    revision: Option<String>,
}

fn revision(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn stage(call: &Call, id: &str, input: &Value) -> Result<Value, Failure> {
    let data = input["data"]
        .as_str()
        .filter(|s| s.len() <= 7 * 1024 * 1024)
        .and_then(base64url::from_standard)
        .filter(|b| !b.is_empty() && b.len() <= 5 * 1024 * 1024)
        .ok_or_else(|| Failure::usage("Choose a file up to 5 MiB"))?;
    let name = input["name"]
        .as_str()
        .and_then(|s| Path::new(s).file_name()?.to_str())
        .filter(|s| s.len() <= 160 && !s.chars().any(char::is_control))
        .ok_or_else(|| Failure::usage("Invalid attachment name"))?;
    let hash = revision(&data);
    let file = super::path(call, id).with_file_name(format!("{id}-{hash}-{name}"));
    state::written(&file, &data, 0o600)?;
    let image = read_image(file.to_str().unwrap_or_default()).is_ok();
    if input["image"] == true && !image {
        let _ = std::fs::remove_file(file);
        return Err(Failure::usage("Choose a PNG, JPEG or WebP image"));
    }
    Ok(
        json!({"session":id,"profile":crate::profile::context::current(call),"name":name,"path":file,"revision":image.then_some(hash)}),
    )
}

pub(super) fn prepare(
    call: &Call,
    id: &str,
    agent: &str,
    entry: &super::Entry,
) -> Result<(String, Vec<String>), Failure> {
    let mut text = entry.text.clone();
    let mut images = Vec::new();
    for file in &entry.files {
        if file.session != id || file.profile != crate::profile::context::current(call) {
            return Err(Failure::usage(
                "Attachment belongs to another session or profile",
            ));
        }
        if let Some(expected) = &file.revision {
            if revision(&read_image(&file.path)?.0) != *expected {
                return Err(Failure::new(
                    "locked",
                    "The image changed. Attach it again.",
                ));
            }
            if agent != "claude" {
                images.push(file.path.clone());
                continue;
            }
        } else if !Path::new(&file.path).is_file() {
            return Err(Failure::usage("Attachment no longer exists"));
        }
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(&format!("Read this file: {}", json!(file.path)));
    }
    if text.is_empty() && !images.is_empty() {
        text = "Look at the attached images.".into();
    }
    Ok((text, images))
}
