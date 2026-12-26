//! The managed file itself: where it is, whether it can be trusted, and its property list as JSON.
//! What is asked of the file is asked of the opened one, so it cannot be swapped between the check
//! and the read.

use std::fs::{File, Metadata, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use plist::{Dictionary, Value as Plist};
use serde_json::{Map, Value, json};

const FOLDER: &str = "/Library/Managed Preferences";
const NAME: &str = "com.guillezorrilla.mesa.plist";
const MAX: u64 = 1024 * 1024;

/// Where the managed file is, and who alone may write it.
pub struct Source {
    pub path: PathBuf,
    /// The user id that owns the file and its folder.
    pub owner: u32,
}

impl Source {
    /// This Mac's: the machine-wide file device management writes, which is root's. A debug build
    /// given `MESA_TEST_MANAGED_CONFIG` reads that file, which its own user has; a release build does
    /// not hold the name (CI looks for it).
    pub(super) fn here() -> Source {
        #[cfg(debug_assertions)]
        if let Some(path) = std::env::var_os("MESA_TEST_MANAGED_CONFIG") {
            return Source {
                path: path.into(),
                // SAFETY: geteuid takes nothing and cannot fail.
                owner: unsafe { libc::geteuid() },
            };
        }
        Source {
            path: Path::new(FOLDER).join(NAME),
            owner: 0,
        }
    }
}

/// Whether device management delivered the file for one user instead of the machine, where Mesa does
/// not read it.
pub fn user_channel() -> bool {
    let here = Source::here().path;
    let folders = here.parent().and_then(|folder| folder.read_dir().ok());
    let mut folders = folders.into_iter().flatten().flatten();
    folders.any(|folder| folder.path().join(NAME).exists())
}

/// The file's keys and values, none when there is no file, or why it cannot be used.
pub(super) fn read(source: &Source) -> Result<Option<Map<String, Value>>, String> {
    let shown = source.path.display();
    let opened = OpenOptions::new()
        .read(true)
        // Neither through a symlink nor waiting on a pipe.
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&source.path);
    let file = match opened {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => {
            return Err(format!("{shown} is a symlink"));
        }
        Err(e) => return Err(format!("{shown} cannot be opened: {e}")),
    };
    let meta = file.metadata();
    let meta = meta.map_err(|e| format!("{shown} cannot be read: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{shown} is not a file"));
    }
    trusted(&shown.to_string(), &meta, source.owner)?;
    let folder = source.path.parent().unwrap_or(Path::new("/"));
    let shown_folder = folder.display().to_string();
    let meta = std::fs::symlink_metadata(folder);
    let meta = meta.map_err(|e| format!("{shown_folder} cannot be read: {e}"))?;
    if !meta.is_dir() {
        return Err(format!("{shown_folder} is not a folder"));
    }
    trusted(&shown_folder, &meta, source.owner)?;
    let bytes = whole(file).map_err(|why| format!("{shown} {why}"))?;
    let top = top(&bytes).map_err(|why| format!("{shown} {why}"))?;
    settings(top).map(Some)
}

/// The property list `bytes`, or what is wrong with it.
pub(super) fn top(bytes: &[u8]) -> Result<Dictionary, String> {
    let tree = Plist::from_reader(std::io::Cursor::new(bytes))
        // The parser's own words may repeat what it read, a secret too.
        .map_err(|_| "is not a property list; plutil -lint says where")?;
    let Plist::Dictionary(top) = tree else {
        return Err("is not a dictionary of settings".into());
    };
    // Every key of a whole one is device management's own, so it would read as no rule at all.
    if top.contains_key("PayloadContent") {
        return Err(
            "is a whole configuration profile: device management delivers only its settings".into(),
        );
    }
    Ok(top)
}

/// Its keys and values.
pub(super) fn settings(top: Dictionary) -> Result<Map<String, Value>, String> {
    // Device management's own keys.
    let settings = top
        .into_iter()
        .filter(|(key, _)| !key.starts_with("Payload"));
    let settings = settings.map(|(key, value)| json_of(&key, value).map(|value| (key, value)));
    settings.collect()
}

/// Refuses what `meta` is of when another than `owner` has it or could write it.
fn trusted(shown: &str, meta: &Metadata, owner: u32) -> Result<(), String> {
    if meta.uid() != owner {
        return Err(format!(
            "{shown} is owned by user {}, not {owner}",
            meta.uid()
        ));
    }
    if meta.mode() & 0o022 != 0 {
        return Err(format!("{shown} can be written by others than its owner"));
    }
    Ok(())
}

fn whole(file: File) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    // One byte over is enough to refuse it.
    let read = file.take(MAX + 1).read_to_end(&mut bytes);
    read.map_err(|e| format!("cannot be read: {e}"))?;
    match bytes.len() as u64 > MAX {
        true => Err(format!("is over {MAX} bytes")),
        false => Ok(bytes),
    }
}

/// `value`, which `at` names, as JSON; no key takes a date, data or a UID.
fn json_of(at: &str, value: Plist) -> Result<Value, String> {
    Ok(match value {
        Plist::Boolean(b) => json!(b),
        Plist::String(s) => json!(s),
        Plist::Integer(n) => match n.as_signed() {
            Some(n) => json!(n),
            None => json!(n.as_unsigned()),
        },
        Plist::Real(n) if n.is_finite() => crate::shared::formats::js_json::number(n),
        Plist::Array(items) => {
            let items = items.into_iter().map(|item| json_of(at, item));
            Value::Array(items.collect::<Result<_, _>>()?)
        }
        Plist::Dictionary(items) => {
            let items = items.into_iter().map(|(key, item)| {
                let item = json_of(&format!("{at}.{key}"), item)?;
                Ok::<_, String>((key, item))
            });
            Value::Object(items.collect::<Result<_, _>>()?)
        }
        _ => return Err(format!("{at} is of a kind no setting takes")),
    })
}
