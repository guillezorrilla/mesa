//! A private clone borrows objects only. Even refs, hooks and the merge index stay separate.
use std::fs;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::Path;

use serde_json::Value;

use super::heads::Head;
use crate::cli::output::Failure;
use crate::git::command::must;
use crate::sessions::merge::{conflict_paths, merge_head};

pub(super) fn disposable(
    root: &str,
    parent: &Head,
    run: impl FnOnce(&str) -> Result<Value, Failure>,
) -> Result<Value, Failure> {
    let path = format!("{root}/preview-{}", crate::tasks::create::short_id());
    let dir = Path::new(&path);
    fs::DirBuilder::new()
        .mode(0o700)
        .create(dir)
        .map_err(|e| Failure::internal(format!("cannot create {path}: {e}")))?;
    let identity = fs::symlink_metadata(dir);
    let result = (|| {
        must(
            &path,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "clone",
                "--local",
                "--shared",
                "--no-checkout",
                "--template=",
                "--",
                &parent.path,
                ".",
            ],
            "cannot create preview",
            120,
        )?;
        must(
            &path,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "remote",
                "remove",
                "origin",
            ],
            "cannot disconnect preview",
            30,
        )?;
        must(
            &path,
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "checkout",
                "--detach",
                &parent.oid,
            ],
            "cannot check out parent",
            120,
        )?;
        run(&path)
    })();
    // A check can rename or replace its folder. Never remove the replacement.
    let cleanup = identity.and_then(|before| {
        let after = fs::symlink_metadata(dir)?;
        if (before.dev(), before.ino()) != (after.dev(), after.ino()) {
            return Err(std::io::Error::other("folder replaced"));
        }
        fs::remove_dir_all(dir)?;
        if dir.try_exists()? {
            return Err(std::io::Error::other("folder remains"));
        }
        Ok(())
    });
    if let Err(error) = cleanup {
        let why = result
            .err()
            .map(|f| format!("{}; ", f.message))
            .unwrap_or_default();
        return Err(Failure::internal(format!(
            "{why}could not clean up preview at {path}: {error}"
        )));
    }
    result
}

pub(super) fn combine(path: &str, head: &Head) -> Result<Vec<String>, Failure> {
    let merged = merge_head(
        path,
        &head.oid,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "user.name=Mesa",
            "-c",
            "user.email=preview@example.invalid",
            "-c",
            "commit.gpgSign=false",
        ],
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
