//! packages/core/src/phone/serve/listen.ts `servePhone` and `listen`: the Mac's listener holds
//! the pairing's socket to the broker, answers each request (phone/answer/mod.rs), and runs until the
//! broker no longer holds the pairing, which it then forgets here too; the process is otherwise
//! stopped by a signal, as the CLI passes no stop. One runs per profile (the lock), marked as the
//! profile's listener with its version (phone-listener.json).

#[cfg(test)]
mod board_test;
pub mod direct;
pub mod row_files;
pub mod rows;
pub mod watches;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicI64, AtomicU32, AtomicU64, Ordering::SeqCst};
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
/// Minimum gap for queue delivery, session detail and a missed prompt.
const GAP_MS: i64 = 2500;
/// How long one wait of a rest lasts.
const WAIT_MS: i64 = 250;
/// The first wait before dialing the broker again, doubled at each miss.
const RETRY_MS: i64 = 2000;
/// The longest wait between tries to reach the broker.
const BACKOFF_MS: i64 = 60_000;
/// A wait that ran this much longer than asked means the Mac slept.
const WOKE_MS: i64 = 30_000;
/// rpc.ts WATCH_MS: how long one `sessions` request keeps updates coming.
const WATCH_MS: i64 = 120_000;

/// What the socket's events and the watched files tell the loop.
#[derive(Default)]
struct Live {
    misses: AtomicU32,
    /// Row file changes, including any that arrive while the listener reads.
    heard: AtomicU64,
    watch_until: AtomicI64,
    check_dialog: AtomicI64,
    /// The rows the phone last listed, while it watches.
    listed: Mutex<Option<Vec<Value>>>,
    /// The look and asks every call shares (listen.ts `board`, `keptAsks`).
    kept: crate::phone::serve::rows::Kept,
}

impl Live {
    fn watching_board(&self) -> bool {
        now() <= self.watch_until.load(SeqCst)
    }

    fn row_changed(&self, wake: impl FnOnce()) {
        self.kept.stale();
        self.heard.fetch_add(1, SeqCst);
        if self.watching_board() {
            wake();
        }
    }

    // A permission hook can precede the dialog. The first look may still see "working",
    // so retry placement once even if there is no waiting row to ask about yet.
    fn permission_pending(&self, id: &str, log: Vec<Map<String, Value>>) -> bool {
        let events: Vec<_> = log.into_iter().map(Value::Object).collect();
        let listed = self.listed.lock().ok();
        let agent = listed
            .as_deref()
            .and_then(Option::as_ref)
            .and_then(|rows| rows.iter().find(|row| row["id"] == id))
            .and_then(|row| row["agent"].as_str())
            .unwrap_or("codex");
        crate::hooks::signals::state_event(agent, &events)
            .flatten()
            .is_some_and(|e| e["event"] == "PermissionRequest")
    }

    fn retry_due(&self) -> bool {
        let due = self.check_dialog.load(SeqCst);
        let dialog = due != 0
            && now() >= due
            && self
                .check_dialog
                .compare_exchange(due, 0, SeqCst, SeqCst)
                .is_ok();
        self.kept.take_retry(Instant::now()) || dialog
    }

    /// Push board changes during the wait. Queue delivery and session detail stay on
    /// the outer loop, even when a burst arrives just after its last pass.
    fn wait_for_board(
        &self,
        seen: &mut u64,
        mut park: impl FnMut(Duration) -> Duration,
        rest: impl Fn(i64),
        mut read: impl FnMut() -> Result<Vec<Value>, String>,
        mut send: impl FnMut(&Value),
    ) {
        let before = *seen;
        let mut elapsed = Duration::ZERO;
        loop {
            let ready = elapsed >= Duration::from_millis(GAP_MS as u64);
            let fallback = elapsed >= Duration::from_millis(FALLBACK_MS as u64);
            let watching = self.watching_board();
            let changed = (watching || ready) && self.heard.load(SeqCst) != *seen;
            if changed {
                rest(DEBOUNCE_MS);
                *seen = self.heard.load(SeqCst);
            }
            let retry = watching && self.retry_due();
            if retry || (fallback && watching) {
                self.kept.stale();
            }
            if (changed || fallback || retry)
                && let Some(update) = self.update(&mut read)
            {
                send(&update);
            }
            if fallback || (ready && *seen != before) {
                return;
            }
            elapsed = park(Duration::from_millis(WAIT_MS as u64));
        }
    }

    /// Only read for a phone that listed rows lately, and only send what changed.
    fn update(&self, read: impl FnOnce() -> Result<Vec<Value>, String>) -> Option<Value> {
        let mut listed = self.listed.lock().ok()?;
        let before = listed.as_ref()?;
        if !self.watching_board() {
            return None;
        }
        let rows = read().ok()?;
        let changes = row_changes(before, &rows);
        *listed = Some(rows);
        changes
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
                live.misses.store(0, SeqCst);
            }
            Event::DialFailed => {
                live.misses.fetch_add(1, SeqCst);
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
                            Some(port) => json!({"kind": "direct", "port": port, "verifies":true,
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
        let listener = std::thread::current();
        let events = paths.events.clone();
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
                    if live.watching_board()
                        && crate::hooks::events::read_tail(&events, id, Some(32 * 1024))
                            .is_some_and(|log| live.permission_pending(id, log))
                    {
                        live.check_dialog.store(now() + GAP_MS, SeqCst);
                    }
                }
                live.row_changed(|| listener.unpark());
            },
        )
    };

    let rest = |ms: i64| {
        // By the clock: on a busy Mac each short sleep runs over, and the sum far over.
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(ms as u64) {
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

    let mut seen = 0;
    let mut slept = false;
    let mut untold = Vec::new();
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
        mailbox.connect(slept);
        // A look first, so a watched session's row is pushed as the board has it now.
        if watches.any() {
            let _ = live.kept.board(call);
        }
        watches.changed(None);
        deliver(call, &mut untold);
        let rest_at = now();
        let misses = live.misses.load(SeqCst);
        let longest = if misses > 0 {
            (RETRY_MS * 2_i64.pow(misses.min(16))).min(BACKOFF_MS)
        } else {
            FALLBACK_MS
        };
        // Recheck after the park and read, before advancing the snapshot or sending it.
        let overslept = || now() - rest_at > longest + DEBOUNCE_MS + WOKE_MS;
        let read = || {
            let rows = crate::phone::answer::board_rows(call, &live.kept)?;
            if overslept() || allowed(&broker).is_err() {
                return Err("phone connection needs a fresh check".into());
            }
            Ok(rows)
        };
        let send = |update: &Value| {
            let _ = mailbox.send(update);
        };
        if misses > 0 {
            if let Some(update) = live.update(read) {
                send(&update);
            }
            rest(longest);
        } else {
            let started = Instant::now();
            live.wait_for_board(
                &mut seen,
                |timeout| {
                    std::thread::park_timeout(timeout);
                    started.elapsed()
                },
                rest,
                read,
                send,
            );
        }
        slept = overslept();
        if slept {
            live.row_changed(|| {});
        }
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

/// A queued reply that waits for a hook or the mod. Nobody waits for its answer on the phone, so one
/// the agent gets as not the person's is listed there again with why.
struct Untold {
    message: Value,
    chars: Value,
    since: String,
    at: Instant,
}

/// A label that comes later still is in the session's record only.
const UNTOLD: Duration = Duration::from_secs(10 * 60);

impl Untold {
    /// Whether there is nothing more to wait for. The record's change wakes the loop that looks.
    fn told(&self, call: &Call, file: &std::path::Path) -> bool {
        let session = self.message["session"].as_str().unwrap_or_default();
        match crate::phone::answer::told(call, session, &self.chars, &self.since) {
            Some(Some(why)) => {
                crate::sessions::input::queue::keep_told(file, &self.message, &why).is_ok()
            }
            Some(None) => true,
            None => self.at.elapsed() >= UNTOLD,
        }
    }
}

/// Deliver one queued reply per session per pass. A session at work or waiting on a
/// person keeps its replies. Never inspect the screen to decide whether to send.
fn deliver(call: &Call, untold: &mut Vec<Untold>) {
    let Ok(file) = crate::phone::answer::queue_file(call) else {
        return;
    };
    untold.retain(|reply| !reply.told(call, &file));
    let Ok(held) = crate::sessions::input::queue::all(&file) else {
        return;
    };
    // Codex took these up once someone typed there.
    let kept = json!(crate::sessions::input::send::CODEX_STOPPED);
    for m in held.iter().filter(|m| m["error"] == kept) {
        if let (Some(id), Some(session)) = (m["id"].as_str(), m["session"].as_str())
            && !crate::agents::codex::queue::stopped(call, session)
        {
            let _ = crate::sessions::input::queue::remove(&file, id);
        }
    }
    let mut pending = crate::sessions::input::queue::next_replies(&held).peekable();
    if pending.peek().is_none() {
        return;
    }
    let Some(Ok(board)) = crate::sessions::board::look::delivery(call) else {
        return;
    };
    let rows = crate::phone::serve::rows::phone_rows(&board);
    for message in pending {
        let session = message["session"].as_str().unwrap_or_default();
        let id = message["id"].as_str().unwrap_or_default();
        let Some(row) = rows.iter().find(|r| r["id"] == session) else {
            let _ = crate::sessions::input::queue::fail(
                &file,
                id,
                "the session is no longer on the board",
            );
            continue;
        };
        let state = &row["state"];
        let managed = board.iter().find(|r| r["id"] == session).unwrap_or(row);
        if crate::phone::answer::holds(state, managed)
            || matches!(
                state.as_str(),
                Some("waiting-permission" | "waiting-question")
            )
        {
            continue;
        }
        let since = crate::shared::state::now_iso();
        let mut chars = Value::Null;
        let mut stopped = false;
        let _ = crate::sessions::input::queue::forward(&file, id, |item| {
            let text = item["text"].as_str().unwrap();
            let yes = item["yes"] == true;
            let photos = crate::sessions::input::queue::photos(item);
            if photos.is_empty() {
                let sent = crate::phone::answer::send(call, session, text, yes)?;
                if sent["waiting"] == "hook" {
                    chars = sent["chars"].clone();
                }
                stopped = sent["waiting"] == "typed-turn";
                Ok(sent)
            } else {
                crate::phone::answer::photos::send(call, row, text, yes, &photos, id)
            }
        });
        if stopped {
            let why = crate::sessions::input::send::CODEX_STOPPED;
            let _ = crate::sessions::input::queue::keep_told(&file, message, why);
        }
        if !chars.is_null() {
            untold.push(Untold {
                message: message.clone(),
                chars,
                since,
                at: Instant::now(),
            });
        }
    }
}

/// `respond`: one request answered, or its error, under the request's id.
fn respond(call: &Call, live: &Live, watches: &Watches, mailbox: &Mailbox, request: &Value) {
    let asked = &request["call"];
    let answered = crate::phone::answer::answer(call, &live.kept, asked);
    // The stream goes on from where the screen the phone just read ends.
    if let (Some("screen"), Ok(screen)) = (asked["method"].as_str(), &answered)
        && let Some(at) = screen["at"].as_u64()
    {
        watches.seek(asked["id"].as_str().unwrap_or_default(), at);
    }
    reply(live, request, answered, |message| {
        mailbox.send_after_frame(message)
    });
}

fn reply(
    live: &Live,
    request: &Value,
    answered: Result<Value, String>,
    mut send: impl FnMut(&Value) -> Result<(), String>,
) {
    let id = request["id"].clone();
    let asked = &request["call"];
    let reply = match answered {
        Ok(result) => json!({"kind": "response", "id": id, "result": result}),
        Err(message) => json!({"kind": "response", "id": id, "error": message}),
    };
    // listen.ts READS: any other call may change a row, so the next read looks again.
    let reads = [
        "sessions",
        "session",
        "settings",
        "chat-search",
        "bots",
        "bot-chats",
        "bot-item",
        "bot-schedule",
        "bot-memory",
        "bot-group",
        "usage",
        "prompt",
        "watch",
        "unwatch",
    ];
    if !reads.iter().any(|m| asked["method"] == *m) {
        live.kept.stale();
    }
    let sent = send(&reply);
    if let Err(message) = sent {
        let _ = send(&json!({"kind": "response", "id": id, "error": message}));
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
