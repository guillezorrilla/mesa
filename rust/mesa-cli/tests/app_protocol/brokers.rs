//! Minimal loopback peers. Verify the socket protocol without launching external services.
use super::{Duration, Live, Read, TcpListener, Value, Write, json, peers::follow};
use tungstenite::Message;

pub(super) fn socket_io(live: &Live, mut input: Value) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    input["request"]["url"] = json!(format!("ws://{}", listener.local_addr().unwrap()));
    input["request"]["client"] = json!({"kind":"Socket.IO","event":"ship","expected":"dock"});
    input["request"]["body"] = json!("hello");
    input["connection"]["origin"] = input["request"]["url"].clone();
    let peer = std::thread::spawn(move || {
        for _ in 0..2 {
            let (tcp, _) = listener.accept().unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut ws = tungstenite::accept(tcp).unwrap();
            ws.send(Message::text(r#"0{"sid":"local"}"#)).unwrap();
            assert_eq!(ws.read().unwrap(), Message::text("40"));
            ws.send(Message::text(r#"40{"sid":"ship"}"#)).unwrap();
            assert_eq!(ws.read().unwrap(), Message::text(r#"42["ship","hello"]"#));
            ws.send(Message::text("2")).unwrap();
            assert_eq!(ws.read().unwrap(), Message::text("3"));
            for text in ["dock", "away"] {
                ws.send(Message::text(format!("42{}", json!(["port", text]))))
                    .unwrap();
            }
            assert!(ws.read().is_err());
        }
    });
    for _ in 0..2 {
        follow(live, input.clone(), |next, _| {
            assert_eq!(next()["type"], "connected");
            assert_eq!(next()["sequence"], 1);
            assert_eq!(next()["matches"], true);
            let last = next();
            assert_eq!(last["sequence"], 3);
            assert_eq!(last["matches"], false);
            assert!(last["receivedAt"].is_number());
        });
    }
    peer.join().unwrap();
}

pub(super) fn kafka(live: &Live, mut input: Value) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let request = &mut input["request"];
    request["url"] = json!(format!("kafka://{}", listener.local_addr().unwrap()));
    request["headers"] = json!([]);
    request["client"] = json!({"kind":"Kafka","operation":"Produce","topic":"port","offset":"7","count":2,"expected":"dock"});
    request["body"] = json!("invalid");
    let send = |input: &Value| live.said(&["api", "protocol", "--json"], &input.to_string(), &[]);
    assert_eq!(send(&input)["ok"], false);
    input["request"]["client"]["schema"] = json!(r#"{"type":"string"}"#);
    input["request"]["body"] = json!("42");
    assert_eq!(send(&input)["ok"], false);
    let peer = std::thread::spawn(move || {
        let mut records = vec![];
        for produce in [true, false, false] {
            let (mut tcp, _) = listener.accept().unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            for offset in 7i64..=8 {
                let mut size = [0; 4];
                tcp.read_exact(&mut size).unwrap();
                let mut packet = vec![0; u32::from_be_bytes(size) as usize];
                tcp.read_exact(&mut packet).unwrap();
                let mut reply = 1i32.to_be_bytes().to_vec();
                if !produce {
                    reply.extend(0i32.to_be_bytes());
                }
                reply.extend(b"\0\0\0\x01\0\x04port\0\0\0\x01\0\0\0\0\0\0");
                if produce {
                    assert_eq!(&packet[..4], &[0, 0, 0, 3]);
                    assert_eq!(&packet[22..40], &reply[4..22]);
                    records = packet[44..].to_vec();
                    assert_eq!(records[16], 2);
                    assert!(records.ends_with(b"\"dock\"\0"));
                    records[..8].copy_from_slice(&7i64.to_be_bytes());
                    reply.extend(7i64.to_be_bytes());
                    reply.extend([0; 12]);
                } else {
                    assert_eq!(&packet[..4], &[0, 1, 0, 4]);
                    assert_eq!(&packet[49..57], &offset.to_be_bytes());
                    reply.extend(9i64.to_be_bytes());
                    reply.extend(9i64.to_be_bytes());
                    reply.extend((-1i32).to_be_bytes());
                    // Cut batch 8 inside its payload, then return it whole on the next fetch.
                    let mut batches = Vec::new();
                    if offset == 7 {
                        batches.extend_from_slice(&records);
                    }
                    batches.extend(8i64.to_be_bytes());
                    batches.extend(&records[8..]);
                    if offset == 7 {
                        batches.pop();
                    }
                    reply.extend((batches.len() as i32).to_be_bytes());
                    reply.extend(batches);
                }
                tcp.write_all(&(reply.len() as i32).to_be_bytes()).unwrap();
                tcp.write_all(&reply).unwrap();
                if produce {
                    break;
                }
            }
            // A cancelled fetch may already have sent the next request.
            std::io::copy(&mut tcp, &mut std::io::sink()).unwrap();
        }
    });
    input["request"]["body"] = json!(r#""dock""#);
    let result = send(&input);
    assert_eq!(result["data"]["events"][1]["offset"], "7", "{result}");
    input["request"]["body"] = json!("");
    input["request"]["client"]["operation"] = json!("Consume");
    let result = send(&input);
    let events = &result["data"]["events"];
    assert_eq!(events.as_array().unwrap().len(), 3, "{result}");
    assert_eq!(events[0]["type"], "connected");
    assert_eq!(events[1]["offset"], "7", "{result}");
    assert_eq!(events[1]["matches"], true);
    assert_eq!(events[2]["offset"], "8");
    assert_eq!(events[2]["matches"], true);
    input["request"]["client"]["count"] = json!(3);
    input["request"]["client"]["expected"] = json!("away");
    follow(live, input, |next, _| {
        assert_eq!(next()["type"], "connected");
        assert_eq!(next()["matches"], false);
        assert_eq!(next()["sequence"], 2);
    });
    peer.join().unwrap();
}
