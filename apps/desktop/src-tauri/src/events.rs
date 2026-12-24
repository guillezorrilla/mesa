//! Watches the profile's hook event logs (`~/.mesa/<profile>/sessions/events/`, core's
//! profile/paths.ts) and tells the renderer on `sessions://changed`, so the board looks and
//! notifications deliver when a hook lands instead of on a short poll (#895). The same watch, over
//! the folders a file tree has open, tells it to look again on `files://changed/<id>`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use notify::{RecursiveMode, Watcher};
use tauri::Emitter;

/// Hooks come in bursts (a tool call's PostToolUse, then the next PreToolUse): one look for each.
const DEBOUNCE: Duration = Duration::from_millis(150);
/// The least time between two changes, so a working agent's PostToolUse per tool call gives about
/// one look a second, and a change still shows within a second (DEBOUNCE, GAP, DEBOUNCE).
const GAP: Duration = Duration::from_millis(700);

/// GAP for a tree: a file shows within a second of its change, the listing's own time included.
const FILES_GAP: Duration = Duration::from_millis(400);

/// The profile's hook event logs.
fn events_dir(home: &Path, profile: &str) -> PathBuf {
    crate::profile::profiles_dir(home)
        .join(profile)
        .join("sessions")
        .join("events")
}

/// `watch_all` of one folder, made first (0700, as core makes it) so a fresh profile is watched
/// before its first hook.
pub fn watch(
    dir: &Path,
    debounce: Duration,
    gap: Duration,
    changed: impl Fn() + Send + 'static,
) -> notify::Result<notify::RecommendedWatcher> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(notify::Error::io)?;
    watch_all(&[dir.to_path_buf()], debounce, gap, changed)
}

/// Calls `changed` once, `debounce` after the first change right in one of `dirs` of each burst and
/// at least `gap` after the last call, for as long as the returned watcher lives. A folder that is
/// gone is left out.
fn watch_all(
    dirs: &[PathBuf],
    debounce: Duration,
    gap: Duration,
    changed: impl Fn() + Send + 'static,
) -> notify::Result<notify::RecommendedWatcher> {
    let (tx, rx) = mpsc::channel::<()>();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        // An error (an FSEvents rescan) may hide a change: look anyway.
        if event.map_or(true, |e| !e.kind.is_access() && !only_locks(&e.paths)) {
            let _ = tx.send(());
        }
    })?;
    // Together: each folder added alone would start the stream again.
    let mut paths = watcher.paths_mut();
    for dir in dirs.iter().filter(|dir| dir.is_dir()) {
        paths.add(dir, RecursiveMode::NonRecursive)?;
    }
    paths.commit()?;
    std::thread::spawn(move || debounced(&rx, debounce, gap, changed));
    Ok(watcher)
}

/// Git's index lock, which every `git status` takes and drops: the index itself says what changed.
fn only_locks(paths: &[PathBuf]) -> bool {
    !paths.is_empty() && paths.iter().all(|path| path.ends_with("index.lock"))
}

/// The folders each open file tree watches, by the id its page gave it.
#[derive(Default)]
pub struct FileWatches {
    next: AtomicU32,
    open: Mutex<HashMap<String, notify::RecommendedWatcher>>,
}

/// Watches `folders` for a file tree: `files://changed/<id>` once per burst of changes in them.
#[tauri::command]
pub async fn files_watch(
    app: tauri::AppHandle,
    watches: tauri::State<'_, FileWatches>,
    folders: Vec<PathBuf>,
) -> Result<String, String> {
    let id = format!("w{}", watches.next.fetch_add(1, Ordering::Relaxed) + 1);
    let event = format!("files://changed/{id}");
    let watcher = watch_all(&folders, DEBOUNCE, FILES_GAP, move || {
        let _ = app.emit(&event, ());
    })
    .map_err(|e| e.to_string())?;
    watches.open.lock().unwrap().insert(id.clone(), watcher);
    Ok(id)
}

/// Ends a file tree's watch.
#[tauri::command]
pub async fn files_unwatch(
    watches: tauri::State<'_, FileWatches>,
    watch_id: String,
) -> Result<(), String> {
    let watcher = watches.open.lock().unwrap().remove(&watch_id);
    drop(watcher);
    Ok(())
}

/// One `changed` per burst: `debounce` after a burst's first change, whatever came meanwhile;
/// then `gap` before the next burst may start, its changes kept for it. Ends when every sender
/// is dropped (the watcher with it).
fn debounced(rx: &mpsc::Receiver<()>, debounce: Duration, gap: Duration, changed: impl Fn()) {
    while rx.recv().is_ok() {
        std::thread::sleep(debounce);
        while rx.try_recv().is_ok() {}
        changed();
        std::thread::sleep(gap);
    }
}

/// Starts the app's watcher on `profile`; it lives as long as the app. Without it the renderer's
/// fallback poll still looks.
pub fn start(app: &tauri::AppHandle, profile: &str) {
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    if !crate::profile::valid_name(profile) {
        return;
    }
    let handle = app.clone();
    match watch(
        &events_dir(Path::new(&home), profile),
        DEBOUNCE,
        GAP,
        move || {
            let _ = handle.emit("sessions://changed", ());
        },
    ) {
        // The app's lifetime: dropping it would stop the watch.
        Ok(watcher) => std::mem::forget(watcher),
        Err(error) => eprintln!("session events watcher unavailable: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;
    use std::time::Instant;

    #[test]
    fn a_burst_is_one_change_after_the_debounce() {
        let (tx, rx) = mpsc::channel();
        for _ in 0..5 {
            tx.send(()).unwrap();
        }
        drop(tx);
        let count = AtomicUsize::new(0);
        let start = Instant::now();
        debounced(&rx, Duration::from_millis(150), Duration::ZERO, || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert!(start.elapsed() >= Duration::from_millis(150));
    }

    #[test]
    fn a_steady_stream_is_one_change_per_gap() {
        let (tx, rx) = mpsc::channel();
        // A change every 50 ms for a second, as a working agent's hooks can come.
        let feeder = std::thread::spawn(move || {
            for _ in 0..20 {
                tx.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        let count = AtomicUsize::new(0);
        let start = Instant::now();
        debounced(&rx, DEBOUNCE, GAP, || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        feeder.join().unwrap();
        // One per DEBOUNCE + GAP (850 ms) of however long the stream took on this machine (a
        // loaded runner stretches the feeder's sleeps), plus the last burst: never one per change.
        let cycles = start.elapsed().as_millis() / (DEBOUNCE + GAP).as_millis() + 2;
        let seen = count.load(Ordering::SeqCst);
        assert!(
            seen as u128 <= cycles && seen < 20,
            "{seen} changes in {cycles} cycles"
        );
    }

    #[test]
    fn a_thousand_files_in_the_open_folders_are_one_change_and_a_closed_one_is_none() {
        let dir = std::env::temp_dir().join(format!("mesa-files-{}", std::process::id()));
        let (open, closed) = (dir.join("src"), dir.join("src/closed"));
        std::fs::create_dir_all(&closed).unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let folders = [dir.clone(), open.clone(), dir.join("gone")];
        // A debounce long enough for a loaded runner to write them all in it.
        let _watcher = watch_all(&folders, Duration::from_secs(2), GAP, move || {
            seen.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        // FSEvents may still tell of the folders just made.
        std::thread::sleep(Duration::from_secs(4));
        count.store(0, Ordering::SeqCst);
        std::fs::write(closed.join("a.ts"), "").unwrap();
        std::fs::write(dir.join("index.lock"), "").unwrap();
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(count.load(Ordering::SeqCst), 0);
        for n in 0..1000 {
            std::fs::write(open.join(format!("{n}.ts")), "").unwrap();
        }
        std::thread::sleep(Duration::from_secs(5));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn an_appended_hook_line_is_seen_within_a_second() {
        let dir = std::env::temp_dir().join(format!("mesa-events-{}", std::process::id()));
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let _watcher = watch(&dir, DEBOUNCE, GAP, move || {
            seen.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        // FSEvents starts delivering a moment after the stream is created.
        std::thread::sleep(Duration::from_millis(300));
        let start = Instant::now();
        std::fs::write(dir.join("aaaaaaaa.jsonl"), "{}\n").unwrap();
        while count.load(Ordering::SeqCst) == 0 && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let took = start.elapsed();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(took < Duration::from_secs(1), "first change after {took:?}");
    }
}
