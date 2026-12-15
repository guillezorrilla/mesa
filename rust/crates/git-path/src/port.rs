//! The Rust port of `src/git/path.ts`.

#![forbid(unsafe_code)]

const REFUSED: &str = "path must be a repository-relative file";

/// Port of `relativeFilePath` (`src/git/path.ts:4`): one file below a checkout, with no
/// traversal and no Git internals in any case (APFS folds it).
pub fn relative_file_path(path: String) -> Result<String, String> {
    let bad = path.is_empty()
        || path.starts_with('/')
        || path.contains('\0')
        || path.split('/').any(|part| {
            part.is_empty() || part == "." || part == ".." || part.to_lowercase() == ".git"
        });
    if bad {
        Err(REFUSED.to_owned())
    } else {
        Ok(path)
    }
}

/// Port of `literalPath` (`src/git/path.ts:19`): one literal pathspec, never a wildcard or option.
pub fn literal_path(path: String) -> Result<String, String> {
    relative_file_path(path).map(|p| format!(":(literal){p}"))
}
