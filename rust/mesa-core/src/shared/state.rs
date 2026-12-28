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

/// Only fixture ticks use a controlled schedule. Session leases and receipts use real time.
pub(crate) fn scheduler_now() -> i64 {
    #[cfg(debug_assertions)]
    if std::env::var_os("MESA_TEST_BIN").is_some()
        && let Ok(stamp) = std::env::var("MESA_TEST_TICK")
        && let Some(now) = crate::shared::formats::schema::iso_ms(&stamp)
    {
        return now;
    }
    now_ms()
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

/// `text` in a new temp file beside `path` (`.<name>.<uuid>.tmp`, which temp_files.rs clears away
/// when its writer was killed), flushed to disk with `sync`.
fn write_temp(path: &Path, text: &[u8], mode: u32, sync: bool) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    // Leave 42 bytes for the dots, UUID and tmp suffix on a 255-byte filesystem.
    let name = if name.len() > 213 { "mesa" } else { name };
    let temp = path.with_file_name(format!(".{name}.{}.tmp", uuid()?));
    let written = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&temp)
        .and_then(|mut file| {
            file.write_all(text)?;
            if sync { file.sync_all() } else { Ok(()) }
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
    let temp = write_temp(path, text, mode, true).ok_or_else(|| {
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

/// `read` tried again, for about a second, while the system is short of something for a moment (open
/// files, memory): that says nothing about the file.
pub(crate) fn steady<T>(mut read: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    // EINTR, ENOMEM, ENFILE, EMFILE, and EAGAIN on a Mac and on Linux.
    let passes = |e: &std::io::Error| matches!(e.raw_os_error(), Some(4 | 12 | 23 | 24 | 35 | 11));
    for pause in [5, 20, 50, 100, 200, 300, 400] {
        match read() {
            Err(e) if passes(&e) => std::thread::sleep(std::time::Duration::from_millis(pause)),
            done => return done,
        }
    }
    read()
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

/// The token of the lock at `path` when its holder is dead. A lock is linked whole and not synced, so
/// an empty one is what a power loss left; a minute's age rules out one still being written.
fn dead_holder(path: &Path) -> Option<String> {
    if let Some((pid, token)) = holder_of(path) {
        return (!crate::shared::process::alive(pid)).then_some(token);
    }
    let meta = fs::symlink_metadata(path).ok()?;
    let old = meta.modified().ok()?.elapsed().ok()?.as_secs() >= 60;
    (meta.is_file() && meta.len() == 0 && old).then(|| "empty".to_owned())
}

/// How many pauses of 5 ms `withFileLock` waits for.
const FILE_TRIES: u32 = 400;

/// A lock file this process holds (`<file>.lock` with `{pid, startedAt, token}`), removed on drop
/// while it still holds this token.
pub struct Lock {
    path: PathBuf,
    token: String,
}

/// `createFileAtomic`: `text` created at `path` whole, unless it exists (`Some(false)`). A hard
/// link, unlike a rename, never replaces a file. `None` when it cannot write.
pub fn create_atomic(path: &Path, text: &[u8], mode: u32) -> Option<bool> {
    create(path, text, mode, true)
}

fn create(path: &Path, text: &[u8], mode: u32, sync: bool) -> Option<bool> {
    let temp = write_temp(path, text, mode, sync)?;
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
    let valid = map.len() == 3
        && pid.fract() == 0.0
        && pid > 0.0
        && pid <= 9_007_199_254_740_991.0
        && map
            .get("startedAt")?
            .as_str()
            .is_some_and(crate::shared::formats::schema::iso_datetime)
        && is_uuid(token);
    valid.then(|| (pid, token.to_owned()))
}

/// Whether `t` is a UUID, as zod's `uuid()` reads one.
pub(crate) fn is_uuid(t: &str) -> bool {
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
}

impl Lock {
    /// lock-file.ts `take`: with an exclusive create, or over a dead holder's record, through the
    /// claim file `<path>.<its token>`. `Some(false)` while a live holder has it, who is looked at
    /// first: hundreds that wait must not write to the disk the holder needs. A lock says who runs
    /// now, so it is not flushed to disk.
    fn take(path: &Path, token: &str) -> Option<bool> {
        let mine = crate::shared::formats::js_json::compact(
            &json!({"pid": std::process::id(), "startedAt": now_iso(), "token": token}),
        );
        if fs::symlink_metadata(path).is_err() && create(path, mine.as_bytes(), 0o666, false)? {
            return Some(true);
        }
        let Some(held) = dead_holder(path) else {
            return Some(false);
        };
        let claim = PathBuf::from(format!("{}.{held}", path.to_str()?));
        // Taken as a lock is, as whoever claimed it may have been killed too.
        if !Lock::take(&claim, token)? {
            return Some(false);
        }
        let taken = if dead_holder(path).is_some_and(|now| now == held) {
            // Through the end whatever fails: a claim left here would hold the lock for good.
            write_temp(path, mine.as_bytes(), 0o666, false)
                .and_then(|mine| fs::rename(&mine, path).ok())
                .map(|()| true)
        } else {
            Some(false)
        };
        let _ = fs::remove_file(&claim);
        taken
    }

    /// `withLockSync` / `withLock`'s wait for the lock file `path`: as long as `tries` pauses of
    /// `pause_ms`, each longer than the last up to 50 ms, then `Err` (core's `busy()`). `None` when
    /// the file cannot be written.
    pub fn wait(path: &Path, tries: u32, pause_ms: u64) -> Option<Result<Lock, ()>> {
        let token = uuid()?;
        let mut left = u64::from(tries) * pause_ms;
        let mut pause = pause_ms;
        while !Lock::take(path, &token)? {
            if left == 0 {
                return Some(Err(()));
            }
            let now = pause.min(left);
            std::thread::sleep(std::time::Duration::from_millis(now));
            left -= now;
            pause = (pause + pause / 2 + 1).min(pause_ms.max(50));
        }
        Some(Ok(Lock {
            path: path.to_path_buf(),
            token,
        }))
    }

    /// `file`'s lock, as `withFileLock` waits for it; a lock still held is `None`.
    pub(crate) fn take_file(file: &Path) -> Option<Lock> {
        Lock::wait_file(file, FILE_TRIES)?.ok()
    }

    /// `take_file` that waits for `tries` pauses: `Err` while another process holds it.
    pub(crate) fn wait_file(file: &Path, tries: u32) -> Option<Result<Lock, ()>> {
        Lock::wait(&PathBuf::from(format!("{}.lock", file.to_str()?)), tries, 5)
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

/// A disposable cache. Only discard malformed JSON if it is still broken under the lock.
pub(crate) fn read_json_cache(file: &Path) -> Option<Value> {
    if let Some(value) = read_json(file) {
        return value;
    }
    let _lock = Lock::wait_file(file, 0)?.ok()?;
    let bytes = fs::read(file).ok()?;
    serde_json::from_slice(&bytes).ok().or_else(|| {
        let _ = fs::remove_file(file);
        None
    })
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
    changed(file, FILE_TRIES, change)
}

/// `change_json` for a look that has something to save: `None` at once while another process holds
/// the lock, and the next look saves it.
pub fn change_json_now<R, E>(
    file: &Path,
    change: impl FnOnce(Option<&Value>) -> Change<R, E>,
) -> Option<Result<R, E>> {
    changed(file, 0, change)
}

fn changed<R, E>(
    file: &Path,
    tries: u32,
    change: impl FnOnce(Option<&Value>) -> Change<R, E>,
) -> Option<Result<R, E>> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(file.parent()?)
        .ok()?;
    let _lock = Lock::wait_file(file, tries)?.ok()?;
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

    /// The file's own way to a lock: held by process `pid`.
    fn held_by(lock: &Path, pid: u32) {
        let held = json!({"pid": pid, "startedAt": now_iso(), "token": uuid().unwrap()});
        fs::write(lock, held.to_string()).unwrap();
    }

    #[test]
    fn waiting_for_a_live_holder_writes_nothing() {
        use std::os::unix::fs::MetadataExt;
        let dir = std::env::temp_dir().join(format!("mesa-wait-{}", uuid().unwrap()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("usage.json");
        held_by(&dir.join("usage.json.lock"), std::process::id());
        // A file made or removed in it, though gone again, changes the folder's time.
        let changed = || {
            let meta = fs::metadata(&dir).unwrap();
            (meta.mtime(), meta.mtime_nsec())
        };
        let before = changed();
        let started = std::time::Instant::now();
        assert!(Lock::wait_file(&file, 60).unwrap().is_err());
        assert_eq!(changed(), before);
        assert!(started.elapsed().as_millis() >= 300);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_lock_a_power_loss_left_empty_is_taken_over() {
        let dir = std::env::temp_dir().join(format!("mesa-empty-{}", uuid().unwrap()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("usage.json");
        let lock = fs::File::create(dir.join("usage.json.lock")).unwrap();
        assert!(Lock::wait_file(&file, 0).unwrap().is_err());
        let hour = std::time::Duration::from_secs(3600);
        lock.set_modified(std::time::SystemTime::now() - hour)
            .unwrap();
        drop(Lock::wait_file(&file, 0).unwrap().unwrap());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_takeover_killed_halfway_is_taken_over() {
        let dir = std::env::temp_dir().join(format!("mesa-claim-{}", uuid().unwrap()));
        fs::create_dir_all(&dir).unwrap();
        let lock = dir.join("usage.json.lock");
        held_by(&lock, i32::MAX as u32);
        let (_, token) = holder_of(&lock).unwrap();
        held_by(
            &dir.join(format!("usage.json.lock.{token}")),
            i32::MAX as u32,
        );
        drop(
            Lock::wait_file(&dir.join("usage.json"), 0)
                .unwrap()
                .unwrap(),
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn many_at_one_lock_are_in_it_one_at_a_time_and_a_dead_holder_holds_none_back() {
        let dir = std::env::temp_dir().join(format!("mesa-many-{}", uuid().unwrap()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("count.json");
        // No process has this number: macOS and Linux number them far lower.
        held_by(&dir.join("count.json.lock"), i32::MAX as u32);
        let inside = std::sync::atomic::AtomicU32::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..25 {
                        let lock = Lock::wait_file(&file, 6000).unwrap().unwrap();
                        assert_eq!(inside.fetch_add(1, std::sync::atomic::Ordering::SeqCst), 0);
                        std::thread::yield_now();
                        inside.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        drop(lock);
                    }
                });
            }
        });
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_passing_trouble_is_tried_again_and_a_lasting_one_is_told() {
        let mut tries = 0;
        let read = steady(|| {
            tries += 1;
            match tries {
                1 | 2 => Err(std::io::Error::from_raw_os_error(24)),
                _ => Ok("read"),
            }
        });
        assert_eq!((read.unwrap(), tries), ("read", 3));
        let mut tries = 0;
        let read = steady(|| {
            tries += 1;
            Err::<(), _>(std::io::Error::from_raw_os_error(2))
        });
        assert_eq!((read.is_err(), tries), (true, 1));
    }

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
