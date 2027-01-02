//! Stage a paste under the profile. Recheck the session and image bytes at delivery.
use crate::cli::{dispatch::Call, output::Failure};
use crate::sessions::input::image::{mime, read_image, revision};
use crate::shared::{formats::base64url, state};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, PartialEq)]
pub(super) struct File {
    name: String,
    path: String,
    session: String,
    profile: String,
    revision: Option<String>,
}

const MOST_BYTES: usize = 5 * 1024 * 1024;

fn too_big() -> Failure {
    Failure::usage("Choose a file up to 5 MiB")
}

/// `data` kept for `id`, a session or an item, as a file called `name`: its path, hash and name.
fn stored<'a>(
    call: &Call,
    id: &str,
    name: Option<&'a str>,
    data: &[u8],
) -> Result<(PathBuf, String, &'a str), Failure> {
    if data.is_empty() || data.len() > MOST_BYTES {
        return Err(too_big());
    }
    let name = name
        .and_then(|s| Path::new(s).file_name()?.to_str())
        .filter(|s| s.len() <= 160 && !s.chars().any(char::is_control))
        .ok_or_else(|| Failure::usage("Invalid attachment name"))?;
    let hash = revision(data);
    let file = super::path(call, id).with_file_name(format!("{id}-{hash}-{name}"));
    super::folder(&file)?;
    state::written(&file, data, 0o600)?;
    Ok((file, hash, name))
}

/// The file at `path` kept for `id`, as what is pasted in its box is: `{name, path}` of the copy. One
/// pasted there already is that copy.
pub(crate) fn keep(call: &Call, id: &str, path: &str) -> Result<Value, Failure> {
    let given = Path::new(path);
    let unread = |e: std::io::Error| Failure::usage(format!("cannot read {path}: {e}"));
    let about = std::fs::metadata(given).map_err(unread)?;
    if !about.is_file() {
        return Err(Failure::usage(format!("{path} is no file")));
    }
    if about.len() > MOST_BYTES as u64 {
        return Err(too_big());
    }
    let data = std::fs::read(given).map_err(unread)?;
    let name = given.file_name().and_then(|name| name.to_str());
    let staged = format!("{id}-{}-", revision(&data));
    let pasted = given.parent() == super::path(call, id).parent();
    if let Some(name) = name
        .and_then(|n| n.strip_prefix(&staged))
        .filter(|_| pasted)
    {
        return Ok(json!({"name": name, "path": path}));
    }
    let (file, _, name) = stored(call, id, name, &data)?;
    Ok(json!({"name": name, "path": file}))
}

/// `text`, and where its reader finds the file at `path`: a line every agent can follow.
pub(crate) fn with_file(text: &mut String, path: &str) {
    if !text.is_empty() {
        text.push_str("\n\n");
    }
    text.push_str(&format!("Read this file: {}", json!(path)));
}

/// The bytes pasted in the box of `id`, a session or an item: `{name, data, image}`, `data` in base64.
pub(crate) fn stage(call: &Call, id: &str, input: &Value) -> Result<Value, Failure> {
    let data = input["data"]
        .as_str()
        .filter(|s| s.len() <= 7 * 1024 * 1024)
        .and_then(base64url::from_standard)
        .ok_or_else(too_big)?;
    // Before it is kept: a file sent before may have the same copy.
    let image = mime(&data).is_some();
    if input["image"] == true && !image {
        return Err(Failure::usage("Choose a PNG, JPEG or WebP image"));
    }
    let (file, hash, name) = stored(call, id, input["name"].as_str(), &data)?;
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
        with_file(&mut text, &file.path);
    }
    if text.is_empty() && !images.is_empty() {
        text = "Look at the attached images.".into();
    }
    Ok((text, images))
}
