//! The files of a move: their print, one put in the target and never over another, one removed.

use std::io::{Error, ErrorKind, Read};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::cli::output::Failure;
use crate::profile::moves::item::{Item, Shelf};
use crate::profile::moves::side::Side;
use crate::shared::hash::{hex, sha256};

pub(super) fn io(e: &Error, what: &str, path: &Path) -> Failure {
    let shown = path.display().to_string();
    Failure::internal(crate::shared::state::node_error(e, what, &shown))
}

pub(in crate::profile::moves) fn changed(shelf: &Shelf) -> Failure {
    let message = format!("{} changed meanwhile: run it again", shelf.shown());
    Failure::new("conflict", message)
}

pub(in crate::profile::moves) fn make_folder(dir: &Path, mode: u32) -> Result<(), Failure> {
    let mut builder = std::fs::DirBuilder::new();
    let made = builder.recursive(true).mode(mode).create(dir);
    made.map_err(|e| io(&e, "mkdir", dir))
}

/// The folder a file's shelf is in.
fn base(side: &Side, shelf: &Shelf) -> PathBuf {
    match shelf {
        Shelf::Vault(_) => side.vault.clone(),
        Shelf::Home(_) => crate::profile::context::home().into(),
        Shelf::Profile(_) | Shelf::List(..) => side.root.clone(),
    }
}

/// Where a file's shelf is in `side`; refused when it would lead out of its folder, as one in a
/// journal that someone changed, or behind a folder that is a link, could.
pub(in crate::profile::moves) fn path(side: &Side, shelf: &Shelf) -> Result<PathBuf, Failure> {
    let (Shelf::Profile(rel) | Shelf::Vault(rel) | Shelf::Home(rel)) = shelf else {
        return Err(Failure::internal("an entry of a list is no file"));
    };
    let base = &base(side, shelf);
    let named = |c| matches!(c, Component::Normal(_));
    let mut inside = !rel.is_empty() && Path::new(rel).components().all(named);
    let path = base.join(rel);
    let mut dir = path.parent();
    while let Some(at) = dir.filter(|at| inside && *at != base) {
        inside = !std::fs::symlink_metadata(at).is_ok_and(|m| m.is_symlink());
        dir = at.parent();
    }
    match inside {
        true => Ok(path),
        false => Err(Failure::usage(format!(
            "{rel} leads out of {}",
            base.display()
        ))),
    }
}

/// The print of the file on `shelf`; none when there is nothing. A link or a folder there has one that no
/// file has.
pub(in crate::profile::moves) fn print_at(
    side: &Side,
    shelf: &Shelf,
) -> Result<Option<String>, Failure> {
    let path = path(side, shelf)?;
    if let Shelf::Home(_) = shelf {
        return super::home::print(&path);
    }
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(&e, "stat", &path)),
        Ok(meta) if !meta.is_file() => Ok(Some("no file".into())),
        Ok(_) => hashed(&path).map(Some),
    }
}

pub(in crate::profile::moves) fn hashed(path: &Path) -> Result<String, Failure> {
    let mut file = std::fs::File::open(path).map_err(|e| io(&e, "open", path))?;
    let mut hash = Sha256::new();
    let mut part = vec![0; 1 << 16];
    loop {
        match file.read(&mut part).map_err(|e| io(&e, "read", path))? {
            0 => break,
            n => hash.update(&part[..n]),
        }
    }
    Ok(hex(&hash.finalize()))
}

/// Puts the file of `item` in `to`; over the one there only with `over`.
pub(in crate::profile::moves) fn place(
    from: &Side,
    to: &Side,
    item: &Item,
    over: bool,
) -> Result<(), Failure> {
    let source = path(from, &item.shelf)?;
    let bytes = match &item.next {
        Some(next) => next.clone(),
        None => std::fs::read(&source).map_err(|e| io(&e, "open", &source))?,
    };
    if sha256(&bytes) != item.becomes {
        return Err(changed(&item.shelf));
    }
    let meta = std::fs::metadata(&source).map_err(|e| io(&e, "stat", &source))?;
    let mode = meta.permissions().mode() & 0o777;
    put(to, &item.shelf, &bytes, mode, meta.modified().ok(), over)
}

/// Puts `bytes` on `shelf` of `to`; over what is there only with `over`.
pub(in crate::profile::moves) fn put(
    to: &Side,
    shelf: &Shelf,
    bytes: &[u8],
    mode: u32,
    at: Option<std::time::SystemTime>,
    over: bool,
) -> Result<(), Failure> {
    let target = path(to, shelf)?;
    make_folder(
        target.parent().unwrap_or(&to.root),
        match shelf {
            Shelf::Vault(_) => 0o755,
            _ => 0o700,
        },
    )?;
    if over {
        crate::shared::state::written(&target, bytes, mode)?;
    } else {
        match crate::shared::state::create_atomic(&target, bytes, mode) {
            Some(true) => {}
            Some(false) => return Err(changed(shelf)),
            None => {
                let message = format!("{}: could not be written", target.display());
                return Err(Failure::internal(message));
            }
        }
    }
    // Notes are listed by when they changed; one without its time is still whole.
    if let Some(at) = at {
        let _ = std::fs::File::options()
            .write(true)
            .open(&target)
            .and_then(|file| file.set_modified(at));
    }
    Ok(())
}

/// Removes the file on `shelf`, then its folders that are left empty, but none at the top.
pub(in crate::profile::moves) fn remove(side: &Side, shelf: &Shelf) -> Result<(), Failure> {
    let file = path(side, shelf)?;
    std::fs::remove_file(&file).map_err(|e| io(&e, "unlink", &file))?;
    let base = &base(side, shelf);
    let below = |at: &&Path| *at != base && at.parent() != Some(base);
    let mut dir = file.parent();
    while let Some(at) = dir.filter(below) {
        if std::fs::remove_dir(at).is_err() {
            break;
        }
        dir = at.parent();
    }
    Ok(())
}
