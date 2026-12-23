//! The secrets on Linux: one file each in ~/.mesa/secrets, which only its owner can open (ADR-0049). A
//! folder or a file that others could have read or changed, or a link in its place, is refused and
//! never repaired, as what it holds may be known. What is checked is what was opened: every step
//! starts from the open folder, so nothing can be swapped between the check and the use.

use std::ffi::CString;
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use crate::shared::process::shell_word;
use crate::shared::system;

const CLOSED: i32 = libc::O_NOFOLLOW | libc::O_CLOEXEC;

fn place() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".mesa/secrets")
}

/// Whether `path` is the secrets' folder, which no profile can have as its own.
pub fn is_the_folder(path: &Path) -> bool {
    system::linux() && path == place()
}

/// The folder, opened and checked; every item is reached through it.
struct Folder {
    dir: File,
    path: PathBuf,
}

/// The words that refuse `path`, with the command that puts it right.
fn refused(path: &Path, why: &str, fix: &str) -> String {
    let shown = path.display();
    let word = shell_word(&shown.to_string());
    format!("{shown} {why}, so Mesa does not use it; run: {fix} {word}")
}

/// Refuses an opened `path` that another user has, or that others can read or write.
fn trusted(file: &File, path: &Path, mode: &str) -> Result<(), String> {
    let meta = file.metadata().map_err(|e| failed("read", path, &e))?;
    // SAFETY: geteuid takes nothing and cannot fail.
    if meta.uid() != unsafe { libc::geteuid() } {
        return Err(refused(
            path,
            "belongs to another user",
            "sudo chown \"$USER\"",
        ));
    }
    if meta.mode() & 0o077 != 0 {
        let why = "can be read or written by others";
        return Err(refused(path, why, &format!("chmod {mode}")));
    }
    Ok(())
}

fn failed(doing: &str, path: &Path, e: &Error) -> String {
    format!("cannot {doing} {}: {e}", path.display())
}

/// Why `path` did not open: a link or another kind of file in its place, or the system's reason.
fn unopened(path: &Path, e: &Error) -> String {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_symlink() => refused(path, "is a symlink", "rm"),
        _ => failed("open", path, e),
    }
}

/// An item's file name: its service and account, each character that is not plain as %XX, so that no
/// two items share one and none leaves the folder.
fn name(service: &str, account: &str) -> String {
    let plain = |text: &str| -> String {
        let one = |b: u8| match b.is_ascii_alphanumeric() || b"._-".contains(&b) {
            true => char::from(b).to_string(),
            false => format!("%{b:02X}"),
        };
        text.bytes().map(one).collect()
    };
    format!("{}@{}", plain(service), plain(account))
}

impl Folder {
    /// None when there is no folder and `make` does not ask for one.
    fn open(make: bool) -> Result<Option<Folder>, String> {
        let path = place();
        if make {
            let made = std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&path);
            // One there already, a link too, is judged below.
            if let Err(e) = made
                && std::fs::symlink_metadata(&path).is_err()
            {
                return Err(failed("make", &path, &e));
            }
        }
        let opened = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | CLOSED)
            .open(&path);
        let dir = match opened {
            Ok(dir) => dir,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(unopened(&path, &e)),
        };
        trusted(&dir, &path, "700")?;
        Ok(Some(Folder { dir, path }))
    }

    fn at(&self, name: &str, flags: i32) -> std::io::Result<File> {
        let name = CString::new(name)?;
        let own: libc::c_uint = 0o600;
        // SAFETY: an open folder and a NUL-ended name, both alive for the call; the new descriptor is
        // owned by the File alone.
        unsafe {
            let fd = libc::openat(self.dir.as_raw_fd(), name.as_ptr(), flags | CLOSED, own);
            match fd {
                -1 => Err(Error::last_os_error()),
                fd => Ok(File::from_raw_fd(fd)),
            }
        }
    }

    /// The item `name`, checked; none when there is none.
    fn item(&self, name: &str) -> Result<Option<File>, String> {
        let path = self.path.join(name);
        // Not waiting on a pipe put in its place.
        let file = match self.at(name, libc::O_RDONLY | libc::O_NONBLOCK) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(unopened(&path, &e)),
        };
        if !file.metadata().is_ok_and(|meta| meta.is_file()) {
            return Err(refused(&path, "is not a file", "rm -r"));
        }
        trusted(&file, &path, "600")?;
        Ok(Some(file))
    }

    fn remove(&self, name: &str) -> std::io::Result<()> {
        let name = CString::new(name)?;
        // SAFETY: as in `at`.
        match unsafe { libc::unlinkat(self.dir.as_raw_fd(), name.as_ptr(), 0) } {
            0 => Ok(()),
            _ => Err(Error::last_os_error()),
        }
    }

    fn rename(&self, from: &str, to: &str) -> std::io::Result<()> {
        let (from, to, dir) = (CString::new(from)?, CString::new(to)?, self.dir.as_raw_fd());
        // SAFETY: as in `at`.
        match unsafe { libc::renameat(dir, from.as_ptr(), dir, to.as_ptr()) } {
            0 => Ok(()),
            _ => Err(Error::last_os_error()),
        }
    }

    /// Alone in changing the folder until it is dropped, so an item has one temporary file, which a
    /// later change finds and removes when this one is cut off.
    fn alone(self) -> Result<Folder, String> {
        let locked = self.dir.lock();
        locked.map_err(|e| failed("lock", &self.path, &e))?;
        Ok(self)
    }
}

fn temporary(name: &str) -> String {
    format!(".{name}.tmp")
}

pub(super) fn get(service: &str, account: &str) -> Result<Option<String>, String> {
    let name = name(service, account);
    let Some(folder) = Folder::open(false)? else {
        return Ok(None);
    };
    let Some(mut file) = folder.item(&name)? else {
        return Ok(None);
    };
    let mut value = String::new();
    file.read_to_string(&mut value)
        .map_err(|e| failed("read", &folder.path.join(&name), &e))?;
    Ok(Some(value))
}

pub(super) fn set(service: &str, account: &str, value: &str) -> Result<(), String> {
    let name = name(service, account);
    let folder = Folder::open(true)?.ok_or("the secrets folder was removed")?;
    let folder = folder.alone()?;
    folder.item(&name)?;
    let new = temporary(&name);
    let _ = folder.remove(&new);
    let written = folder
        .at(&new, libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL)
        .and_then(|mut file| {
            file.write_all(value.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| folder.rename(&new, &name))
        .and_then(|()| folder.dir.sync_all());
    written.map_err(|e| {
        let _ = folder.remove(&new);
        failed("write", &folder.path.join(&name), &e)
    })
}

pub(super) fn delete(service: &str, account: &str) -> Result<bool, String> {
    let name = name(service, account);
    let Some(folder) = Folder::open(false)? else {
        return Ok(false);
    };
    let folder = folder.alone()?;
    // What a change that was cut off left holds a value too.
    let _ = folder.remove(&temporary(&name));
    if folder.item(&name)?.is_none() {
        return Ok(false);
    }
    let removed = folder.remove(&name).and_then(|()| folder.dir.sync_all());
    removed.map_err(|e| failed("delete", &folder.path.join(&name), &e))?;
    Ok(true)
}

/// The folder as doctor shows it.
pub struct Found {
    pub path: String,
    /// The first of the folder and its files that Mesa refuses, and why.
    pub refused: Option<String>,
}

/// The look at every secret's file, none of them read; none where secrets are not files.
pub fn check() -> Option<Found> {
    let look = || -> Result<(), String> {
        let Some(folder) = Folder::open(false)? else {
            return Ok(());
        };
        let entries = std::fs::read_dir(&folder.path);
        let entries = entries.map_err(|e| failed("read", &folder.path, &e))?;
        for entry in entries.flatten() {
            folder.item(&entry.file_name().to_string_lossy())?;
        }
        Ok(())
    };
    system::linux().then(|| Found {
        path: place().display().to_string(),
        refused: look().err(),
    })
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn no_two_items_share_a_file_and_none_leaves_the_folder() {
        assert_eq!(
            name("mesa.default.phone", "pairing"),
            "mesa.default.phone@pairing"
        );
        assert_eq!(name("a/../b", "c d"), "a%2F..%2Fb@c%20d");
        assert_ne!(name("a@b", "c"), name("a", "b@c"));
    }
}
