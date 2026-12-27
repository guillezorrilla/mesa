//! The Broker auto-responds only to the exact text frame. Neither traffic nor a
//! WebSocket control pong counts as an answer.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::Mailbox;

const EVERY: Duration = Duration::from_secs(5);
const REDIAL: Duration = Duration::from_secs(5 * 60);

pub(super) enum Relay {
    Legacy { redial: Instant },
    Pinging { due: Instant, pending: bool },
}

impl Relay {
    pub(super) fn expired(&self, now: Instant) -> bool {
        matches!(self, Self::Legacy { redial } if now >= *redial)
    }

    pub(super) fn pong(&mut self, now: Instant) {
        if let Self::Pinging { due, pending } = self
            && now <= *due
        {
            *pending = false;
        }
    }
}

impl Mailbox {
    pub(super) fn watch_relay(&self, mine: u64, ping: bool) -> Relay {
        let now = Instant::now();
        if !ping {
            return Relay::Legacy {
                redial: now + REDIAL,
            };
        }
        // Board reads and the listener's rests can both outlast a ping deadline.
        let weak = Arc::downgrade(&self.0);
        let due = now + EVERY;
        std::thread::spawn(move || {
            let mut next = due;
            loop {
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
                let Some(shared) = weak.upgrade() else { break };
                let Some(at) = Mailbox(shared).tick(mine, Instant::now()) else {
                    break;
                };
                next = at;
            }
        });
        Relay::Pinging {
            due,
            pending: false,
        }
    }

    fn tick(&self, mine: u64, now: Instant) -> Option<Instant> {
        let mut state = self.state();
        if state.dialed != mine {
            return None;
        }
        let Some(Relay::Pinging { due, pending }) = &mut state.ready else {
            return None;
        };
        if now < *due {
            return Some(*due);
        }
        if *pending {
            self.dial(&mut state);
            return None;
        }
        *pending = true;
        *due = now + EVERY;
        let next = *due;
        state.socket.as_ref()?.1.send(r#"{"t":"ping"}"#.into());
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;
    use crate::phone::protocol::mailbox::{End, Event};
    use crate::shared::net::ws;
    use serde_json::{Value, json};

    #[test]
    fn relay_redials_on_a_missed_pong_and_keeps_legacy_fallback() {
        let (frames, received) = channel();
        let broker = ws::serve(
            "127.0.0.1:0",
            "phone.pairing",
            16_384,
            |_| true,
            move |peer| {
                let frames = frames.clone();
                Box::new(move |event| {
                    if let ws::Event::Message(text) = event {
                        let _ = frames.send((peer.clone(), text));
                    }
                })
            },
        )
        .unwrap();
        let end = End {
            broker: format!("ws://127.0.0.1:{}", broker.port),
            pairing_id: "pair-1".into(),
            token: "token".into(),
            seal: [7; 32],
            open: [8; 32],
            sent_seq: 0,
            taken_seq: 0,
        };
        let (ready, opened) = channel();
        let mailbox = Mailbox::new(
            end,
            || 0,
            move |event| {
                if let Event::Ready = event {
                    let _ = ready.send(());
                }
            },
        );
        let wait = Duration::from_secs(10);
        let read = || received.recv_timeout(wait).unwrap();
        let authenticate = |reply: &str| {
            let (peer, text) = read();
            assert_eq!(
                serde_json::from_str::<Value>(&text).unwrap(),
                json!({"t": "auth", "token": "token", "ping": true})
            );
            peer.send(reply.into());
            opened.recv_timeout(wait).unwrap();
            peer
        };
        mailbox.connect(false);
        let peer = authenticate(r#"{"t":"ready","ping":true}"#);
        let five = Duration::from_secs(5);
        let old_limit = Duration::from_secs(300);
        let first = mailbox.tick(1, Instant::now()).unwrap();
        assert!(
            !mailbox
                .state()
                .ready
                .as_ref()
                .unwrap()
                .expired(first + old_limit)
        );
        assert_eq!(mailbox.tick(1, first), Some(first + five));
        assert_eq!(read().1, r#"{"t":"ping"}"#);
        peer.send(r#"{"t":"pong"}"#.into());
        // An ack puts the preceding pong behind us and shows traffic doesn't defer a ping.
        let traffic = || {
            peer.send(r#"{"t":"msg","id":1,"box":"unreadable"}"#.into());
            assert_eq!(read().1, r#"{"t":"ack","upTo":1}"#);
        };
        traffic();
        let deadline = first + 2 * five;
        assert_eq!(mailbox.tick(1, first + five), Some(deadline));
        assert_eq!(read().1, r#"{"t":"ping"}"#);
        traffic();
        assert_eq!(
            mailbox.tick(1, deadline - Duration::from_millis(1)),
            Some(deadline)
        );
        assert_eq!(mailbox.tick(1, deadline), None);

        // A new auth without another call to connect. A failed ping write can also close early.
        let next = authenticate(r#"{"t":"ready","ping":true}"#);
        assert_eq!(mailbox.tick(1, deadline + five), None);
        assert_eq!(mailbox.tick(2, deadline), Some(deadline + five));
        assert_eq!(read().1, r#"{"t":"ping"}"#);
        next.close();

        let _older = authenticate(r#"{"t":"ready"}"#);
        assert_eq!(mailbox.tick(2, deadline + five), None);
        assert_eq!(mailbox.tick(3, deadline + five), None);
        let state = mailbox.state();
        let relay = state.ready.as_ref().unwrap();
        assert!(!relay.expired(Instant::now() + five));
        assert!(relay.expired(Instant::now() + old_limit));
    }
}
