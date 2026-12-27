//! packages/core/src/phone/serve/direct-socket.ts and direct-hosts.ts: the Mac's own WebSocket,
//! which a phone on the same network or tailnet dials (ADR-0027's direct path), refusing peers
//! from afar, and the addresses offered for it, Tailscale's first.

use std::net::IpAddr;

use crate::phone::protocol::mailbox::Mailbox;

/// A box is at most 8,192 characters; a frame holds one with a little JSON around it.
const FRAME_MAX: usize = 16 * 1024;
/// protocol/direct.ts HOSTS_MAX: the most addresses the Mac offers.
const HOSTS_MAX: usize = 8;

/// `wsDirectListen` with the mailbox's `accept`: the Mac's direct socket, or none when it
/// cannot start (the phone stays on the relay until the listener restarts).
pub fn listen(mailbox: &Mailbox) -> Option<crate::shared::net::ws::Server> {
    // A debug build under test fakes listens on loopback only.
    let on = if cfg!(debug_assertions) && std::env::var_os("MESA_TEST_BIN").is_some() {
        "127.0.0.1:0"
    } else {
        "[::]:0"
    };
    listen_on(mailbox, on)
}

fn listen_on(mailbox: &Mailbox, on: &str) -> Option<crate::shared::net::ws::Server> {
    let mailbox = mailbox.clone();
    let rule = "phone.pairing";
    crate::shared::net::ws::serve(on, rule, FRAME_MAX, nearby, move |peer| {
        mailbox.accept(peer)
    })
    .ok()
}

/// `isNearby`: loopback, a LAN's private ranges, link-local and a tailnet; an IPv4 peer of the
/// dual-stack socket comes as `::ffff:a.b.c.d`.
pub fn nearby(address: IpAddr) -> bool {
    let address = match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(address, IpAddr::V4),
        v4 => v4,
    };
    match address {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            a == 127
                || a == 10
                || (a == 172 && (16..32).contains(&b))
                || (a == 192 && b == 168)
                || (a == 169 && b == 254)
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            v6.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
    }
}

/// `directHosts` over the Mac's interfaces: their IPv4 addresses a phone can dial (no loopback,
/// link-local or a proxy's fake 198.18/15), Tailscale's first, at most HOSTS_MAX.
/// shortcut: the interfaces are read from `ifconfig`, as std has no getifaddrs; IPv4 only, as core.
pub fn hosts() -> Vec<String> {
    let listed = crate::shared::process::run("/sbin/ifconfig", &[], 5).map(|ran| ran.stdout);
    dialable(&listed.unwrap_or_default())
}

fn dialable(ifconfig: &str) -> Vec<String> {
    let found: Vec<String> = ifconfig
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("inet "))
        .filter_map(|rest| rest.split_whitespace().next())
        .filter(|a| {
            a.parse::<std::net::Ipv4Addr>()
                .is_ok_and(|ip| !ip.is_loopback())
        })
        .filter(|a| {
            !(a.starts_with("169.254.") || a.starts_with("198.18.") || a.starts_with("198.19."))
        })
        .map(str::to_owned)
        .collect();
    let tailnet = |a: &String| {
        let mut parts = a.split('.').map(|p| p.parse::<u8>().unwrap_or(0));
        parts.next() == Some(100) && parts.next().is_some_and(|b| (64..128).contains(&b))
    };
    let mut hosts: Vec<String> = Vec::new();
    for host in found.iter().filter(|a| tailnet(a)).chain(found.iter()) {
        if !hosts.contains(host) {
            hosts.push(host.clone());
        }
    }
    hosts.truncate(HOSTS_MAX);
    hosts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearby_peers_only() {
        for ok in [
            "127.0.0.1",
            "10.1.2.3",
            "172.20.0.1",
            "192.168.1.9",
            "100.100.1.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:192.168.1.2",
        ] {
            assert!(nearby(ok.parse().unwrap()), "{ok}");
        }
        for far in [
            "8.8.8.8",
            "172.32.0.1",
            "100.128.0.1",
            "2001:db8::1",
            "::ffff:8.8.8.8",
        ] {
            assert!(!nearby(far.parse().unwrap()), "{far}");
        }
    }

    /// The direct socket for real on loopback: a phone's sealed hello opens it, its request comes
    /// to the Mac's side, and the answer goes back sealed on the same socket.
    #[test]
    fn a_phone_asks_and_is_answered_on_the_direct_socket() {
        use crate::phone::protocol::mailbox::{End, Event, Mailbox};
        use crate::phone::protocol::message::{Opened, open_message, seal_message};
        use serde_json::{Value, json};
        const AT: i64 = 1_800_000_000_000;
        let to_mac = [7u8; 32];
        let to_phone = [8u8; 32];
        let end = End {
            broker: "ws://127.0.0.1:9".into(),
            pairing_id: "pair-1".into(),
            token: "t".into(),
            seal: to_phone,
            open: to_mac,
            sent_seq: 0,
            taken_seq: 0,
        };
        let (events, got) = std::sync::mpsc::channel();
        let mailbox = Mailbox::new(
            end,
            || AT,
            move |event| {
                if let Event::Message(message) = event {
                    let _ = events.send(message);
                }
            },
        );
        let server = listen_on(&mailbox, "127.0.0.1:0").unwrap();
        let wait = std::time::Duration::from_secs(10);
        let connect = || {
            let (phone, _) =
                tungstenite::connect(format!("ws://127.0.0.1:{}", server.port)).unwrap();
            if let tungstenite::stream::MaybeTlsStream::Plain(tcp) = phone.get_ref() {
                tcp.set_read_timeout(Some(wait)).unwrap();
            }
            phone
        };
        let ping = tungstenite::Message::text(r#"{"t":"ping"}"#);
        let mut stranger = connect();
        stranger.send(ping.clone()).unwrap();
        assert!(stranger.read().unwrap().is_close());

        let mut phone = connect();
        let sealed =
            |seq: u64, message: Value| seal_message(&to_mac, "pair-1", seq, AT, &message).unwrap();
        let mut say = |frame: Value| {
            phone
                .send(tungstenite::Message::text(frame.to_string()))
                .unwrap();
        };
        let proof = "x".repeat(128);
        let hello = json!({"kind": "direct", "hosts": ["127.0.0.1"], "proof": proof});
        say(json!({"t": "auth", "box": sealed(1, hello)}));
        assert_eq!(got.recv_timeout(wait).unwrap()["kind"], "direct");
        let request = json!({"kind": "request", "id": "r1", "call": {"method": "sessions"}});
        say(json!({"t": "send", "box": sealed(2, request)}));
        let asked = got.recv_timeout(wait).unwrap();
        assert_eq!(
            (&asked["kind"], &asked["id"]),
            (&json!("request"), &json!("r1"))
        );
        mailbox
            .send_after_frame(&json!({"kind": "response", "id": "r1", "result": {"rows": []}}))
            .unwrap();
        let mut read = || -> Value {
            let frame = phone.read().unwrap();
            serde_json::from_str(frame.to_text().unwrap()).unwrap()
        };
        let ready = read();
        assert_eq!(ready["t"], "ready");
        assert_eq!(ready["ping"], true);
        assert!(ready.get("proof").is_none());
        let Opened::Message { seq, message } =
            open_message(&to_phone, "pair-1", ready["box"].as_str().unwrap(), 0)
        else {
            panic!("the Mac did not prove its identity");
        };
        assert_eq!(message, json!({"kind": "direct", "proof": proof}));
        let answer = read();
        assert_eq!(answer["t"], "msg");
        let Opened::Message { message, .. } =
            open_message(&to_phone, "pair-1", answer["box"].as_str().unwrap(), seq)
        else {
            panic!("the answer does not open: {answer}");
        };
        assert_eq!(
            message,
            json!({"kind": "response", "id": "r1", "result": {"rows": []}})
        );
        phone.send(ping).unwrap();
        assert_eq!(phone.read().unwrap().to_text().unwrap(), r#"{"t":"pong"}"#);

        let mut older = connect();
        let auth = json!({"t": "auth", "box": sealed(3, json!({"kind": "direct"}))});
        older
            .send(tungstenite::Message::text(auth.to_string()))
            .unwrap();
        let ready: Value = serde_json::from_str(older.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(ready, json!({"t": "ready", "ping": true}));
        server.close();
    }

    #[test]
    fn hosts_put_the_tailnet_first() {
        let ifconfig = "lo0: flags\n\tinet 127.0.0.1 netmask 0xff000000\nen0: flags\n\tinet 192.168.1.5 netmask\n\tinet 169.254.3.3 netmask\nutun4:\n\tinet 100.101.1.2 --> 100.101.1.2\n\tinet 198.18.0.1 netmask";
        assert_eq!(dialable(ifconfig), ["100.101.1.2", "192.168.1.5"]);
    }
}
