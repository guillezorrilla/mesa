//! Peers that keep their end open until the protocol client stops.
use super::{Duration, Live, TcpListener, Value, Write, http, json, peers::follow};
use tungstenite::Message;

pub(super) fn graphql(live: &Live, mut input: Value) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    input["request"]["url"] = json!(format!("{origin}/open"));
    input["connection"] = json!({"origin":origin});
    let peer = std::thread::spawn(move || {
        let (mut tcp, _) = listener.accept().unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let request = http::Request::read(&tcp).unwrap();
        assert_eq!(request.header("accept"), Some("text/event-stream"));
        tcp.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\nevent: complete\r\n\r\n",
        )
        .unwrap();
        // No Content-Length and no EOF until Mesa stops curl.
        assert_eq!(std::io::copy(&mut tcp, &mut std::io::sink()).unwrap(), 0);
    });
    let result = live.said(&["api", "protocol", "--json"], &input.to_string(), &[]);
    assert_eq!(result["ok"], true, "{result}");
    peer.join().unwrap();
}

pub(super) fn binary(live: &Live, mut input: Value) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("ws://{}", listener.local_addr().unwrap());
    input["request"]["url"] = json!(format!("{origin}/binary"));
    input["connection"] = json!({"origin":origin});
    input["request"]["client"] = json!({"kind":"WebSocket","binary":true,"expected":""});
    input["request"]["body"] = json!("{{token}}");
    input["request"]["headers"] = json!([]);
    input["variables"][0]["value"] = json!("aW52ZW50ZWQtYmluYXJ5");
    const PRIVATE: &[u8] = b"invented-binary";
    // The outgoing payload, binary echo and text echo all count.
    const REST: usize = (4 << 20) - 3 * PRIVATE.len();
    let peer = std::thread::spawn(move || {
        for extra_incoming in [true, false] {
            let (tcp, _) = listener.accept().unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut socket = tungstenite::accept(tcp).unwrap();
            let frame = socket.read().unwrap();
            assert_eq!(frame, Message::binary(PRIVATE));
            socket.send(frame).unwrap();
            socket.send(Message::text("invented-binary")).unwrap();
            socket.send(Message::binary(vec![255; REST])).unwrap();
            if extra_incoming {
                socket.send(Message::binary(vec![1])).unwrap();
            }
            // An over-budget write must never reach the peer.
            assert!(matches!(
                socket.read(),
                Err(tungstenite::Error::Protocol(
                    tungstenite::error::ProtocolError::ResetWithoutClosingHandshake
                ))
            ));
        }
    });
    for extra_incoming in [true, false] {
        follow(live, input.clone(), |next, stdin| {
            assert_eq!(next()["type"], "connected");
            assert_eq!(next()["binaryBytes"], PRIVATE.len());
            let echo = next();
            assert_eq!(echo["binaryBytes"], PRIVATE.len());
            assert_eq!(echo["data"], "");
            assert_eq!(next()["data"], "[redacted]");
            assert_eq!(next()["binaryBytes"], REST);
            if !extra_incoming {
                writeln!(stdin, "{}", json!({"message":"AQ=="})).unwrap();
            }
            let end = next();
            assert_eq!(end["type"], "end");
            assert_eq!(end["ok"], false);
            assert!(end["reason"].as_str().unwrap().contains("4 MiB"));
        });
    }
    peer.join().unwrap();
}
