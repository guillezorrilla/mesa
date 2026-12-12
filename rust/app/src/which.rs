//! Whether a program is on PATH, as execvp (node's execFile) looks for it: a missing one is
//! ENOENT, which core reads as `missing`.

/// True when some PATH folder (an empty entry is the working folder) has an entry `name`; one that
/// is there but not executable is EACCES, not missing, and the caller leaves it to the original.
pub fn on_path(name: &str) -> bool {
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_owned());
    path.split(':')
        .map(|dir| if dir.is_empty() { "." } else { dir })
        .any(|dir| std::path::Path::new(dir).join(name).exists())
}

/// The file execvp runs for `name`: the first PATH entry that is an executable file.
pub fn find(name: &str) -> Option<std::path::PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_owned());
    path.split(':')
        .map(|dir| std::path::Path::new(if dir.is_empty() { "." } else { dir }).join(name))
        .find(|file| {
            std::fs::metadata(file)
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}
