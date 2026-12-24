//! `mesa files import`: files and folders from elsewhere on this computer copied into a folder of the
//! checkout. Nothing is replaced: every source is checked before the first is copied.

use std::path::{Path, PathBuf};

use crate::cli::output::Failure;
use crate::projects::files::Want;

/// The paths the sources have in the checkout.
pub fn import(root: &str, folder: &str, sources: &[String]) -> Result<Vec<String>, Failure> {
    let folder = folder.trim_end_matches('/');
    if sources.is_empty() {
        return Err(Failure::usage("name the files to copy in"));
    }
    let mut copies: Vec<(PathBuf, String, String)> = Vec::new();
    for source in sources {
        let from = std::fs::canonicalize(source)
            .map_err(|_| Failure::new("not_found", format!("{source} is unavailable")))?;
        let Some(name) = Path::new(source).file_name().and_then(|n| n.to_str()) else {
            return Err(Failure::usage(format!(
                "{source} has no name to copy it as"
            )));
        };
        let path = match folder {
            "" => name.to_owned(),
            _ => format!("{folder}/{name}"),
        };
        let to = super::target(root, &path, Want::New)?;
        if copies.iter().any(|(_, _, other)| *other == to) {
            return Err(Failure::usage(format!("two of them are named {name}")));
        }
        if Path::new(&to).starts_with(&from) {
            return Err(Failure::usage(format!(
                "{source} cannot be copied into itself"
            )));
        }
        copies.push((from, path, to));
    }
    for (from, path, to) in &copies {
        copy(from, Path::new(to))
            .map_err(|e| Failure::internal(format!("{path} was not copied whole: {e}")))?;
    }
    Ok(copies.into_iter().map(|(_, path, _)| path).collect())
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    let kind = std::fs::symlink_metadata(from)?.file_type();
    if kind.is_symlink() {
        return std::os::unix::fs::symlink(std::fs::read_link(from)?, to);
    }
    if !kind.is_dir() {
        // Claimed first, so a file made there since the check is not written over.
        std::fs::File::create_new(to)?;
        // The system's copy, which keeps what macOS knows of a download.
        return std::fs::copy(from, to).map(|_| ()).inspect_err(|_| {
            let _ = std::fs::remove_file(to);
        });
    }
    std::fs::create_dir(to)?;
    for child in std::fs::read_dir(from)? {
        let child = child?;
        copy(&child.path(), &to.join(child.file_name()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_made_there_since_the_check_is_not_written_over() {
        let dir = std::env::temp_dir().join(format!("mesa-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (from, to) = (dir.join("a.csv"), dir.join("b.csv"));
        std::fs::write(&from, "new").unwrap();
        std::fs::write(&to, "theirs").unwrap();
        assert!(super::copy(&from, &to).is_err());
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "theirs");
        assert!(super::copy(&dir.join("gone.csv"), &dir.join("c.csv")).is_err());
        assert!(!dir.join("c.csv").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
