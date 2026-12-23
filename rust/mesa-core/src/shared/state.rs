//! core's JSON state files (ADR-0022) as far as the front door changes them: lib/json-file.ts's
//! `readJson` and `changeJson`, lib/lock-file.ts's lock taken by an exclusive create, and
//! lib/atomic-file.ts's writes. Where core would wait for a lock, take over a dead holder's, or
//! name a file that does not read, the caller gets `None` and the original does it.

use crate::cli::output::Failure;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

/// `uuid` for a command that cannot go on without one.
pub fn new_uuid() -> Result<String, Failure> {
    uuid().ok_or_else(|| Failure::internal("no random bytes to read"))
}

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
    // toISOString: a year past 0000-9999 is signed and six digits.
    let year = match year {
        0..=9999 => format!("{year:04}"),
        y if y < 0 => format!("-{:06}", -y),
        y => format!("+{y:06}"),
    };
    format!(
        "{year}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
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
    written(path, text, mode).ok()
}

/// `write_atomic`, or what writeFileAtomic throws as core reports it (internal, in Node's words).
pub fn written(path: &Path, text: &[u8], mode: u32) -> Result<(), Failure> {
    let shown = path.display().to_string();
    let temp = write_temp(path, text, mode).ok_or_else(|| {
        // write_temp keeps no error: the folder's, else permission denied.
        let e = fs::metadata(path.parent().unwrap_or(Path::new("/")))
            .err()
            .unwrap_or_else(|| std::io::Error::from_raw_os_error(13));
        Failure::internal(node_error(&e, "open", &shown))
    })?;
    if let Err(e) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(Failure::internal(node_error(&e, "rename", &shown)));
    }
    Ok(())
}

/// `readFileSync(file, 'utf8')`: the text (bytes that are not UTF-8 as U+FFFD), or what it throws
/// as core reports it (internal, in Node's words).
pub fn read_text(file: &Path) -> Result<String, Failure> {
    match fs::read(file) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) => Err(Failure::internal(node_error(
            &e,
            "open",
            &file.display().to_string(),
        ))),
    }
}

/// `path.resolve(path)` (sessions/record/opened.rs `absolute`), or what process.cwd() throws when the working
/// folder is gone.
pub fn absolute(path: &str) -> Result<String, Failure> {
    crate::sessions::record::opened::absolute(path).ok_or_else(|| {
        let e = std::env::current_dir()
            .err()
            .unwrap_or_else(|| std::io::Error::from_raw_os_error(2));
        // process.cwd() names no path: `ENOENT: no such file or directory, uv_cwd`.
        Failure::internal(
            node_error(&e, "uv_cwd", "")
                .trim_end_matches(" ''")
                .to_owned(),
        )
    })
}

/// A Node fs error's message (`EACCES: permission denied, mkdir '<path>'`).
pub fn node_error(e: &std::io::Error, syscall: &str, path: &str) -> String {
    let (code, what) = match e.raw_os_error() {
        Some(1) => ("EPERM", "operation not permitted"),
        Some(2) => ("ENOENT", "no such file or directory"),
        Some(13) => ("EACCES", "permission denied"),
        Some(17) => ("EEXIST", "file already exists"),
        Some(20) => ("ENOTDIR", "not a directory"),
        Some(21) => ("EISDIR", "illegal operation on a directory"),
        Some(28) => ("ENOSPC", "no space left on device"),
        Some(30) => ("EROFS", "read-only file system"),
        _ => return format!("{e}, {syscall} '{path}'"),
    };
    format!("{code}: {what}, {syscall} '{path}'")
}

/// A lock file this process holds (`<file>.lock` with `{pid, startedAt, token}`), removed on drop
/// while it still holds this token.
pub struct Lock {
    path: PathBuf,
    token: String,
}

/// `createFileAtomic`: `text` created at `path` whole, unless it exists (`Some(false)`). A hard
/// link, unlike a rename, never replaces a file. `None` when it cannot write.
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

/// lock-file.ts `holderOf`: the holder's pid and token when the file parses by HolderSchema.
fn holder_of(path: &Path) -> Option<(f64, String)> {
    let held = crate::shared::formats::js_json::parse(&fs::read_to_string(path).ok()?).flatten()?;
    let map = held.as_object()?;
    let pid = map.get("pid")?.as_f64()?;
    let token = map.get("token")?.as_str()?;
    let uuid = |t: &str| {
        let b = t.as_bytes();
        let hex = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_hexdigit);
        b.len() == 36
            && [8, 13, 18, 23].iter().all(|&i| b[i] == b'-')
            && hex(0..8)
            && hex(9..13)
            && hex(14..18)
            && hex(19..23)
            && hex(24..36)
            && ((b'1'..=b'8').contains(&b[14]) && b"89abAB".contains(&b[19])
                || t == "00000000-0000-0000-0000-000000000000"
                || t == "ffffffff-ffff-ffff-ffff-ffffffffffff")
    };
    let valid = map.len() == 3
        && pid.fract() == 0.0
        && pid > 0.0
        && pid <= 9_007_199_254_740_991.0
        && map
            .get("startedAt")?
            .as_str()
            .is_some_and(crate::shared::formats::schema::iso_datetime)
        && uuid(token);
    valid.then(|| (pid, token.to_owned()))
}

impl Lock {
    /// lock-file.ts `take`: with an exclusive create, or over a dead holder's record, through the
    /// claim file `<path>.<its token>`. `Some(false)` while a live holder has it.
    fn take(path: &Path, token: &str) -> Option<bool> {
        let mine = crate::shared::formats::js_json::compact(
            &json!({"pid": std::process::id(), "startedAt": now_iso(), "token": token}),
        );
        if create_atomic(path, mine.as_bytes(), 0o666)? {
            return Some(true);
        }
        let Some((pid, held)) = holder_of(path) else {
            return Some(false);
        };
        if crate::shared::process::alive(pid) {
            return Some(false);
        }
        let claim = PathBuf::from(format!("{}.{held}", path.to_str()?));
        if !create_atomic(&claim, mine.as_bytes(), 0o666)? {
            return Some(false);
        }
        let taken = if holder_of(path).is_some_and(|(_, t)| t == held) {
            write_atomic(path, mine.as_bytes(), 0o666).map(|()| true)
        } else {
            Some(false)
        };
        let _ = fs::remove_file(&claim);
        taken
    }

    /// `withLockSync` / `withLock`'s wait for the lock file `path`: `tries` pauses of `pause_ms`,
    /// then `Err` (core's `busy()`). `None` when the file cannot be written.
    pub fn wait(path: &Path, tries: u32, pause_ms: u64) -> Option<Result<Lock, ()>> {
        let token = uuid()?;
        let mut attempt = 0;
        while !Lock::take(path, &token)? {
            if attempt >= tries {
                return Some(Err(()));
            }
            attempt += 1;
            std::thread::sleep(std::time::Duration::from_millis(pause_ms));
        }
        Some(Ok(Lock {
            path: path.to_path_buf(),
            token,
        }))
    }

    /// `file`'s lock, as `withFileLock` waits for it; a lock still held is `None`.
    pub(crate) fn take_file(file: &Path) -> Option<Lock> {
        Lock::wait(&PathBuf::from(format!("{}.lock", file.to_str()?)), 400, 5)?.ok()
    }

    /// The lock file `path` itself, as `withLock` takes the vault's `.mesa/lock`.
    fn take_at(path: PathBuf) -> Option<Lock> {
        Lock::wait(&path, 400, 5)?.ok()
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if holder_of(&self.path).is_some_and(|(_, t)| t == self.token) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// lock-file.ts `lockedBy`: `what` is locked by another mesa, with the file to delete.
pub fn locked_by(what: &str, lock: &Path, reason: &str) -> crate::cli::output::Failure {
    let message = format!(
        "{what} is locked by another mesa process ({}); retry, or delete that file if no mesa is running",
        lock.display()
    );
    crate::cli::output::Failure::new("locked", message).with(json!({"reason": reason}))
}

/// `f` while holding `file`'s lock, as `changeYaml` reads under it; `None` when it stays held or
/// cannot be taken.
/// `f` while holding `file`'s lock, as `changeYaml` reads under it; `None` when it stays held or
/// cannot be taken.
pub fn locked<R>(file: &Path, f: impl FnOnce() -> R) -> Option<R> {
    let _lock = Lock::take_file(file)?;
    Some(f())
}

/// `f` while holding the lock file `lock`; `None` when it stays held or cannot be taken.
pub fn locked_at<R>(lock: &Path, f: impl FnOnce() -> R) -> Option<R> {
    let _lock = Lock::take_at(lock.to_path_buf())?;
    Some(f())
}

/// `f` while holding the lock file `lock`, waited for as core's `withLock` waits: `Err(())` when it
/// stays held through `tries` pauses of `pause_ms` (core's `busy()`).
pub fn waited<R>(
    lock: &Path,
    tries: u32,
    pause_ms: u64,
    f: impl FnOnce() -> R,
) -> Option<Result<R, ()>> {
    Some(Lock::wait(lock, tries, pause_ms)?.map(|_lock| f()))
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

/// The object in `file`; empty when there is none, or it does not read as one.
pub fn read_object(file: &Path) -> Map<String, Value> {
    match read_json(file) {
        Some(Some(Value::Object(all))) => all,
        _ => Map::new(),
    }
}

/// What a change makes of a state file: the next value and a result, an error to give without
/// writing, or the original's to do.
pub enum Change<R, E> {
    Next(Value, R),
    /// The file removed (a change that returns undefined).
    Remove(R),
    Fail(E),
    Original,
}

/// `file` removed under its lock, no file being no failure.
pub fn remove(file: &Path) -> Option<()> {
    change_json::<(), ()>(file, |_| Change::Remove(()))?.ok()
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
    let _lock = Lock::take_file(file)?;
    let current = read_json(file)?;
    let (next, result) = match change(current.as_ref()) {
        Change::Next(next, result) => (next, result),
        Change::Remove(result) => {
            if file.exists() {
                fs::remove_file(file).ok()?;
            }
            return Some(Ok(result));
        }
        Change::Fail(error) => return Some(Err(error)),
        Change::Original => return None,
    };
    let text = format!("{}\n", crate::shared::formats::js_json::pretty(&next));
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

/// `change_json` for a file that holds an object (empty when it holds none): `change` edits it in
/// place, or gives `None` to leave the file as it was.
pub fn change_object<R>(
    file: &Path,
    change: impl FnOnce(&mut Map<String, Value>) -> Option<R>,
) -> Option<R> {
    change_json::<R, ()>(file, |current| {
        let mut all = current
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        match change(&mut all) {
            Some(result) => Change::Next(Value::Object(all), result),
            None => Change::Fail(()),
        }
    })?
    .ok()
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
