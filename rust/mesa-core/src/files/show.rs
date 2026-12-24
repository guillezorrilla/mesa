//! `mesa files show`: what a file is (text, an image, a PDF, sound, a film, or another binary), its
//! type and size, and the bytes of one that is drawn, so the app needs no address of its own to the
//! disk.

use std::io::Read;

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::projects::files::Want;

/// A file over this is given without its bytes until it is asked for (`--any-size`).
pub(super) const MAX_DRAWN: u64 = 50 * 1024 * 1024;
const UNKNOWN: &str = "application/octet-stream";
/// How much of a file says whether it is text.
const SNIFFED: u64 = 8 * 1024;

const IMAGES: [(&str, &str); 6] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("svg", "image/svg+xml"),
];
const PDFS: [(&str, &str); 1] = [("pdf", "application/pdf")];
const SOUNDS: [(&str, &str); 6] = [
    ("mp3", "audio/mpeg"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("m4a", "audio/mp4"),
    ("aac", "audio/aac"),
    ("flac", "audio/flac"),
];
const FILMS: [(&str, &str); 3] = [
    ("mp4", "video/mp4"),
    ("mov", "video/quicktime"),
    ("webm", "video/webm"),
];
/// What is drawn, by the name of its kind. It is known by its ending: a PDF can start as text does.
const DRAWN: [(&str, &[(&str, &str)]); 4] = [
    ("image", &IMAGES),
    ("pdf", &PDFS),
    ("audio", &SOUNDS),
    ("video", &FILMS),
];
const BINARIES: [(&str, &str); 7] = [
    ("zip", "application/zip"),
    ("gz", "application/gzip"),
    ("tar", "application/x-tar"),
    ("woff2", "font/woff2"),
    ("ttf", "font/ttf"),
    ("ico", "image/x-icon"),
    ("heic", "image/heic"),
];

/// What only a page loads: text to every other caller.
const PAGE_PARTS: [(&str, &str); 14] = [
    ("html", "text/html; charset=utf-8"),
    ("htm", "text/html; charset=utf-8"),
    ("css", "text/css; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("mjs", "text/javascript; charset=utf-8"),
    ("json", "application/json"),
    ("map", "application/json"),
    ("txt", "text/plain; charset=utf-8"),
    ("csv", "text/csv; charset=utf-8"),
    ("xml", "application/xml"),
    ("wasm", "application/wasm"),
    ("woff", "font/woff"),
    ("otf", "font/otf"),
    ("avif", "image/avif"),
];

/// What the file is in the commit `rev` names, or staged with `:index`, which can name no branch.
pub fn show_at(
    checkout: &Value,
    root: &str,
    path: &str,
    rev: &str,
    any_size: bool,
) -> Result<Value, Failure> {
    let path_there = git_path::port::relative_file_path(path.to_owned()).map_err(Failure::usage)?;
    let object = match rev {
        ":index" => format!(":0:{path_there}"),
        rev => {
            let commit = crate::git::command::commit_oid(root, rev)
                .ok_or_else(|| Failure::internal("git did not answer within 5 s"))?
                .map_err(Failure::usage)?;
            format!("{commit}:{path_there}")
        }
    };
    let cat = |what: &str, seconds: u64| {
        let args = ["-C", root, "cat-file", what, &object];
        crate::shared::process::run_bytes("git", &args, seconds, None)
            .flatten()
            .filter(|(ok, _)| *ok)
            .map(|(_, out)| out)
    };
    let missing = || Failure::new("not_found", format!("{path} is not in {rev}"));
    let size = cat("-s", 5).ok_or_else(missing)?;
    let size: u64 = String::from_utf8_lossy(&size).trim().parse().unwrap_or(0);
    let bytes = match any_size || size <= MAX_DRAWN {
        true => Some(cat("blob", 60).ok_or_else(missing)?),
        false => None,
    };
    let starts = bytes.as_deref().unwrap_or_default();
    let (kind, mime) = kind_of(path, &starts[..starts.len().min(SNIFFED as usize)]);
    let mut shown =
        json!({"checkout": checkout, "path": path, "kind": kind, "type": mime, "size": size});
    if let Some(bytes) = bytes.filter(|_| type_drawn(path).is_some()) {
        shown["bytes"] = json!(crate::shared::formats::base64url::standard(&bytes));
    }
    Ok(shown)
}

/// What the file on disk is. One still at the revision `known` is `unchanged`, without its bytes.
pub fn show(
    checkout: &Value,
    root: &str,
    path: &str,
    any_size: bool,
    known: Option<&str>,
) -> Result<Value, Failure> {
    let target = super::target(root, path, Want::File)?;
    let failed = |e: std::io::Error| {
        Failure::internal(crate::shared::state::node_error(&e, "open", &target))
    };
    let mut file = std::fs::File::open(&target).map_err(failed)?;
    let there = file.metadata().map_err(failed)?;
    let (size, revision) = (there.len(), super::stamp::stamp(&there));
    let mut bytes = Vec::new();
    file.by_ref()
        .take(SNIFFED)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    let (kind, mime) = kind_of(path, &bytes);
    let mut shown = json!({
        "checkout": checkout, "path": path, "kind": kind, "type": mime, "size": size,
        "revision": revision,
    });
    if known == Some(revision.as_str()) {
        shown["unchanged"] = json!(true);
    } else if type_drawn(path).is_some() && (any_size || size <= MAX_DRAWN) {
        file.read_to_end(&mut bytes).map_err(failed)?;
        shown["bytes"] = json!(crate::shared::formats::base64url::standard(&bytes));
    }
    Ok(shown)
}

/// What a file is and its type, by its name and how it `starts`.
fn kind_of(path: &str, starts: &[u8]) -> (&'static str, &'static str) {
    match type_drawn(path) {
        Some(drawn) => drawn,
        None if is_text(starts) => ("text", "text/plain"),
        None => ("binary", type_in(&BINARIES, path).unwrap_or(UNKNOWN)),
    }
}

/// The kind and type of a file that is drawn, by its name.
fn type_drawn(path: &str) -> Option<(&'static str, &'static str)> {
    let of = |(kind, types): &(&'static str, &'static [_])| Some((*kind, type_in(types, path)?));
    DRAWN.iter().find_map(of)
}

fn type_in(types: &[(&str, &'static str)], path: &str) -> Option<&'static str> {
    let extension = path.rsplit('.').next().unwrap_or_default().to_lowercase();
    let found = types.iter().find(|(e, _)| *e == extension);
    found.map(|(_, mime)| *mime)
}

/// The type a page is given the file at `path` as.
pub fn web_type(path: &str) -> &'static str {
    type_in(&PAGE_PARTS, path)
        .or_else(|| type_drawn(path).map(|(_, mime)| mime))
        .or_else(|| type_in(&BINARIES, path))
        .unwrap_or(UNKNOWN)
}

/// The type and bytes of the image at `file`; none for another kind, one over the limit, or one that
/// cannot be read.
pub fn image(file: &std::path::Path) -> Option<(&'static str, Vec<u8>)> {
    let mime = type_in(&IMAGES, file.to_str()?)?;
    let small = std::fs::metadata(file).is_ok_and(|m| m.len() <= MAX_DRAWN);
    Some((mime, small.then(|| std::fs::read(file).ok())??))
}

/// Whether `file` is drawn or another binary, which Mesa's viewer shows; not when unreadable.
pub fn is_viewed(file: &str) -> bool {
    let mut starts = Vec::new();
    std::fs::File::open(file)
        .and_then(|open| open.take(SNIFFED).read_to_end(&mut starts))
        .is_ok_and(|_| kind_of(file, &starts).0 != "text")
}

/// No NUL, and UTF-8 but for a character the sniffing cut.
fn is_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0)
        && std::str::from_utf8(bytes).map_or_else(|e| e.error_len().is_none(), |_| true)
}
