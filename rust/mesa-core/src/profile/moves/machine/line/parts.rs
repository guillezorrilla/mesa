//! The files that arrive in parts, and the marks of the moves, in `moves/` of the profile there.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::profile::moves::machine::wire::Held;
use crate::profile::moves::shelves::files;
use crate::profile::moves::side::Side;
use crate::shared::formats::base64url;

/// Where a file that comes in parts waits.
pub(super) fn aside(side: &Side, name: &str) -> Result<PathBuf, Failure> {
    kept_as(side, name, "part")
}

pub(super) fn kept_as(side: &Side, name: &str, kind: &str) -> Result<PathBuf, Failure> {
    let plain = !name.is_empty() && name.bytes().all(|b| b.is_ascii_hexdigit());
    match plain {
        true => Ok(side.root.join("moves").join(format!("{name}.{kind}"))),
        false => Err(Failure::usage("a part has a name of its own")),
    }
}

pub(super) fn decoded(data: &str) -> Result<Vec<u8>, Failure> {
    base64url::from_standard(data).ok_or_else(|| Failure::usage("the bytes do not read"))
}

pub(super) fn part(side: &Side, name: &str, first: bool, data: &str) -> Result<Value, Failure> {
    use std::os::unix::fs::OpenOptionsExt;
    let path = aside(side, name)?;
    files::make_folder(&side.root.join("moves"), 0o700)?;
    let mut options = std::fs::OpenOptions::new();
    options.create(true).mode(0o600);
    match first {
        true => options.write(true).truncate(true),
        false => options.append(true),
    };
    let bytes = decoded(data)?;
    options
        .open(&path)
        .and_then(|mut file| std::io::Write::write_all(&mut file, &bytes))
        .map_err(|e| Failure::internal(format!("cannot write {}: {e}", path.display())))?;
    Ok(json!(bytes.len()))
}

pub(super) fn held(side: &Side, name: &str) -> Result<Option<Held>, Failure> {
    let path = aside(side, name)?;
    let Ok(meta) = std::fs::metadata(&path) else {
        return Ok(None);
    };
    Ok(Some(Held {
        size: meta.len(),
        print: files::hashed(&path)?,
    }))
}

/// Removes the parts of files that never came whole.
pub(super) fn swept(side: &Side) {
    let all = std::fs::read_dir(side.root.join("moves"));
    for entry in all.into_iter().flatten().flatten() {
        if entry.path().extension().is_some_and(|e| e == "part") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
