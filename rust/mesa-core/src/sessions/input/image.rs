//! `mesa image preview` (sessions/input/images.ts `previewSessionImage`): a PNG, JPEG or WebP of
//! at most 5 MiB, never through a symlink, checked for a live session that takes one, with its type,
//! revision and data URL; `image send` checks it again (`sessionImagePrompt`) and gives it through
//! the guarded send (sessions/input/send.rs): its path as text to Claude Code, which reads it, and the
//! image itself to a Structured Codex or Antigravity.

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use serde_json::json;
use sha2::{Digest, Sha256};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data, usage_error};

pub(super) fn revision(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let send = call.name == "image send";
    // sessionImagePrompt checks the profile before it reads the record.
    // --profile and --revision are required flags of image send, which the prelude checks.
    if send
        && call.values.value("profile").unwrap_or_default()
            != crate::profile::context::current(call)
    {
        let message = "the selected image belongs to another Mesa profile";
        return Some(usage_error(json, message));
    }
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let sessions = crate::profile::context::path_of(call, "sessions");
    let file = Path::new(&sessions).join(format!("{id}.json"));
    // lookups::session answered for a session with no record, so one that is not found here
    // does not read: what core's read of it throws.
    let Some(session) = crate::sessions::record::store::find(Path::new(&sessions), id)
        .and_then(Result::ok)
        .flatten()
    else {
        return Some(crate::profile::fresh::unread(&file).answer(json));
    };
    let text = |k: &str| session.get(k).and_then(|v| v.as_str());
    let agent = text("agent").unwrap_or_default();
    let live = ["claude", "codex", "antigravity"].contains(&agent)
        && text("kind") == Some("interactive")
        && !session.contains_key("endedAt");
    if !live {
        return Some(usage_error(
            json,
            "image delivery requires a live agent session",
        ));
    }
    let hosted = agent != "claude";
    if hosted && text("view") != Some("structured") {
        let label = crate::agents::command::label(agent);
        let message = format!(
            "{label} takes an image in Chat only; mesa sessions view {id} structured first"
        );
        return Some(usage_error(json, &message));
    }
    let given = call.arg("path");
    // A cwd that is gone leaves a relative path as given, which then does not read.
    let path = crate::sessions::record::opened::absolute(given).unwrap_or_else(|| given.to_owned());
    let (bytes, mime) = match read_image(&path) {
        Ok(read) => read,
        Err(failure) => return Some(failure.answer(json)),
    };
    let name = Path::new(&path)
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let revision = revision(&bytes);
    if send {
        if call.values.value("revision").unwrap_or_default() != revision {
            let message = "the selected image changed; preview it again";
            return Some(fail(json, "locked", message));
        }
        let note = crate::shared::formats::schema::js_trim(call.values.value("note").unwrap_or(""));
        if hosted {
            let prompt = if note.is_empty() {
                "Look at this image."
            } else {
                note
            };
            return crate::sessions::input::send::deliver(call, id, prompt, &[path], true);
        }
        let note = if note.is_empty() {
            String::new()
        } else {
            format!("{note}\n\n")
        };
        let prompt = format!("{note}Read this image as visual input: {}", json!(path));
        return crate::sessions::input::send::deliver(call, id, &prompt, &[], true);
    }
    let data_url = format!(
        "data:{mime};base64,{}",
        crate::shared::formats::base64url::standard(&bytes)
    );
    let data = json!({
        "profile": crate::profile::context::current(call),
        "session": id,
        "path": path,
        "name": name,
        "mime": mime,
        "bytes": bytes.len(),
        "revision": revision,
        "dataUrl": data_url,
    });
    let text = format!("{name}: {mime}, {} bytes", bytes.len());
    Some(say_data(json, &data, &text))
}

/// `readImage`: the bytes and their type, or core's refusal (an error it rethrows in Node's words).
pub(crate) fn read_image(path: &str) -> Result<(Vec<u8>, &'static str), Failure> {
    let usage = |message: &str| Failure::new("usage", message);
    // O_NOFOLLOW refuses a link as the last part of the path.
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(usage("image must not be a symlink"));
        }
        Ok(_) => {}
        Err(e) => return Err(refused(&e, "lstat", path)),
    }
    let mut file = std::fs::File::open(path).map_err(|e| refused(&e, "open", path))?;
    let meta = file.metadata().map_err(|e| refused(&e, "fstat", path))?;
    if !meta.is_file() {
        return Err(usage("image must be a regular file"));
    }
    let over = || usage("image exceeds the 5 MiB limit");
    if meta.len() > MAX_IMAGE_BYTES {
        return Err(over());
    }
    let mut bytes = Vec::new();
    file.by_ref()
        .take(MAX_IMAGE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| refused(&e, "read", path))?;
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err(over());
    }
    let mime = mime(&bytes).ok_or_else(|| usage("choose a PNG, JPEG, or WebP image"))?;
    Ok((bytes, mime))
}

/// The type of the image `bytes` are; none when they are no PNG, JPEG or WebP.
pub(super) fn mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
        Some("image/png")
    } else if bytes.starts_with(&[255, 216, 255]) {
        Some("image/jpeg")
    } else if bytes.get(..4) == Some(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

/// readImage's catch: a missing or unreadable image in its words, anything else rethrown.
fn refused(e: &std::io::Error, syscall: &str, path: &str) -> Failure {
    match e.kind() {
        std::io::ErrorKind::NotFound => {
            Failure::new("not_found", "selected image no longer exists")
        }
        std::io::ErrorKind::PermissionDenied => {
            Failure::new("usage", "selected image cannot be read")
        }
        _ => Failure::internal(crate::shared::state::node_error(e, syscall, path)),
    }
}
