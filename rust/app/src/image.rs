//! `mesa image preview` (sessions/input/images.ts `previewSessionImage`): a PNG, JPEG or WebP of
//! at most 5 MiB, never through a symlink, checked for a live Claude Code session, with its type,
//! revision and data URL; `image send` checks it again (`sessionImagePrompt`) and types its path
//! through the guarded send (send.rs).

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use serde_json::json;
use sha2::{Digest, Sha256};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};

const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    let send = call.name == "image send";
    // sessionImagePrompt checks the profile before it reads the record.
    if send && call.values.value("profile")? != crate::profile::name(call)? {
        let message = "the selected image belongs to another Mesa profile";
        return Some(usage_error(json, message));
    }
    if let Some(code) = crate::lookups::session(call, id) {
        return Some(code);
    }
    let sessions = crate::profile::path(call, "sessions")?;
    let session = crate::records::find(Path::new(&sessions), id)?.ok()??;
    let live = session.get("agent").and_then(|a| a.as_str()) == Some("claude")
        && session.get("kind").and_then(|k| k.as_str()) == Some("interactive")
        && !session.contains_key("endedAt");
    if !live {
        return Some(usage_error(
            json,
            "image delivery requires a live Claude Code session",
        ));
    }
    let path = crate::opened::absolute(call.one("path")?)?;
    let (bytes, mime) = match read_image(&path)? {
        Ok(read) => read,
        Err((code, message)) => return Some(fail(json, code, message)),
    };
    let name = Path::new(&path)
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let revision: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if send {
        if call.values.value("revision")? != revision {
            let message = "the selected image changed; preview it again";
            return Some(fail(json, "locked", message));
        }
        let note = crate::schema::js_trim(call.values.value("note").unwrap_or(""));
        let note = if note.is_empty() {
            String::new()
        } else {
            format!("{note}\n\n")
        };
        let prompt = format!("{note}Read this image as visual input: {}", json!(path));
        return crate::send::deliver(call, id, &prompt, true);
    }
    let data_url = format!("data:{mime};base64,{}", crate::base64url::standard(&bytes));
    let data = json!({
        "profile": crate::profile::name(call)?,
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

/// Core's refusal: its code and words.
type Refusal = (&'static str, &'static str);

/// `readImage`: the bytes and their type, core's refusal, or `None` for an error it rethrows.
pub(crate) fn read_image(path: &str) -> Option<Result<(Vec<u8>, &'static str), Refusal>> {
    // O_NOFOLLOW refuses a link as the last part of the path.
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Some(Err(("usage", "image must not be a symlink")));
        }
        Ok(_) => {}
        Err(e) => return refused(&e),
    }
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) => return refused(&e),
    };
    let meta = file.metadata().ok()?;
    if !meta.is_file() {
        return Some(Err(("usage", "image must be a regular file")));
    }
    let over = Some(Err(("usage", "image exceeds the 5 MiB limit")));
    if meta.len() > MAX_IMAGE_BYTES {
        return over;
    }
    let mut bytes = Vec::new();
    file.by_ref()
        .take(MAX_IMAGE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return over;
    }
    let mime = if bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
        "image/png"
    } else if bytes.starts_with(&[255, 216, 255]) {
        "image/jpeg"
    } else if bytes.get(..4) == Some(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        return Some(Err(("usage", "choose a PNG, JPEG, or WebP image")));
    };
    Some(Ok((bytes, mime)))
}

fn refused<T>(e: &std::io::Error) -> Option<Result<T, Refusal>> {
    match e.kind() {
        std::io::ErrorKind::NotFound => Some(Err(("not_found", "selected image no longer exists"))),
        std::io::ErrorKind::PermissionDenied => {
            Some(Err(("usage", "selected image cannot be read")))
        }
        _ => None,
    }
}
