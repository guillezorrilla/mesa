//! packages/core/src/phone/serve/row-files.ts `watchRowFiles`: calls `changed` when a file a phone
//! row is read from changes (a hook event log, named; a session record; the phone's queue), and
//! when an output log does (named). Each folder is made first (0700) and watched alone, as Node's
//! fs.watch watches one; a folder that cannot be watched is left out.

use std::path::{Path, PathBuf};

use notify::event::{AccessKind, EventKind};
use notify::{Event, RecursiveMode, Watcher};

/// What changed: a session's hook event log, a session's output log, or another row file.
#[derive(Default)]
pub struct Change {
    pub hooked: Option<String>,
    pub logged: Option<String>,
}

/// The session whose `<id><ext>` file `name` is, if it is one.
fn session_of(name: &str, ext: &str) -> Option<String> {
    let id = name.strip_suffix(ext)?;
    crate::profile::context::is_session_id(id).then(|| id.to_owned())
}

/// `RECORD_FILE`: `<8 of [0-9a-z]>.json`.
fn record_file(name: &str) -> bool {
    session_of(name, ".json").is_some()
}

/// The watchers; dropping them stops the watch.
pub type Watching = Vec<notify::RecommendedWatcher>;

/// `watchRowFiles(paths, changed)`.
pub fn watch(
    events: &Path,
    sessions: &Path,
    queue: &Path,
    logs: &Path,
    changed: impl Fn(Change) + Clone + Send + 'static,
) -> Watching {
    let queue_name = queue
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_owned();
    type Read = Box<dyn Fn(&str) -> Option<Change> + Send>;
    let watched: Vec<(PathBuf, Read)> = vec![
        (
            events.into(),
            Box::new(|name| {
                Some(Change {
                    hooked: Some(session_of(name, ".jsonl")?),
                    logged: None,
                })
            }),
        ),
        (
            logs.into(),
            Box::new(|name| {
                Some(Change {
                    hooked: None,
                    logged: Some(session_of(name, ".log")?),
                })
            }),
        ),
        (
            sessions.into(),
            Box::new(|name| record_file(name).then(Change::default)),
        ),
        (
            queue.parent().map(Path::to_path_buf).unwrap_or_default(),
            Box::new(move |name| {
                (name == queue_name || name == crate::sessions::input::queue::TERMINAL)
                    .then(Change::default)
            }),
        ),
    ];
    let mut watchers = vec![];
    for (dir, read) in watched {
        let made = {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&dir)
        };
        let Some(real) = made.ok().and_then(|()| dir.canonicalize().ok()) else {
            continue;
        };
        let changed = changed.clone();
        let here = real.clone();
        let handler = move |event: notify::Result<Event>| {
            let Ok(event) = event else { return };
            // A change with no name (a rescan) may be any of them.
            if event.need_rescan() || event.paths.is_empty() {
                return changed(Change::default());
            }
            // On Linux opening a row to read it would wake the next board read.
            if matches!(event.kind, EventKind::Access(AccessKind::Open(_))) {
                return;
            }
            for path in &event.paths {
                // fs.watch on a folder reports its own entries only.
                if path.parent() != Some(here.as_path()) {
                    continue;
                }
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if let Some(change) = read(name) {
                    changed(change);
                }
            }
        };
        if let Ok(mut watcher) = notify::recommended_watcher(handler)
            && watcher.watch(&real, RecursiveMode::NonRecursive).is_ok()
        {
            watchers.push(watcher);
        }
    }
    watchers
}
