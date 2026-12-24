//! `mesa files preview`: what an HTML page shown beside a session may load. It has its own folder and
//! all below it. A file in another folder of the checkout is given once that folder is in `--allow`, and
//! until then the answer names the folder to ask for. Nothing outside the checkout, behind a symlink, in
//! .git or hidden is ever given (docs/adr/0056).

use std::io::Read;

use serde_json::{Value, json};

use super::show::MAX_DRAWN as MAX;
use crate::cli::output::Failure;
use crate::projects::files::Want;

/// The page at `path`: the folder it is free to load from, and a revision that changes with its text and
/// with the files below that folder its text names.
pub fn page(checkout: &Value, root: &str, path: &str) -> Result<Value, Failure> {
    let mut bytes = read(root, page_path(path)?)?;
    let folder = folder_of(path);
    let parts = super::parts::stamps(root, path, folder, &String::from_utf8_lossy(&bytes));
    bytes.extend(parts.bytes());
    let revision = crate::shared::hash::sha256(&bytes);
    Ok(json!({"checkout": checkout, "path": path, "folder": folder, "revision": revision}))
}

/// The file `asset` for the page at `path`: its type and bytes, or as `asks` the folder that has to be
/// allowed first. An allowed folder gives its own files and none below it.
pub fn asset(root: &str, path: &str, asset: &str, allowed: &[&str]) -> Result<Value, Failure> {
    let own = folder_of(page_path(path)?);
    let inside = below(own, asset);
    // The page may be hidden itself, or in a hidden folder; what else is hidden below it stays so.
    if asset != path && is_hidden(inside.unwrap_or(asset)) {
        return Err(Failure::new("usage", format!("{asset} is hidden")));
    }
    // A file that is not there is never asked about.
    super::target(root, asset, Want::File)?;
    let folder = folder_of(asset);
    if inside.is_none() && !allowed.contains(&folder) {
        return Ok(json!({"path": asset, "asks": folder}));
    }
    let bytes = read(root, asset)?;
    let bytes = crate::shared::formats::base64url::standard(&bytes);
    Ok(json!({"path": asset, "type": super::show::web_type(asset), "bytes": bytes}))
}

pub(super) fn page_path(path: &str) -> Result<&str, Failure> {
    let name = path.to_lowercase();
    if name.ends_with(".html") || name.ends_with(".htm") {
        return Ok(path);
    }
    let message = format!("{path} is not an HTML file");
    Err(Failure::new("usage", message))
}

/// The path of `file` from the folder `own` it is in or below; none when it is elsewhere.
pub(super) fn below<'a>(own: &str, file: &'a str) -> Option<&'a str> {
    match own {
        "" => Some(file),
        own => file.strip_prefix(own)?.strip_prefix('/'),
    }
}

pub(super) fn is_hidden(path: &str) -> bool {
    path.split('/').any(|part| part.starts_with('.'))
}

/// The folder `path` is in, empty at the checkout's top.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn read(root: &str, path: &str) -> Result<Vec<u8>, Failure> {
    let target = super::target(root, path, Want::File)?;
    let failed = |e: std::io::Error| {
        Failure::internal(crate::shared::state::node_error(&e, "open", &target))
    };
    let mut bytes = Vec::new();
    std::fs::File::open(&target)
        .map_err(failed)?
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > MAX {
        let message = format!("{path} is over 50 MB");
        return Err(Failure::new("usage", message));
    }
    Ok(bytes)
}
