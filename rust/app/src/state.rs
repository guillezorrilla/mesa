//! core's JSON state files (ADR-0022) as far as the front door changes them: lib/json-file.ts's
//! `readJson` and `changeJson`, lib/lock-file.ts's lock taken by an exclusive create, and
//! lib/atomic-file.ts's writes. Where core would wait for a lock, take over a dead holder's, or
//! name a file that does not read, the caller gets `None` and the original does it.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// A random version 4 UUID, as `crypto.randomUUID` makes them.
pub fn uuid() -> Option<String> {
    let mut b = [0u8; 16];
    fs::File::open("/dev/urandom")
        .ok()?
        .read_exact(&mut b)
        .ok()?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// Now as `Date.prototype.toISOString` writes it: UTC, to the millisecond.
pub fn now_iso() -> String {
    iso(now_ms())
}

/// Now in milliseconds since 1970, as `Date.now()`.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis()) as i64
}

/// `new Date(ms).toISOString()`, for a time from 1970 on.
pub fn iso(ms: i64) -> String {
    let (year, month, day, rest) = civil(ms);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}

/// The calendar date of `ms` since 1970, and the milliseconds into that day.
pub fn civil(ms: i64) -> (i64, i64, i64, i64) {
    let (days, rest) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, rest)
}

/// `text` in a new temp file beside `path` (`.<name>.<uuid>.tmp`), flushed to disk.
fn write_temp(path: &Path, text: &[u8], mode: u32) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let temp = path.with_file_name(format!(".{name}.{}.tmp", uuid()?));
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&temp)
        .and_then(|mut file| {
            file.write_all(text)?;
            file.sync_all()
        });
    if written.is_err() {
        let _ = fs::remove_file(&temp);
        return None;
    }
    Some(temp)
}

/// `writeFileAtomic`: a temp file renamed over `path`, so a reader sees the old file or the new.
pub fn write_atomic(path: &Path, text: &[u8], mode: u32) -> Option<()> {
    let temp = write_temp(path, text, mode)?;
    if fs::rename(&temp, path).is_err() {
        let _ = fs::remove_file(&temp);
        return None;
    }
    Some(())
}

/// A lock file this process created whole (`<file>.lock` with `{pid, startedAt, token}`),
/// removed on drop while it still holds this token.
struct Lock {
    path: PathBuf,
    token: String,
}

impl Lock {
    /// The lock, waited for as lib/lock-file.ts `withLockSync` waits (400 pauses of 5 ms), a dead
    /// holder's taken over; `None` when a live holder keeps it past that, for the original.
    fn take(file: &Path) -> Option<Lock> {
        Lock::take_at(PathBuf::from(format!("{}.lock", file.to_str()?)))
    }

    /// The lock file `path` itself, as `withLock` takes the vault's `.mesa/lock`.
    fn take_at(path: PathBuf) -> Option<Lock> {
        let token = uuid()?;
        for attempt in 0.. {
            if take(&path, &token)? {
                return Some(Lock { path, token });
            }
            if attempt >= 400 {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        None
    }
}

/// `createFileAtomic`: `text` at `path` unless a file is there (`false`); a hard link, unlike a
/// rename, never replaces a file. `None` when it cannot write.
pub fn create_atomic(path: &Path, text: &[u8], mode: u32) -> Option<bool> {
    let temp = write_temp(path, text, mode)?;
    let linked = fs::hard_link(&temp, path);
    let _ = fs::remove_file(&temp);
    match linked {
        Ok(()) => Some(true),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Some(false),
        Err(_) => None,
    }
}

/// lock-file.ts `take`: an exclusive create, else, when the holder's process is gone, this
/// holder renamed over it under the claim file `<path>.<dead token>`. `Some(false)` while a
/// live holder has it; `None` when it cannot be tried.
fn take(path: &Path, token: &str) -> Option<bool> {
    let mine =
        json!({"pid": std::process::id(), "startedAt": now_iso(), "token": token}).to_string();
    if create_atomic(path, mine.as_bytes(), 0o666)? {
        return Some(true);
    }
    let Some((pid, held)) = holder(path) else {
        return Some(false);
    };
    if alive(pid) {
        return Some(false);
    }
    let claim = PathBuf::from(format!("{}.{held}", path.to_str()?));
    if !create_atomic(&claim, mine.as_bytes(), 0o666)? {
        return Some(false);
    }
    let taken = holder(path).is_some_and(|(_, now)| now == held)
        && write_atomic(path, mine.as_bytes(), 0o666).is_some();
    let _ = fs::remove_file(&claim);
    Some(taken)
}

/// `holderOf`: the pid and token of a holder record (HolderSchema), none when it is not one.
fn holder(path: &Path) -> Option<(i64, String)> {
    let held: Value = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    let held = held.as_object()?;
    let pid = held.get("pid")?.as_i64().filter(|p| *p > 0)?;
    let token = held.get("token")?.as_str()?;
    let at = held.get("startedAt")?.as_str()?;
    let uuid = token.len() == 36
        && token.char_indices().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        });
    (held.len() == 3 && uuid && crate::schema::iso_datetime(at)).then(|| (pid, token.to_owned()))
}

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

/// mesa.ts `processAlive`: signal 0 reaches it, or it exists under another user (EPERM).
pub fn alive(pid: i64) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 only checks that the process exists.
    let sent = unsafe { kill(pid, 0) };
    sent == 0 || std::io::Error::last_os_error().raw_os_error() == Some(1)
}

impl Drop for Lock {
    fn drop(&mut self) {
        let held = fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok());
        if held.is_some_and(|h| h["token"] == self.token.as_str()) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// `f` while holding `file`'s lock, as `changeYaml` reads under it; `None` when it is held or
/// cannot be taken.
pub fn locked<R>(file: &Path, f: impl FnOnce() -> R) -> Option<R> {
    let _lock = Lock::take(file)?;
    Some(f())
}

/// `f` while holding the lock file `lock`; `None` when it is held or cannot be taken.
pub fn locked_at<R>(lock: &Path, f: impl FnOnce() -> R) -> Option<R> {
    let _lock = Lock::take_at(lock.to_path_buf())?;
    Some(f())
}

/// The temp file a lock on `file` is first written to, as core names it.
pub fn lock_temp(file: &Path) -> Option<PathBuf> {
    let lock = format!("{}.lock", file.file_name()?.to_str()?);
    Some(file.with_file_name(format!(".{lock}.{}.tmp", uuid()?)))
}

/// `readJson` before its schema: `Some(None)` when there is no file, `None` when it does not read
/// as UTF-8 JSON (the original names it).
pub fn read_json(file: &Path) -> Option<Option<Value>> {
    if !file.exists() {
        return Some(None);
    }
    let text = String::from_utf8(fs::read(file).ok()?).ok()?;
    serde_json::from_str(&text).ok().map(Some)
}

/// What a change makes of a state file: the next value and a result, an error to give without
/// writing, or the original's to do.
pub enum Change<R, E> {
    Next(Value, R),
    Fail(E),
    Original,
}

/// `changeJson`: under `<file>.lock`, `change` gets the current value (`None` with no file); the
/// next is written whole (`JSON.stringify(next, null, 2)`) only when its text differs, a new file
/// 0600 and an old one keeping its mode. `change` validates the value as the schema would.
pub fn change_json<R, E>(
    file: &Path,
    change: impl FnOnce(Option<&Value>) -> Change<R, E>,
) -> Option<Result<R, E>> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(file.parent()?)
        .ok()?;
    let _lock = Lock::take(file)?;
    let current = read_json(file)?;
    let (next, result) = match change(current.as_ref()) {
        Change::Next(next, result) => (next, result),
        Change::Fail(error) => return Some(Err(error)),
        Change::Original => return None,
    };
    let text = format!("{}\n", crate::js_json::pretty(&next));
    let old = if file.exists() {
        Some(String::from_utf8(fs::read(file).ok()?).ok()?)
    } else {
        None
    };
    if old.as_deref() != Some(text.as_str()) {
        let mode = match old {
            None => 0o600,
            Some(_) => fs::metadata(file).ok()?.permissions().mode() & 0o777,
        };
        write_atomic(file, text.as_bytes(), mode)?;
    }
    Some(Ok(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_and_uuid_have_their_shapes() {
        let iso = now_iso();
        assert_eq!(iso.len(), 24);
        assert!(iso.ends_with('Z') && iso.as_bytes()[10] == b'T');
        let id = uuid().unwrap_or_default();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
    }

    #[test]
    fn a_change_writes_a_new_file_once_and_leaves_no_lock() {
        let dir = std::env::temp_dir().join(format!("mesa-state-{}", uuid().unwrap_or_default()));
        let file = dir.join("tasks.json");
        let made = change_json::<(), ()>(&file, |current| {
            assert!(current.is_none());
            Change::Next(json!({"tasks": []}), ())
        });
        assert!(matches!(made, Some(Ok(()))));
        assert_eq!(
            fs::read_to_string(&file).unwrap_or_default(),
            "{\n  \"tasks\": []\n}\n"
        );
        assert_eq!(
            fs::metadata(&file)
                .map(|m| m.permissions().mode() & 0o777)
                .ok(),
            Some(0o600)
        );
        assert!(!dir.join("tasks.json.lock").exists());
        // A held lock is the original's to wait on.
        fs::write(dir.join("tasks.json.lock"), "{}").ok();
        assert!(change_json::<(), ()>(&file, |_| Change::Original).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
