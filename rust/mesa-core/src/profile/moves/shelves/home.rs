//! The files under the home folder that a move to a machine copies: a project's, a worktree's, a
//! chat's. Links and empty folders are things of their own here, and whether a file runs is kept.

use std::io::ErrorKind;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use super::files::{changed, hashed, io, make_folder, path};
use crate::cli::output::Failure;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::side::Side;

/// The print of a folder, and how the one of a link starts.
pub(in crate::profile::moves) const FOLDER: &str = "folder";
pub(in crate::profile::moves) const LINK: &str = "link:";
/// The print of what is none of these, or of a path that goes through a file.
pub(in crate::profile::moves) const OTHER: &str = "no file";
/// How the print of a file that can be run ends.
pub(in crate::profile::moves) const RUNS: &str = "+x";

/// The print of what is at `path`; none when nothing is.
pub(in crate::profile::moves) fn print(path: &Path) -> Result<Option<String>, Failure> {
    let meta = match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        // A file is where one of its folders would be: not free, and not what came either.
        Err(e) if e.kind() == ErrorKind::NotADirectory => return Ok(Some(OTHER.into())),
        Err(e) => return Err(io(&e, "stat", path)),
        Ok(meta) => meta,
    };
    if meta.is_symlink() {
        let target = std::fs::read_link(path).map_err(|e| io(&e, "readlink", path))?;
        return Ok(Some(format!("{LINK}{}", target.display())));
    }
    if meta.is_dir() {
        return Ok(Some(FOLDER.into()));
    }
    if !meta.is_file() {
        return Ok(Some(OTHER.into()));
    }
    Ok(Some(hashed(path)? + runs(&meta)))
}

/// `RUNS` for a file that can be run.
pub(in crate::profile::moves) fn runs(meta: &std::fs::Metadata) -> &'static str {
    match meta.permissions().mode() & 0o100 {
        0 => "",
        _ => RUNS,
    }
}

/// What a file is made of: bytes, or a file that takes its place.
pub(in crate::profile::moves) enum Body<'a> {
    Bytes(&'a [u8]),
    File(&'a Path),
}

/// Makes the folder or the link `becomes` is the print of, or a file of `body`, for this user alone.
/// Over what is there only with `over`.
///
/// It is not flushed to the disk by itself, as a project has thousands: `arrive.rs` does it once for all.
pub(in crate::profile::moves) fn lay(
    side: &Side,
    shelf: &Shelf,
    becomes: &str,
    body: Body,
    over: bool,
) -> Result<(), Failure> {
    let target = path(side, shelf)?;
    let failed = |e: std::io::Error| match e.kind() {
        ErrorKind::AlreadyExists => changed(shelf),
        _ => io(&e, "write", &target),
    };
    make_folder(target.parent().unwrap_or(Path::new("/")), 0o700)?;
    if becomes == FOLDER {
        return make_folder(&target, 0o700);
    }
    let id = crate::shared::state::new_uuid()?;
    // Short, so a long name still fits.
    let new = target.with_file_name(format!(".mesa-{id}.tmp"));
    let mode = if becomes.ends_with(RUNS) {
        0o700
    } else {
        0o600
    };
    let written = match (becomes.strip_prefix(LINK), body) {
        (Some(to), _) => std::os::unix::fs::symlink(to, &new),
        (_, Body::Bytes(bytes)) => std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&new)
            .and_then(|mut file| std::io::Write::write_all(&mut file, bytes)),
        // A project on another disk gets a copy.
        (_, Body::File(from)) => std::fs::rename(from, &new)
            .or_else(|_| std::fs::copy(from, &new).map(drop))
            .and_then(|()| std::fs::set_permissions(&new, PermissionsExt::from_mode(mode))),
    };
    let done = written.and_then(|()| match over {
        true => std::fs::rename(&new, &target),
        // Unlike a rename, a link never takes the place of what is there.
        false => std::fs::hard_link(&new, &target),
    });
    let _ = std::fs::remove_file(&new);
    done.map_err(failed)
}
