//! packages/core/src/phone/serve/watches.ts `sessionWatches`: the sessions a phone watches (the
//! `watch` call) and the pushes that keep it current. A change to a session's files, or a write
//! to its agent's transcript, reads its detail again and sends it when it differs from the last
//! push, at most once every PUSH_GAP_MS; an output log's change pushes a terminal's lines, or what
//! the window printed to a watch that takes its stream. A watch not asked again within WATCH_MS
//! lapses. Each push waits on a thread of its own.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use notify::{RecursiveMode, Watcher};
use serde_json::{Value, json};

/// A change comes in a burst of writes: one read for each burst.
const DEBOUNCE_MS: i64 = 200;
/// The least time between two pushes of one session.
const PUSH_GAP_MS: i64 = 500;
/// How long a stream gathers what a window prints before it goes out.
const STREAM_MS: u64 = 50;
/// rpc.ts WATCH_MS.
pub const WATCH_MS: i64 = 120_000;
/// output-log.ts STREAM_BYTES: more than this since the last look skips to the end.
const STREAM_BYTES: u64 = 256 * 1024;

#[derive(Default)]
struct Watch {
    /// Which ask made it, so a push for an ended watch is dropped.
    serial: u64,
    until: i64,
    replies: Option<u64>,
    sent: (Option<String>, Option<String>),
    pushed_at: i64,
    pending: bool,
    again: bool,
    terminal: Option<bool>,
    stream: bool,
    at: Option<u64>,
    streaming: bool,
    transcript: Option<notify::RecommendedWatcher>,
    cache: crate::sessions::native::transcript::Cache,
}

type Read = Box<dyn Fn(&str, Option<u64>, bool) -> Option<Value> + Send + Sync>;
type FileOf = Box<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
type Held = Mutex<(HashMap<String, Watch>, u64)>;

/// What the watches read and where they send.
pub struct Deps {
    /// Session `id` as a watch pushes it (`readWatched`).
    pub read: Read,
    /// Session `id`'s output log.
    pub log: FileOf,
    /// Session `id`'s agent transcript, which says what it is doing now.
    pub transcript: FileOf,
    pub send: Box<dyn Fn(Value) + Send + Sync>,
    pub now: fn() -> i64,
}

#[derive(Clone)]
pub struct Watches(Arc<(Held, Deps)>);

impl Watches {
    pub fn new(deps: Deps) -> Watches {
        Watches(Arc::new((Mutex::default(), deps)))
    }

    fn with<R>(&self, f: impl FnOnce(&mut HashMap<String, Watch>, &mut u64) -> R) -> R {
        let mut held = self.0.0.lock().unwrap_or_else(|e| e.into_inner());
        let (map, serial) = &mut *held;
        f(map, serial)
    }

    fn deps(&self) -> &Deps {
        &self.0.1
    }

    /// `live`: the watch's serial while it has not lapsed; a lapsed one ends.
    fn live(map: &mut HashMap<String, Watch>, id: &str, now: i64) -> Option<u64> {
        if map.get(id).is_some_and(|w| w.until < now) {
            map.remove(id);
        }
        map.get(id).map(|w| w.serial)
    }

    /// Answers `watch` (subscribe, or ask again before it lapses) and `unwatch`.
    pub fn answer(&self, asked: &Value) -> Value {
        let id = asked["id"].as_str().unwrap_or_default().to_owned();
        let now = (self.deps().now)();
        if asked["method"] == "unwatch" {
            self.with(|map, _| map.remove(&id));
            return json!({});
        }
        let wants_transcript = self.with(|map, serial| {
            Self::live(map, &id, now);
            let watch = map.entry(id.clone()).or_insert_with(|| {
                *serial += 1;
                Watch {
                    serial: *serial,
                    ..Watch::default()
                }
            });
            watch.until = now + WATCH_MS;
            // A watch asked without `replies` or `stream` keeps what an earlier ask set.
            watch.replies = asked["replies"].as_u64().or(watch.replies);
            watch.stream = asked["stream"].as_bool().unwrap_or(watch.stream);
            watch.transcript.is_none()
        });
        if wants_transcript && let Some(file) = (self.deps().transcript)(&id) {
            let me = self.clone();
            let changed_id = id.clone();
            let watcher =
                notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                    if event.is_ok_and(|e| !e.kind.is_access()) {
                        me.schedule(&changed_id);
                    }
                });
            if let Ok(mut watcher) = watcher
                && watcher.watch(&file, RecursiveMode::NonRecursive).is_ok()
            {
                self.with(|map, _| {
                    if let Some(w) = map.get_mut(&id) {
                        w.transcript = Some(watcher);
                    }
                });
            }
        }
        json!({})
    }

    /// Whether a phone watches any session now.
    pub fn any(&self) -> bool {
        let now = (self.deps().now)();
        self.with(|map, _| {
            map.retain(|_, w| w.until >= now);
            !map.is_empty()
        })
    }

    /// Session `id`'s files changed, or every watched one's with no id.
    pub fn changed(&self, id: Option<&str>) {
        let ids = match id {
            Some(id) => vec![id.to_owned()],
            None => self.with(|map, _| map.keys().cloned().collect()),
        };
        for id in ids {
            self.schedule(&id);
        }
    }

    /// Session `id`'s output log changed: a watch that takes its stream gets what it printed,
    /// and otherwise a terminal's output is pushed while an agent's waits.
    pub fn logged(&self, id: &str) {
        let now = (self.deps().now)();
        let (stream, terminal) = self.with(|map, _| {
            Self::live(map, id, now);
            map.get(id)
                .map_or((false, None), |w| (w.stream, w.terminal))
        });
        if stream {
            self.stream(id);
        } else if terminal != Some(false) {
            self.schedule(id);
        }
    }

    /// Ends every watch and stops watching their transcripts, as the listener stops.
    pub fn close(&self) {
        self.with(|map, _| map.clear());
    }

    /// The phone read session `id`'s screen up to byte `at` of its log.
    pub fn seek(&self, id: &str, at: u64) {
        let now = (self.deps().now)();
        self.with(|map, _| {
            if Self::live(map, id, now).is_some()
                && let Some(w) = map.get_mut(id)
            {
                w.at = Some(at);
            }
        });
    }

    fn schedule(&self, id: &str) {
        let now = (self.deps().now)();
        let waited = self.with(|map, _| {
            let serial = Self::live(map, id, now)?;
            let watch = map.get_mut(id)?;
            if watch.pending {
                watch.again = true;
                return None;
            }
            watch.pending = true;
            Some((serial, DEBOUNCE_MS.max(watch.pushed_at + PUSH_GAP_MS - now)))
        });
        let Some((serial, wait)) = waited else {
            return;
        };
        let (me, id) = (self.clone(), id.to_owned());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(wait.max(0) as u64));
            me.push(&id, serial);
            let again = me.with(|map, _| {
                let w = map.get_mut(&id).filter(|w| w.serial == serial)?;
                w.pending = false;
                Some(std::mem::take(&mut w.again))
            });
            if again == Some(true) {
                me.schedule(&id);
            }
        });
    }

    fn push(&self, id: &str, serial: u64) {
        let now = (self.deps().now)();
        let asked = self.with(|map, _| {
            Self::live(map, id, now)?;
            let w = map.get_mut(id).filter(|w| w.serial == serial)?;
            Some((w.replies, w.stream, std::mem::take(&mut w.cache)))
        });
        let Some((replies, stream, mut cache)) = asked else {
            return;
        };
        let next = cache.during(|| (self.deps().read)(id, replies, stream));
        let now = (self.deps().now)();
        let changed = self.with(|map, _| {
            Self::live(map, id, now)?;
            let w = map.get_mut(id).filter(|w| w.serial == serial)?;
            w.pushed_at = now;
            let next = next?;
            w.cache = cache;
            w.terminal = Some(next.get("output").is_some());
            let text = |k: &str| next.get(k).map(crate::shared::formats::js_json::compact);
            let (detail, output) = (text("detail"), text("output"));
            let mut changed = json!({"id": id});
            if detail.is_some() && detail != w.sent.0 {
                changed["detail"] = next["detail"].clone();
            }
            if output.is_some() && output != w.sent.1 {
                changed["output"] = next["output"].clone();
            }
            w.sent = (detail, output);
            (changed.as_object().is_some_and(|c| c.len() > 1)).then_some(changed)
        });
        if let Some(changed) = changed {
            (self.deps().send)(changed);
        }
    }

    fn stream(&self, id: &str) {
        let serial = self.with(|map, _| {
            let w = map.get_mut(id)?;
            if w.streaming {
                return None;
            }
            w.streaming = true;
            Some(w.serial)
        });
        let Some(serial) = serial else {
            return;
        };
        let (me, id) = (self.clone(), id.to_owned());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(STREAM_MS));
            let now = (me.deps().now)();
            let sent = me.with(|map, _| {
                let w = map.get_mut(&id).filter(|w| w.serial == serial)?;
                w.streaming = false;
                Self::live(map, &id, now).map(|_| map[&id].at)
            });
            let Some(sent) = sent else {
                return;
            };
            let Some(next) = (me.deps().log)(&id).and_then(|log| since(&log, sent)) else {
                return;
            };
            let to = next["to"].as_u64();
            me.with(|map, _| {
                if let Some(w) = map.get_mut(&id) {
                    w.at = to;
                }
            });
            if sent.is_some() && to != sent {
                (me.deps().send)(json!({"id": id, "stream": next}));
            }
        });
    }
}

/// output-log.ts `outputSince`: what the window printed since byte `from` of its log, up to
/// the last whole character; with no `from`, a log cut below it, or more than STREAM_BYTES
/// new, it skips to the end with no data. `None` when the log cannot be read.
pub fn since(log: &std::path::Path, from: Option<u64>) -> Option<Value> {
    use std::io::{Read, Seek, SeekFrom};
    let size = std::fs::metadata(log).map_or(0, |m| m.len());
    let Some(from) = from.filter(|f| size > *f && size - f <= STREAM_BYTES) else {
        return Some(json!({"from": size, "to": size, "data": ""}));
    };
    let mut file = std::fs::File::open(log).ok()?;
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = vec![0; (size - from) as usize];
    file.read_exact(&mut bytes).ok()?;
    bytes.truncate(whole_characters(&bytes));
    let to = from + bytes.len() as u64;
    Some(json!({"from": from, "to": to, "data": String::from_utf8_lossy(&bytes)}))
}

/// `wholeCharacters`: the length up to the last whole UTF-8 character.
fn whole_characters(bytes: &[u8]) -> usize {
    for at in (bytes.len().saturating_sub(4)..bytes.len()).rev() {
        let byte = bytes[at];
        if byte & 0xc0 == 0x80 {
            continue;
        }
        let length = match byte {
            0xf0.. => 4,
            0xe0.. => 3,
            0xc0.. => 2,
            _ => 1,
        };
        return if bytes.len() - at < length {
            at
        } else {
            bytes.len()
        };
    }
    bytes.len()
}

#[cfg(test)]
mod transcript;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_stops_before_a_cut_character() {
        assert_eq!(whole_characters("ab".as_bytes()), 2);
        assert_eq!(whole_characters(&"aé".as_bytes()[..2]), 1);
        assert_eq!(whole_characters("aé".as_bytes()), 3);
        let dir = std::env::temp_dir().join(format!("mesa-since-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("s.log");
        std::fs::write(&log, "hello wor").unwrap();
        assert_eq!(
            since(&log, None).unwrap(),
            json!({"from": 9, "to": 9, "data": ""})
        );
        assert_eq!(
            since(&log, Some(6)).unwrap(),
            json!({"from": 6, "to": 9, "data": "wor"})
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
