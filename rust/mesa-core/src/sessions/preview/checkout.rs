//! A private clone borrows objects only. Even refs, hooks and the merge index stay separate.
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::Path;

use serde_json::Value;

use super::heads::Head;
use crate::cli::output::Failure;
use crate::sessions::merge::{conflict_paths, merge_args};
use crate::shared::process::{Ran, run_group};

fn git(path: &str, args: &[&str], cancelled: &dyn Fn() -> bool) -> Result<Ran, Failure> {
    let args = [&["-c", "core.hooksPath=/dev/null"], args].concat();
    run_group("git", &args, 120, path, cancelled).ok_or_else(|| {
        if cancelled() {
            Failure::usage("Preview cancelled")
        } else {
            Failure::internal("preview git did not answer within 120 s")
        }
    })
}

pub(super) fn disposable(
    root: &str,
    parent: &Head,
    cancelled: &dyn Fn() -> bool,
    run: impl FnOnce(&str) -> Result<Value, Failure>,
) -> Result<Value, Failure> {
    let path = format!("{root}/preview-{}", crate::tasks::create::short_id());
    let dir = Path::new(&path);
    fs::DirBuilder::new()
        .mode(0o700)
        .create(dir)
        .map_err(|e| Failure::internal(format!("cannot create {path}: {e}")))?;
    let handle = fs::File::open(dir).map_err(|e| {
        let cleanup = fs::remove_dir(dir)
            .err()
            .map(|e| format!(", cleanup failed: {e}"))
            .unwrap_or_default();
        Failure::internal(format!("cannot open preview at {path}: {e}{cleanup}"))
    })?;
    let result = (|| {
        for args in [
            &[
                "clone",
                "--local",
                "--shared",
                "--origin",
                "origin",
                "--no-checkout",
                "--template=",
                "--",
                &parent.path,
                ".",
            ][..],
            &["remote", "remove", "origin"],
            &["checkout", "--detach", &parent.oid],
        ] {
            let ran = git(&path, args, cancelled)?;
            if !ran.ok {
                return Err(Failure::internal(format!(
                    "cannot prepare preview: {}",
                    ran.detail().unwrap_or_default()
                )));
            }
        }
        run(&path)
    })();
    // A check can rename or replace its folder. Never remove the replacement.
    let cleanup = (|| {
        let before = handle.metadata()?;
        let after = fs::symlink_metadata(dir)?;
        if (before.dev(), before.ino()) != (after.dev(), after.ino()) {
            return Err(std::io::Error::other("folder replaced"));
        }
        fs::remove_dir_all(dir)?;
        if dir.try_exists()? {
            return Err(std::io::Error::other("folder remains"));
        }
        Ok(())
    })();
    if let Err(error) = cleanup {
        let why = result
            .err()
            .map(|f| format!("{}; ", f.message))
            .unwrap_or_default();
        let location = location(&handle).unwrap_or_else(|| {
            format!("unknown location (original path {path}, do not delete a replacement)")
        });
        return Err(Failure::internal(format!(
            "{why}could not clean up preview at {location}: {error}"
        )));
    }
    result
}

/// Report the original directory even if an approved check moved it.
#[cfg(target_os = "macos")]
fn location(file: &fs::File) -> Option<String> {
    let mut buf = [0u8; libc::PATH_MAX as usize];
    // SAFETY: F_GETPATH writes a NUL-terminated path into the PATH_MAX buffer for this live descriptor.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, buf.as_mut_ptr()) } == -1 {
        return None;
    }
    Some(
        std::ffi::CStr::from_bytes_until_nul(&buf)
            .ok()?
            .to_string_lossy()
            .into_owned(),
    )
}

#[cfg(not(target_os = "macos"))]
fn location(file: &fs::File) -> Option<String> {
    fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
        .ok()?
        .into_os_string()
        .into_string()
        .ok()
}

pub(super) fn combine(
    path: &str,
    head: &Head,
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<String>, Failure> {
    let config = [
        "-c",
        "user.name=Mesa",
        "-c",
        "user.email=preview@example.invalid",
        "-c",
        "commit.gpgSign=false",
    ];
    let merged = git(
        path,
        &[&config[..], &merge_args(&head.oid)].concat(),
        cancelled,
    )?;
    if merged.ok {
        return Ok(Vec::new());
    }
    let paths = conflict_paths(path)?;
    if paths.is_empty() {
        return Err(Failure::usage(format!(
            "cannot preview {}: {}",
            head.branch,
            merged.detail().unwrap_or_default()
        )));
    }
    Ok(paths)
}
