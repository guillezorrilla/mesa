//! packages/core/src/phone/serve/listen.ts `servePhone` and `listen`: the Mac's listener holds
//! the pairing's socket to the broker, answers each request (phone/answer/mod.rs), and runs until the
//! broker no longer holds the pairing, which it then forgets here too; the process is otherwise
//! stopped by a signal, as the CLI passes no stop. One runs per profile (the lock), marked as the
//! profile's listener with its version (phone-listener.json).

pub mod direct;
pub mod queue;
pub mod row_files;
pub mod rows;
pub mod watches;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data};
use crate::phone::pair::allowed;
use crate::phone::protocol::mailbox::{End, Event, Mailbox};
use crate::phone::serve::watches::Watches;
use crate::profile::managed::rules;

/// How long a look stays good with no change seen, and how often a watching phone gets one.
const FALLBACK_MS: i64 = 15_000;
/// Changes come in bursts: one look for each.
const DEBOUNCE_MS: i64 = 200;
/// The least time between two looks the loop starts.
const GAP_MS: i64 = 2500;
/// How long one wait of a rest lasts.
const WAIT_MS: i64 = 250;
/// The first wait before dialing the broker again, doubled at each miss.
const RETRY_MS: i64 = 2000;
/// The longest wait between tries to reach the broker.
const BACKOFF_MS: i64 = 60_000;
/// A socket can die without a close: the listener dials again this often, and after a sleep.
const REDIAL_MS: i64 = 5 * 60_000;
/// A wait that ran this much longer than asked means the Mac slept.
const WOKE_MS: i64 = 30_000;
/// rpc.ts WATCH_MS: how long one `sessions` request keeps updates coming.
const WATCH_MS: i64 = 120_000;

/// What the socket's events and the watched files tell the loop.
#[derive(Default)]
struct Live {
    open: AtomicBool,
    misses: AtomicU32,
    /// Changes heard in the row files; the loop's rest ends when it moves.
    heard: AtomicU64,
    watch_until: AtomicI64,
    /// The rows the phone last listed, while it watches.
    listed: Mutex<Option<Vec<Value>>>,
    /// The look and asks every call shares (listen.ts `board`, `keptAsks`).
    kept: crate::phone::serve::rows::Kept,
}

impl Live {
    /// What the rest compares: changes heard, and prompts not read yet.
    fn heard(&self) -> u64 {
        self.heard.load(SeqCst) + self.kept.nudges.load(SeqCst)
    }
}

fn now() -> i64 {
    crate::shared::state::now_ms()
}

/// `servePhone` for a confirmed pairing `kept` (macPairing), from the lock on.
pub fn serve(call: &Call, profile: &str, kept: &Value) -> Option<ExitCode> {
    let json = call.json;
    let text = |k: &str| kept[k].as_str();
    let (broker, id, token) = (text("broker")?, text("pairingId")?, text("macToken")?);
    let url = format!("{broker}{}", crate::phone::pair::at(id));
    if !(broker.starts_with("http://") || broker.starts_with("https://"))
        || !crate::phone::pair::plain_url(&url)
    {
        return Some(fail(
            json,
            "internal",
            &format!("the pairing's broker {broker} is no plain URL"),
        ));
    }
    // No failure: the system starts a failed listener again.
    let ended = |why: &Failure| {
        let data = json!({"pairingId": id, "ended": "managed"});
        Some(say_data(json, &data, &format!("stopped: {}", why.message)))
    };
    if let Some(why) = rules::ends(allowed(broker)) {
        return ended(&why);
    }
    let root = PathBuf::from(crate::profile::context::path(call, "root")?);
    let lock_path = root.join("phone-listener.lock");
    let Ok(_lock) = crate::shared::state::Lock::wait(&lock_path, 0, 5)? else {
        return Some(fail(
            json,
            "locked",
            "a phone listener already runs for this profile",
        ));
    };
    // listener.ts markRunning.
    let running = json!({"pid": std::process::id(), "version": crate::cli::table::table().version});
    crate::shared::state::write_atomic(
        &root.join("phone-listener.json"),
        crate::shared::formats::js_json::compact(&running).as_bytes(),
        0o600,
    )?;
    let (seal, open) =
        match crate::phone::protocol::seal::mac_keys(text("privateKey")?, text("phoneKey")?, id) {
            Ok(keys) => keys,
            Err(message) => return Some(fail(json, "internal", &message)),
        };
    let seq = |k: &str| kept[k].as_f64().map(|n| n as u64);
    let end = End {
        broker: broker.to_owned(),
        pairing_id: id.to_owned(),
        token: token.to_owned(),
        seal,
        open,
        sent_seq: seq("sentSeq")?,
        taken_seq: seq("takenSeq")?,
    };
    let paths = Paths {
        events: crate::profile::context::path(call, "events")?.into(),
        sessions: crate::profile::context::path(call, "sessions")?.into(),
        logs: crate::profile::context::path(call, "logs")?.into(),
        queue: root.join("phone-queue.json"),
    };
    match listen(call, profile, end, &paths) {
        Ok(Some(why)) => ended(&why),
        Ok(None) => Some(say_data(
            json,
            &json!({"pairingId": id, "ended": "unpaired"}),
            &format!("the pairing {id} ended; stopped"),
        )),
        Err(message) => Some(fail(json, "internal", &message)),
    }
}

struct Paths {
    events: PathBuf,
    sessions: PathBuf,
    logs: PathBuf,
    queue: PathBuf,
}

/// `keepTaken`'s chain: each seq kept in order, over the pairing kept now.
fn keep_taken(profile: &str, pairing_id: &str, seq: u64) -> Result<(), String> {
    let kept = match crate::profile::keyed::pairing(profile) {
        None => {
            return Err(crate::shared::keychain::said(
                "the Keychain could not be read",
            ));
        }
        Some(read) => read?,
    };
    let Some(kept) = kept else { return Ok(()) };
    let older = kept["takenSeq"].as_f64().is_some_and(|t| (t as u64) < seq);
    if kept["pairingId"] != pairing_id || !older {
        return Ok(());
    }
    let mut next: Map<String, Value> = crate::phone::pair::kept_fields(&kept);
    next.insert("takenSeq".into(), json!(seq));
    let text = crate::shared::formats::js_json::compact(&Value::Object(next));
    match crate::shared::keychain::set(&format!("mesa.{profile}.phone"), "pairing", &text) {
        None => Err(crate::shared::keychain::said(
            "the Keychain could not be written",
        )),
        Some(done) => done,
    }
}

/// Answers the phone until its pairing ended, or for the rule that ends it.
fn listen(call: &Call, profile: &str, end: End, paths: &Paths) -> Result<Option<Failure>, String> {
    let pairing_id = end.pairing_id.clone();
    let (broker, token) = (end.broker.clone(), end.token.clone());
    let live = Arc::new(Live::default());

    // shortcut: a Keychain write that fails ends the original with an unhandled rejection; here
    // the chain stops writing and the failure ends the listener at its next turn.
    let (taken_tx, taken_rx) = channel::<u64>();
    let failed = Arc::new(Mutex::new(None::<String>));
    let saver = {
        let (profile, id, failed) = (profile.to_owned(), pairing_id.clone(), failed.clone());
        std::thread::spawn(move || {
            for seq in taken_rx {
                if failed.lock().is_ok_and(|f| f.is_some()) {
                    continue;
                }
                if let Err(message) = keep_taken(&profile, &id, seq)
                    && let Ok(mut f) = failed.lock()
                {
                    *f = Some(message);
                }
            }
        })
    };

    let mailbox_slot: Arc<Mutex<Option<Mailbox>>> = Arc::default();
    // A watched session is read with the listener's look: its replies and output are new now.
    let watches = {
        let (read_live, read_call, slot) = (live.clone(), call.clone(), mailbox_slot.clone());
        let (log_call, file_call) = (call.clone(), call.clone());
        crate::phone::serve::watches::Watches::new(crate::phone::serve::watches::Deps {
            read: Box::new(move |id, replies, stream| {
                crate::phone::answer::detail::watched(
                    &read_call,
                    &read_live.kept,
                    id,
                    replies,
                    stream,
                )
            }),
            log: Box::new(move |id| {
                crate::profile::context::path(&log_call, "logs")
                    .map(|d| std::path::Path::new(&d).join(format!("{id}.log")))
            }),
            transcript: Box::new(move |id| crate::phone::answer::detail::chat_file(&file_call, id)),
            send: Box::new(move |watched| {
                if let Some(mailbox) = slot.lock().ok().and_then(|m| m.clone()) {
                    let update = json!({"kind": "update", "rows": [], "gone": [], "order": [], "watched": [watched]});
                    let _ = mailbox.send_after_frame(&update);
                }
            }),
            now,
        })
    };
    let direct_port: Arc<std::sync::OnceLock<u16>> = Arc::default();
    let on = {
        let (live, slot, taken_tx) = (live.clone(), mailbox_slot.clone(), Mutex::new(taken_tx));
        let port = direct_port.clone();
        let watches = watches.clone();
        let call = call.clone();
        move |event: Event| match event {
            Event::Ready => {
                live.open.store(true, SeqCst);
                live.misses.store(0, SeqCst);
            }
            Event::Closed => {
                if !live.open.load(SeqCst) {
                    live.misses.fetch_add(1, SeqCst);
                }
                live.open.store(false, SeqCst);
            }
            Event::Taken(seq) => {
                let _ = taken_tx.lock().map(|tx| tx.send(seq));
            }
            Event::Message(message) => {
                let Some(mailbox) = slot.lock().ok().and_then(|m| m.clone()) else {
                    return;
                };
                match message["kind"].as_str() {
                    // listen.ts answers a watch with no await, so before the frame's ack.
                    Some("request")
                        if matches!(
                            message["call"]["method"].as_str(),
                            Some("watch" | "unwatch")
                        ) =>
                    {
                        let result = watches.answer(&message["call"]);
                        let _ = mailbox.send(
                            &json!({"kind": "response", "id": message["id"], "result": result}),
                        );
                    }
                    Some("request") => {
                        let (live, call, watches) = (live.clone(), call.clone(), watches.clone());
                        std::thread::spawn(move || {
                            respond(&call, &live, &watches, &mailbox, &message);
                        });
                    }
                    // The phone asks where the direct socket is; none when it did not start.
                    Some("direct") => {
                        let answer = match port.get() {
                            Some(port) => json!({"kind": "direct", "port": port,
                                "hosts": crate::phone::serve::direct::hosts()}),
                            None => json!({"kind": "direct"}),
                        };
                        let _ = mailbox.send(&answer);
                    }
                    _ => {}
                }
            }
        }
    };
    let mailbox = Mailbox::new(end, now, on);
    *mailbox_slot.lock().map_err(|_| "poisoned")? = Some(mailbox.clone());
    // A direct socket that does not start leaves the phone on the relay until the next serve.
    let direct = crate::phone::serve::direct::listen(&mailbox);
    if let Some(server) = &direct {
        let _ = direct_port.set(server.port);
    }

    let watching = {
        let (live, watches) = (live.clone(), watches.clone());
        crate::phone::serve::row_files::watch(
            &paths.events,
            &paths.sessions,
            &paths.queue,
            &paths.logs,
            move |change| {
                // An output log is no row's: it pushes a watched terminal, never a look.
                if let Some(id) = &change.logged {
                    return watches.logged(id);
                }
                watches.changed(change.hooked.as_deref());
                if let Some(id) = &change.hooked {
                    live.kept.forget(id);
                }
                live.kept.stale();
                live.heard.fetch_add(1, SeqCst);
            },
        )
    };

    let rest = |ms: i64, on_change: bool, seen: u64| {
        // By the clock: on a busy Mac each short sleep runs over, and the sum far over.
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(ms as u64) {
            if on_change && live.heard() != seen {
                return;
            }
            std::thread::sleep(Duration::from_millis(WAIT_MS.min(ms) as u64));
        }
    };
    let still_paired = || -> Result<bool, String> {
        let path = crate::phone::pair::at(&pairing_id);
        match crate::phone::pair::call(&broker, "GET", &path, &token, None) {
            Some(Err(e)) if e.gone() => {
                crate::phone::pair::forget(profile, &pairing_id).unwrap_or(Ok(()))?;
                Ok(false)
            }
            _ => Ok(true),
        }
    };

    let mut dialed_at = 0;
    let mut slept = false;
    let ended = loop {
        if let Some(message) = failed.lock().ok().and_then(|f| f.clone()) {
            break Err(message);
        }
        if live.misses.load(SeqCst) > 0 {
            match still_paired() {
                Err(message) => break Err(message),
                Ok(false) => break Ok(None),
                Ok(true) => {}
            }
        }
        if let Some(why) = rules::ends(allowed(&broker)) {
            break Ok(Some(why));
        }
        if live.open.load(SeqCst) && (slept || now() - dialed_at > REDIAL_MS) {
            mailbox.close();
            live.open.store(false, SeqCst);
        }
        if !live.open.load(SeqCst) {
            dialed_at = now();
            mailbox.connect();
        }
        let seen = live.heard();
        watch(call, &live, &mailbox);
        // A look first, so a watched session's row is pushed as the board has it now.
        if watches.any() {
            let _ = live.kept.board(call);
        }
        watches.changed(None);
        deliver(call, &live);
        let rest_at = now();
        let misses = live.misses.load(SeqCst);
        let longest = if misses > 0 {
            (RETRY_MS * 2_i64.pow(misses.min(16))).min(BACKOFF_MS)
        } else {
            FALLBACK_MS
        };
        if misses > 0 {
            rest(longest, false, seen);
        } else {
            rest(GAP_MS, false, seen);
            rest(FALLBACK_MS - GAP_MS, true, seen);
            if live.heard() != seen {
                rest(DEBOUNCE_MS, false, seen);
            }
        }
        slept = now() - rest_at > longest + DEBOUNCE_MS + WOKE_MS;
    };
    drop(watching);
    watches.close();
    drop(direct);
    mailbox.close();
    *mailbox_slot.lock().map_err(|_| "poisoned")? = None;
    drop(mailbox);
    // The socket thread's handler holds the last sender: the saver ends once it is let go.
    let _ = saver.join();
    ended
}

/// rows.ts `rowChanges`: rows new or different, ids gone, and the order now; none when none.
fn row_changes(before: &[Value], after: &[Value]) -> Option<Value> {
    let id = |row: &Value| row["id"].clone();
    let rows: Vec<&Value> = after
        .iter()
        .filter(|row| !before.iter().any(|b| b["id"] == row["id"] && b == *row))
        .collect();
    let gone: Vec<Value> = before
        .iter()
        .filter(|b| !after.iter().any(|a| a["id"] == b["id"]))
        .map(id)
        .collect();
    let order: Vec<Value> = after.iter().map(id).collect();
    let moved = order != before.iter().map(id).collect::<Vec<_>>();
    (!rows.is_empty() || !gone.is_empty() || moved)
        .then(|| json!({"kind": "update", "rows": rows, "gone": gone, "order": order}))
}

/// The loop's `watch`: the rows that changed, to a phone that listed them lately.
fn watch(call: &Call, live: &Live, mailbox: &Mailbox) {
    let Ok(mut listed) = live.listed.lock() else {
        return;
    };
    let Some(before) = listed.as_ref() else {
        return;
    };
    if now() > live.watch_until.load(SeqCst) {
        return;
    }
    let Ok(rows) = crate::phone::answer::board_rows(call, &live.kept) else {
        return;
    };
    let changes = row_changes(before, &rows);
    *listed = Some(rows);
    drop(listed);
    if let Some(update) = changes {
        let _ = mailbox.send(&update);
    }
}

/// deliver.ts `deliverQueued`: each queued reply whose session's turn has ended typed, oldest
/// first, one per session per pass; a session at work or waiting on a person keeps its replies, a
/// failed send keeps its reply with why and holds the session's later ones. Never fails the loop;
/// a send Rust does not answer leaves the queue as it is.
fn deliver(call: &Call, live: &Live) {
    let Ok(file) = crate::phone::answer::queue_file(call) else {
        return;
    };
    let Ok(held) = crate::phone::serve::queue::all(&file) else {
        return;
    };
    if held.is_empty() {
        return;
    }
    let Ok(board) = live.kept.board(call) else {
        return;
    };
    let rows = crate::phone::serve::rows::phone_rows(&board);
    let mut tried = std::collections::HashSet::new();
    for message in &held {
        let session = message["session"].as_str().unwrap_or_default();
        let id = message["id"].as_str().unwrap_or_default();
        if !tried.insert(session) || message.get("error").is_some() {
            continue;
        }
        let Some(row) = rows.iter().find(|r| r["id"] == session) else {
            let _ = crate::phone::serve::queue::fail(
                &file,
                id,
                "the session is no longer on the board",
            );
            continue;
        };
        let state = &row["state"];
        if crate::phone::answer::busy(state)
            || matches!(
                state.as_str(),
                Some("waiting-permission" | "waiting-question")
            )
        {
            continue;
        }
        let text = message["text"].as_str().unwrap_or_default();
        match crate::phone::answer::send(call, session, text, message["yes"] == true) {
            Ok(_) => {
                let _ = crate::phone::serve::queue::remove(&file, id);
            }
            Err(e) if e["unanswered"] == true => return,
            Err(e) => {
                let _ = crate::phone::serve::queue::fail(
                    &file,
                    id,
                    &crate::sessions::host::client::js_string(&e["message"]),
                );
            }
        }
    }
}

/// `respond`: one request answered, or its error, under the request's id.
fn respond(call: &Call, live: &Live, watches: &Watches, mailbox: &Mailbox, request: &Value) {
    let id = request["id"].clone();
    let asked = &request["call"];
    let answered = crate::phone::answer::answer(call, &live.kept, asked);
    // The stream goes on from where the screen the phone just read ends.
    if let (Some("screen"), Ok(screen)) = (asked["method"].as_str(), &answered)
        && let Some(at) = screen["at"].as_u64()
    {
        watches.seek(asked["id"].as_str().unwrap_or_default(), at);
    }
    let reply = match answered {
        Ok(result) => json!({"kind": "response", "id": id, "result": result}),
        Err(message) => json!({"kind": "response", "id": id, "error": message}),
    };
    // listen.ts READS: any other call may change a row, so the next read looks again.
    let reads = ["sessions", "session", "usage", "prompt", "watch", "unwatch"];
    if !reads.iter().any(|m| asked["method"] == *m) {
        live.kept.stale();
    }
    let sent = mailbox.send_after_frame(&reply);
    if let Err(message) = sent {
        let _ = mailbox.send_after_frame(&json!({"kind": "response", "id": id, "error": message}));
        return;
    }
    if asked["method"] == "sessions"
        && let Some(rows) = reply["result"]["rows"].as_array()
    {
        live.watch_until.store(now() + WATCH_MS, SeqCst);
        if let Ok(mut listed) = live.listed.lock() {
            *listed = Some(rows.clone());
        }
    }
}
