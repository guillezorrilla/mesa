//! packages/core/src/phone/protocol/mailbox.ts and taken.ts, the Mac's end over the broker's
//! WebSocket: it authenticates, opens each box the broker hands over, puts parts back together,
//! acks, and seals what it sends, cut into parts when it does not fit one box. A missed pong
//! redials immediately. The listener backs off after a failed dial.
//!
//! Events come from the socket's thread: `on` runs there, while the frame that brought them is
//! held, and a reply from another thread waits for that frame's ack (`send_after_frame`), as the
//! original's replies follow the ack on the event loop.
//!
//! The same boxes also come over the direct path: a socket the phone opened to the Mac's own
//! (`accept`), answered there while the phone last spoke there; one seq count spans both.

mod heartbeat;

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use serde_json::{Value, json};

use crate::phone::protocol::message::{Joiner, Opened};
use crate::shared::net::ws;
use heartbeat::Relay;

/// What the mailbox tells its side.
pub enum Event {
    /// A whole message from the phone, parts put back together.
    Message(Value),
    /// The broker took this side's token; boxes sent before now go out.
    Ready,
    /// The socket closed before the Broker accepted the token.
    DialFailed,
    /// The last seq taken moved on.
    Taken(u64),
}

/// This side of the pairing, as the mailbox needs it.
pub struct End {
    pub broker: String,
    pub pairing_id: String,
    pub token: String,
    pub seal: [u8; 32],
    pub open: [u8; 32],
    pub sent_seq: u64,
    pub taken_seq: u64,
}

/// At most this many boxes wait for the socket; older ones are dropped first.
const QUEUE_MAX: usize = 200;
/// taken.ts REORDER_US: how far behind the newest seq taken a box may still come.
const REORDER_US: u64 = 10_000_000;

/// taken.ts `takenSeqs`.
struct Taken {
    floor: u64,
    last: u64,
    recent: HashSet<u64>,
}

impl Taken {
    fn take(&mut self, seq: u64) -> bool {
        if seq <= self.floor || !self.recent.insert(seq) {
            return false;
        }
        self.last = self.last.max(seq);
        if self.last.saturating_sub(REORDER_US) > self.floor {
            self.floor = self.last - REORDER_US;
            let floor = self.floor;
            self.recent.retain(|old| *old > floor);
        }
        true
    }
}

struct State {
    socket: Option<(u64, ws::Socket)>,
    dialed: u64,
    ready: Option<Relay>,
    sent_seq: u64,
    seqs: Taken,
    waiting: VecDeque<Value>,
    joiner: Joiner,
    /// The direct socket whose sealed hello opened, by its number among those accepted.
    direct: Option<(u64, ws::Socket)>,
    accepted: u64,
    /// The phone last spoke on the direct socket, so answers go there.
    spoke_direct: bool,
}

impl State {
    fn disconnect(&mut self) {
        self.ready = None;
        if let Some((_, old)) = self.socket.take() {
            old.close();
        }
    }
}

struct Shared {
    end: End,
    state: Mutex<State>,
    /// Held while one frame from the broker is handled, its ack included.
    frame: Mutex<()>,
    on: Box<dyn Fn(Event) + Send + Sync>,
    now: fn() -> i64,
}

#[derive(Clone)]
pub struct Mailbox(Arc<Shared>);

fn frame(fields: Value) -> String {
    crate::shared::formats::js_json::compact(&fields)
}

/// `nextSeq`: rising with the clock, in microseconds, kept above the last.
fn next_seq(last: u64, now_ms: i64) -> u64 {
    (last + 1).max(u64::try_from(now_ms).unwrap_or(0) * 1000)
}

impl Mailbox {
    pub fn new(end: End, now: fn() -> i64, on: impl Fn(Event) + Send + Sync + 'static) -> Mailbox {
        let state = State {
            socket: None,
            dialed: 0,
            ready: None,
            sent_seq: end.sent_seq,
            seqs: Taken {
                floor: end.taken_seq,
                last: end.taken_seq,
                recent: HashSet::new(),
            },
            waiting: VecDeque::new(),
            joiner: Joiner::default(),
            direct: None,
            accepted: 0,
            spoke_direct: false,
        };
        Mailbox(Arc::new(Shared {
            end,
            state: Mutex::new(state),
            frame: Mutex::new(()),
            on: Box::new(on),
            now,
        }))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `socketUrl`.
    fn url(&self) -> String {
        let broker = &self.0.end.broker;
        let broker = match broker.strip_prefix("http") {
            Some(rest) => format!("ws{rest}"),
            None => broker.clone(),
        };
        format!(
            "{broker}/pairings/{}/socket",
            crate::shared::net::http::encode_uri_component(&self.0.end.pairing_id)
        )
    }

    /// Keep an open relay, except after sleep or when an older broker needs a fresh socket.
    pub fn connect(&self, slept: bool) {
        let mut state = self.state();
        if state.socket.is_none()
            || state
                .ready
                .as_ref()
                .is_some_and(|relay| slept || relay.expired(Instant::now()))
        {
            self.dial(&mut state);
        }
    }

    fn dial(&self, state: &mut State) {
        state.disconnect();
        // A heartbeat can redial between the listener's managed config checks.
        if crate::phone::pair::allowed(&self.0.end.broker).is_err() {
            return;
        }
        state.dialed += 1;
        let mine = state.dialed;
        let weak: Weak<Shared> = Arc::downgrade(&self.0);
        let socket = ws::connect(&self.url(), "phone.pairing", move |event| {
            if let Some(shared) = weak.upgrade() {
                Mailbox(shared).socket_event(mine, event);
            }
        });
        state.socket = Some((mine, socket));
    }

    /// Let the broker's socket go at once.
    pub fn close(&self) {
        self.state().disconnect();
    }

    fn socket_event(&self, mine: u64, event: ws::Event) {
        let _frame = self.0.frame.lock().unwrap_or_else(|e| e.into_inner());
        let ours = |state: &State| state.socket.as_ref().is_some_and(|(id, _)| *id == mine);
        match event {
            ws::Event::Open => {
                let state = self.state();
                if let (true, Some((_, socket))) = (ours(&state), &state.socket) {
                    socket.send(frame(
                        json!({"t": "auth", "token": self.0.end.token, "ping": true}),
                    ));
                }
            }
            ws::Event::Close => {
                let mut state = self.state();
                if !ours(&state) {
                    return;
                }
                state.socket = None;
                match state.ready.take() {
                    Some(Relay::Pinging { pending: true, .. }) => self.dial(&mut state),
                    Some(_) => {}
                    None => {
                        drop(state);
                        (self.0.on)(Event::DialFailed);
                    }
                }
            }
            ws::Event::Message(data) => {
                self.frame_in(mine, &data);
            }
        }
    }

    /// `frameIn`: the broker's `ready`, or a box with its delivery id, acked once handled.
    fn frame_in(&self, mine: u64, data: &str) {
        // shortcut: a frame that parses to no object (`null`) throws in the original's handler;
        // here it is ignored like any frame that is no JSON. The broker sends neither.
        let got = match crate::shared::formats::js_json::parse(data) {
            Some(Some(Value::Object(map))) => map,
            _ => Default::default(),
        };
        let mut state = self.state();
        if state.dialed != mine || state.socket.is_none() {
            return;
        }
        let t = got.get("t").and_then(Value::as_str);
        if t == Some("pong") {
            if let Some(relay) = &mut state.ready {
                relay.pong(Instant::now());
            }
            return;
        }
        if t == Some("ready") && state.ready.is_none() {
            let ping = got.get("ping").and_then(Value::as_bool) == Some(true);
            state.ready = Some(self.watch_relay(mine, ping));
            drop(state);
            let _ = self.flush();
            (self.0.on)(Event::Ready);
            return;
        }
        drop(state);
        let now = (self.0.now)();
        let boxed = got.get("box").and_then(Value::as_str);
        let id = got.get("id").filter(|id| id.is_number());
        if let (Some("msg"), Some(sealed), Some(id)) = (t, boxed, id) {
            for event in self.take(sealed, now, Some(false)) {
                (self.0.on)(event);
            }
            let state = self.state();
            if let Some((id_of_socket, socket)) = &state.socket
                && *id_of_socket == mine
            {
                socket.send(frame(json!({"t": "ack", "upTo": id})));
            }
        }
        self.state().joiner.expire(now);
    }

    /// `accept`: a socket the phone opened to the Mac's own; the handler of its events. Its first
    /// frame must be a sealed `direct` hello, or it is let go.
    pub fn accept(&self, peer: ws::Socket) -> Box<dyn FnMut(ws::Event) + Send> {
        let mine = {
            let mut state = self.state();
            state.accepted += 1;
            state.accepted
        };
        let weak: Weak<Shared> = Arc::downgrade(&self.0);
        Box::new(move |event| match weak.upgrade() {
            Some(shared) => Mailbox(shared).direct_event(mine, &peer, event),
            None => peer.close(),
        })
    }

    fn direct_event(&self, mine: u64, peer: &ws::Socket, event: ws::Event) {
        let _frame = self.0.frame.lock().unwrap_or_else(|e| e.into_inner());
        let ours = |state: &State| state.direct.as_ref().is_some_and(|(id, _)| *id == mine);
        let now = (self.0.now)();
        match event {
            ws::Event::Message(data) => {
                let got = match crate::shared::formats::js_json::parse(&data) {
                    Some(Some(Value::Object(map))) => map,
                    _ => Default::default(),
                };
                let t = got.get("t").and_then(Value::as_str);
                let boxed = got.get("box").and_then(Value::as_str);
                if !ours(&self.state()) {
                    let events = match (t, boxed) {
                        (Some("auth"), Some(sealed)) => self.take(sealed, now, None),
                        _ => vec![],
                    };
                    let Some(hello) = events.iter().find_map(|event| match event {
                        Event::Message(m) if m["kind"] == "direct" => Some(m),
                        _ => None,
                    }) else {
                        return peer.close();
                    };
                    let old = {
                        let mut state = self.state();
                        let mut ready = json!({"t": "ready", "ping": true});
                        if let Some(proof) = hello.get("proof") {
                            let reply = json!({"kind": "direct", "proof": proof});
                            let Some(sealed) = self.seal(&mut state, &reply) else {
                                return peer.close();
                            };
                            ready["box"] = Value::String(sealed);
                        }
                        // Queue ready before other senders can see this socket.
                        peer.send(frame(ready));
                        state.spoke_direct = true;
                        state.direct.replace((mine, peer.clone()))
                    };
                    if let Some((_, old)) = old {
                        old.close();
                    }
                    let _ = self.flush();
                    for event in events {
                        (self.0.on)(event);
                    }
                } else if t == Some("ping") {
                    peer.send(r#"{"t":"pong"}"#.into());
                } else if let (Some("send"), Some(sealed)) = (t, boxed) {
                    for event in self.take(sealed, now, Some(true)) {
                        (self.0.on)(event);
                    }
                }
                self.state().joiner.expire(now);
            }
            ws::Event::Close => {
                let mut state = self.state();
                if ours(&state) {
                    state.direct = None;
                }
                drop(state);
                let _ = self.flush();
            }
            ws::Event::Open => {}
        }
    }

    /// `take`: opens a box, noting the phone spoke on the direct socket or not (`from`); the
    /// events it makes (a new last seq, the whole message).
    fn take(&self, sealed: &str, now: i64, from: Option<bool>) -> Vec<Event> {
        let end = &self.0.end;
        let mut state = self.state();
        let floor = state.seqs.floor;
        let Opened::Message { seq, message } = crate::phone::protocol::message::open_message(
            &end.open,
            &end.pairing_id,
            sealed,
            floor,
        ) else {
            return vec![];
        };
        let last = state.seqs.last;
        if !state.seqs.take(seq) {
            return vec![];
        }
        // A parallel discovery probe may arrive after the direct hello. Only a genuine
        // fallback or a call switches replies back to the relay.
        if let Some(direct) = from
            && !(message["kind"] == "direct" && message["probe"] == true)
        {
            state.spoke_direct = direct;
        }
        let mut events = vec![];
        if state.seqs.last != last {
            events.push(Event::Taken(state.seqs.last));
        }
        if message["kind"] != "part" {
            events.push(Event::Message(message));
            return events;
        }
        let Some(json) = state.joiner.add(&message, now) else {
            return events;
        };
        let whole = crate::shared::formats::js_json::parse(&json)
            .flatten()
            .as_ref()
            .and_then(crate::phone::protocol::message::message)
            .filter(|m| m["kind"] != "part");
        events.extend(whole.map(Event::Message));
        events
    }

    /// `flush`: what waits goes out: on the direct socket while the phone speaks there, else by
    /// the broker once it is ready.
    fn flush(&self) -> Result<(), String> {
        let mut state = self.state();
        let direct = state.spoke_direct && state.direct.is_some();
        let socket = if direct {
            &state.direct
        } else if state.ready.is_some() {
            &state.socket
        } else {
            return Ok(());
        };
        let Some((_, socket)) = socket.clone() else {
            return Ok(());
        };
        self.dispatch(&mut state, |sealed| {
            let fields = if direct {
                json!({"t": "msg", "id": 0, "box": sealed})
            } else {
                json!({"t": "send", "box": sealed})
            };
            socket.send(frame(fields));
        })
    }

    // A reconnect proof can advance the phone's replay floor beyond the whole queue.
    // Seal pending replies only once there is a route, after the proof.
    fn dispatch(&self, state: &mut State, send: impl Fn(String)) -> Result<(), String> {
        while let Some(piece) = state.waiting.pop_front() {
            let Some(sealed) = self.seal(state, &piece) else {
                state.waiting.push_front(piece);
                return Err("the box could not be sealed".into());
            };
            send(sealed);
        }
        Ok(())
    }

    fn seal(&self, state: &mut State, message: &Value) -> Option<String> {
        let now = (self.0.now)();
        let end = &self.0.end;
        state.sent_seq = next_seq(state.sent_seq, now);
        crate::phone::protocol::message::seal_message(
            &end.seal,
            &end.pairing_id,
            state.sent_seq,
            now,
            message,
        )
    }

    /// `send`: seals a message for the phone, in parts when it does not fit one box; `Err` is
    /// what the original throws for one too big.
    pub fn send(&self, message: &Value) -> Result<(), String> {
        let now = (self.0.now)();
        let mut state = self.state();
        state.joiner.expire(now);
        let json = crate::shared::formats::js_json::compact(message);
        let id = match message.get("id") {
            Some(id) => crate::sessions::host::client::js_string(id),
            None => format!("s{}", next_seq(state.sent_seq, now)),
        };
        let pieces = if crate::phone::protocol::message::fits_one_box(&json) {
            vec![message.clone()]
        } else {
            crate::phone::protocol::message::split_parts(&id, &json)?
        };
        for piece in pieces {
            state.waiting.push_back(piece);
            if state.waiting.len() > QUEUE_MAX {
                state.waiting.pop_front();
            }
        }
        drop(state);
        self.flush()
    }

    /// `send` from another thread than the socket's: after the frame in hand is acked.
    pub fn send_after_frame(&self, message: &Value) -> Result<(), String> {
        drop(self.0.frame.lock().unwrap_or_else(|e| e.into_inner()));
        self.send(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_reply_survives_a_verified_reconnect_after_the_reorder_window() {
        use crate::phone::protocol::message::open_message;
        let end = End {
            broker: String::new(),
            pairing_id: "demo".into(),
            token: String::new(),
            seal: [7; 32],
            open: [8; 32],
            sent_seq: 0,
            taken_seq: 0,
        };
        let mailbox = Mailbox::new(end, || 1, |_| {});
        let reply = json!({"kind": "response", "id": "r", "result": {}});
        mailbox.send(&reply).unwrap();
        let mut state = mailbox.state();
        state.sent_seq = REORDER_US * 2;
        mailbox
            .seal(&mut state, &json!({"kind": "direct", "proof": "hello"}))
            .unwrap();
        let floor = state.sent_seq - REORDER_US;
        let count = std::cell::Cell::new(0);
        mailbox
            .dispatch(&mut state, |sealed| {
                assert!(matches!(open_message(&[7; 32], "demo", &sealed, floor),
                Opened::Message {message, ..} if message == reply));
                count.set(count.get() + 1);
            })
            .unwrap();
        assert_eq!(count.get(), 1);
    }

    #[test]
    fn seqs_are_taken_once_within_the_reorder_window() {
        let mut taken = Taken {
            floor: 5,
            last: 5,
            recent: HashSet::new(),
        };
        assert!(!taken.take(5));
        assert!(taken.take(20_000_000));
        assert!(!taken.take(20_000_000));
        assert!(taken.take(15_000_000));
        assert_eq!(taken.floor, 10_000_000);
        assert!(!taken.take(9_000_000));
        assert_eq!(next_seq(7, 0), 8);
        assert_eq!(next_seq(7, 2), 2000);
    }
}
