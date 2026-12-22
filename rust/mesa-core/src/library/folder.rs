//! The files of a folder on this Mac, read and written whole: a Skill someone works on.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::cli::output::Failure;
use crate::library::content::File;

const FILES: usize = 1_000;
const BYTES: u64 = 20 << 20;

/// Whether both hold the same files, byte for byte.
pub fn same(one: &[File], other: &[File]) -> bool {
    let has = |all: &[File], f: &File| {
        let mut all = all.iter();
        all.any(|g| (&g.path, g.executable, &g.bytes) == (&f.path, f.executable, &f.bytes))
    };
    one.len() == other.len() && one.iter().all(|f| has(other, f))
}

pub fn write(dir: &Path, files: &[File]) -> Result<(), Failure> {
    std::fs::create_dir_all(dir).map_err(|e| unwritten(&e))?;
    for file in files {
        let at = dir.join(&file.path);
        let mode = if file.executable { 0o755 } else { 0o644 };
        at.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&at, &file.bytes))
            .and_then(|()| std::fs::set_permissions(&at, PermissionsExt::from_mode(mode)))
            .map_err(|e| unwritten(&e))?;
    }
    Ok(())
}

pub fn unwritten(e: &std::io::Error) -> Failure {
    Failure::internal(format!("your copy could not be kept: {e}"))
}

/// Every file in the folder `dir`, by its path there; none when there is no such folder. A link is
/// refused, as it could bring any file of this Mac.
pub fn read(dir: &Path) -> Result<Vec<File>, Failure> {
    let mut found = Vec::new();
    let mut bytes = 0;
    let mut folders = vec![(dir.to_path_buf(), String::new())];
    let unread = |e: std::io::Error| Failure::internal(format!("{}: {e}", dir.display()));
    if dir.is_symlink() {
        return Err(Failure::usage(format!("{} is a link", dir.display())));
    }
    while let Some((folder, inside)) = folders.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && inside.is_empty() => break,
            entries => entries.map_err(unread)?,
        };
        for entry in entries {
            let entry = entry.map_err(unread)?;
            let name = entry.file_name();
            let odd = || Failure::usage(format!("{inside}{} is no plain file", name.display()));
            let path = format!("{inside}{}", name.to_str().ok_or_else(odd)?);
            let kind = entry.file_type().map_err(unread)?;
            if kind.is_dir() {
                folders.push((entry.path(), format!("{path}/")));
                continue;
            }
            // Finder's own, which nobody wrote.
            if name == ".DS_Store" {
                continue;
            }
            if !kind.is_file() {
                return Err(odd());
            }
            let about = entry.metadata().map_err(unread)?;
            bytes += about.len();
            if found.len() == FILES || bytes > BYTES {
                let message = format!("{} is larger than a Skill may be", dir.display());
                return Err(Failure::usage(message));
            }
            found.push(File {
                path,
                executable: about.permissions().mode() & 0o100 != 0,
                bytes: std::fs::read(entry.path()).map_err(unread)?,
            });
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}
