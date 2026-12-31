use crate::common::Live;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::Stdio;
use std::time::Duration;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::service::interceptor::InterceptedService;
use tungstenite::Message;

pub(super) fn follow(
    live: &Live,
    input: Value,
    check: impl FnOnce(&dyn Fn() -> Value, &mut std::process::ChildStdin),
) {
    started(
        live,
        &["api", "protocol", "--follow", "--json"],
        input,
        check,
    );
}

/// A command that reads its setup after `ready` and prints JSON lines until it is stopped.
pub(super) fn started(
    live: &Live,
    args: &[&str],
    input: Value,
    check: impl FnOnce(&dyn Fn() -> Value, &mut std::process::ChildStdin),
) {
    let mut child = Running(
        live.command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let out = child.0.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines() {
            if tx.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let next = || {
        let line = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!line.contains("invented-"));
        serde_json::from_str::<Value>(&line).unwrap()
    };
    assert_eq!(next()["type"], "ready");
    let stdin = child.0.stdin.as_mut().unwrap();
    writeln!(stdin, "{input}").unwrap();
    check(&next, stdin);
    child.0.kill().unwrap();
    assert!(!child.0.wait().unwrap().success());
}

/// Also stopped when a check fails, as it would run on.
struct Running(std::process::Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(super) fn websocket(live: &Live, mut input: Value) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    input["request"]["url"] = json!(format!("ws://{}/ship", listener.local_addr().unwrap()));
    input["request"]["client"] = json!({"kind":"WebSocket","expected":"dock"});
    input["request"]["body"] = json!("hello");
    let mut unconfirmed = input.clone();
    unconfirmed["request"]["headers"] = json!([{
        "key":"X-Password","value":"{{token}}","enabled":true,"description":""
    }]);
    follow(live, unconfirmed, |next, _| {
        assert_eq!(
            next(),
            json!({"type":"end","ok":false,"reason":"confirm_origin"})
        );
    });
    input["connection"]["origin"] = json!(format!("ws://{}", listener.local_addr().unwrap()));
    let peer = std::thread::spawn(move || {
        for _ in 0..2 {
            let (tcp, _) = listener.accept().unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut socket = tungstenite::accept_hdr(
                tcp,
                |req: &tungstenite::handshake::server::Request, response| {
                    assert_eq!(req.headers()["authorization"], "Bearer invented-once");
                    assert_eq!(req.headers()["x-fleet"], "blue");
                    Ok(response)
                },
            )
            .unwrap();
            assert_eq!(socket.read().unwrap(), Message::text("hello"));
            socket.send(Message::text("dock 1")).unwrap();
            socket
                .send(Message::text(
                    r#"{"password":"invented-unsafe","port":"sea"}"#,
                ))
                .unwrap();
            assert_eq!(socket.read().unwrap(), Message::text("where?"));
            socket.send(Message::text("invented-once")).unwrap();
            socket.send(Message::binary(vec![255, 0])).unwrap();
            assert!(matches!(
                socket.read(),
                Err(tungstenite::Error::Protocol(
                    tungstenite::error::ProtocolError::ResetWithoutClosingHandshake
                ))
            ));
        }
    });
    for _ in 0..2 {
        follow(live, input.clone(), |next, stdin| {
            assert_eq!(next()["type"], "connected");
            assert_eq!(next()["direction"], "Sent");
            let first = next();
            assert_eq!(first["data"], "dock 1");
            assert_eq!(first["sequence"], 2);
            assert_eq!(first["matches"], true);
            let second = next();
            assert_eq!(second["matches"], false);
            assert_eq!(second["data"], r#"{"password":"[redacted]","port":"sea"}"#);
            writeln!(stdin, "{}", json!({"message":"where?"})).unwrap();
            assert_eq!(next()["sequence"], 4);
            assert_eq!(next()["data"], "[redacted]");
            assert_eq!(next()["binaryBytes"], 2);
        });
    }
    peer.join().unwrap();
    input["request"]["url"] = json!("ws://outside.invalid");
    let invalid = live.said(&["api", "protocol", "--json"], &input.to_string(), &[]);
    assert!(
        invalid["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Use TLS")
    );
}

const CONTRACT: &str = r#"syntax = "proto3";
package grpc.health.v1;
service Health {
  rpc Check (Question) returns (Answer);
  rpc Watch (Question) returns (stream Answer);
}
service Streams {
  rpc Collect (stream Question) returns (Question);
  rpc Bidi (stream Question) returns (stream Question);
}
message Question { string service = 1; }
message Answer { enum State { UNKNOWN = 0; SERVING = 1; } State status = 1; }
"#;

pub(super) fn grpc(live: &Live, mut input: Value) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    input["request"]["url"] = json!(format!("http://{}", listener.local_addr().unwrap()));
    input["connection"]["origin"] = input["request"]["url"].clone();
    input["request"]["client"] =
        json!({"kind":"gRPC","schema":CONTRACT,"method":"grpc.health.v1.Health/Check"});
    input["request"]["body"] = json!("{}");
    let (stop, done) = tokio::sync::oneshot::channel();
    let peer = std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let (_reporter, service) = tonic_health::server::health_reporter();
                let checked = InterceptedService::new(service, |req: tonic::Request<()>| {
                    assert_eq!(
                        req.metadata().get("authorization").unwrap(),
                        "Bearer invented-once"
                    );
                    assert_eq!(req.metadata().get("x-fleet").unwrap(), "blue");
                    Ok(req)
                });
                let tcp = tokio::net::TcpListener::from_std(listener).unwrap();
                tonic::transport::Server::builder()
                    .add_service(checked)
                    .add_service(super::streams::Streams)
                    .serve_with_incoming_shutdown(TcpListenerStream::new(tcp), async {
                        let _ = done.await;
                    })
                    .await
                    .unwrap();
            });
    });
    let send = |input: &Value| {
        let result = live.said(&["api", "protocol", "--json"], &input.to_string(), &[]);
        assert!(!result.to_string().contains("invented-"));
        result
    };
    input["request"]["client"]["expected"] = json!("SERVING");
    let result = send(&input);
    assert_eq!(result["data"]["events"][0]["matches"], true);
    assert_eq!(
        result["data"]["events"][0]["data"]["status"], "SERVING",
        "{result}"
    );
    assert_eq!(result["data"]["events"][1]["code"], 0);
    assert!(
        result["data"]["events"][1]["headers"]
            .as_array()
            .unwrap()
            .contains(&json!("content-type"))
    );
    input["request"]["body"] = json!(r#"{"service":"missing"}"#);
    assert!(
        send(&input)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("NotFound")
    );
    input["request"]["body"] = json!(r#"{"badField":true}"#);
    assert_eq!(send(&input)["ok"], false);
    input["request"]["client"]["method"] = json!("grpc.health.v1.Streams/Bidi");
    input["request"]["body"] = json!("{}\ninvalid");
    assert!(
        send(&input)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("JSON message")
    );
    input["request"]["body"] = json!("{\"service\":\"dock\"}\n{\"service\":\"away\"}");
    input["request"]["client"]["expected"] = json!("dock");
    let bidi = send(&input);
    let events = &bidi["data"]["events"];
    assert_eq!(events[0]["data"]["service"], "dock", "{bidi}");
    assert_eq!(events[0]["matches"], true);
    assert_eq!(events[1]["data"]["service"], "away");
    assert_eq!(events[1]["matches"], false);
    assert_eq!(events[2]["code"], 0);
    assert_eq!(events.as_array().unwrap().len(), 3);
    input["request"]["client"]["method"] = json!("grpc.health.v1.Streams/Collect");
    let collect = send(&input);
    let events = &collect["data"]["events"];
    assert_eq!(events[0]["data"]["service"], "2 messages", "{collect}");
    assert_eq!(events[1]["code"], 0);
    assert_eq!(events.as_array().unwrap().len(), 2);
    input["request"]["body"] = json!("{}");
    input["request"]["client"]["method"] = json!("grpc.health.v1.Health/Watch");
    follow(live, input, |next, _| {
        assert_eq!(next()["data"]["status"], "SERVING")
    });
    stop.send(()).unwrap();
    peer.join().unwrap();
}

/// An MQTT packet. All in these fixtures have a single-byte remaining length.
pub(super) fn packet(tcp: &mut impl Read, kind: u8) -> Vec<u8> {
    let mut header = [0; 2];
    tcp.read_exact(&mut header).unwrap();
    assert_eq!(header[0], kind);
    assert!(header[1] < 128);
    let mut data = vec![0; header[1] as usize];
    tcp.read_exact(&mut data).unwrap();
    data
}

pub(super) fn mqtt(live: &Live, mut input: Value) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let request = &mut input["request"];
    request["url"] = json!(format!("mqtt://{}", listener.local_addr().unwrap()));
    request["headers"] = json!([]);
    request["client"] = json!({"kind":"MQTT","topic":"port","expected":"new"});
    request["body"] = json!("dock");
    request["settings"]["timeoutMs"] = json!(5000);
    input["connection"]["origin"] = input["request"]["url"].clone();
    let peer = std::thread::spawn(move || {
        for (grant, cancel) in [(0, false), (1, false), (1, true), (0x80, false)] {
            let (mut tcp, _) = listener.accept().unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            packet(&mut tcp, 0x10);
            tcp.write_all(&[0x20, 2, 0, 0]).unwrap();
            let sub = packet(&mut tcp, 0x82);
            assert_eq!(&sub[2..8], b"\x00\x04port");
            let qos = sub[8];
            assert_eq!(qos, if grant == 0x80 { 1 } else { grant });
            // MQTT permits a matching publish before the subscription acknowledgement.
            tcp.write_all(b"\x31\x09\x00\x04portold").unwrap();
            tcp.write_all(&[0x90, 3, sub[0], sub[1], grant]).unwrap();
            if grant == 0x80 {
                assert_eq!(tcp.read(&mut [0]).unwrap(), 0);
                continue;
            }
            let publish = packet(&mut tcp, if qos == 0 { 0x30 } else { 0x33 });
            let body = if qos == 0 { 6 } else { 8 };
            assert_eq!(&publish[..6], b"\x00\x04port");
            assert_eq!(&publish[body..], b"dock");
            // A matching reply is not the broker's acknowledgement.
            tcp.write_all(b"\x30\x09\x00\x04portnew").unwrap();
            if qos == 1 && !cancel {
                tcp.write_all(&[0x40, 2, publish[6], publish[7]]).unwrap();
            }
            // Let the client drain the final publish before the broker closes.
            assert_eq!(tcp.read(&mut [0]).unwrap(), 0);
        }
    });
    for qos in [0, 1] {
        if qos == 1 {
            input["request"]["client"]["qos"] = json!(qos);
            input["request"]["client"]["retain"] = json!(true);
        }

        let result = live.said(&["api", "protocol", "--json"], &input.to_string(), &[]);
        assert_eq!(result["ok"], true, "{result}");

        let events = &result["data"]["events"];
        assert_eq!(events[0]["data"], "old");
        assert_eq!(events[2]["direction"], "Sent");
        assert_eq!(events[3]["data"], "new");
        assert_eq!(events[0]["retained"], true);
        assert_eq!(events[2]["qos"], qos);
        if qos == 1 {
            assert_eq!(events[4], json!({"type":"puback","messageSequence":2}));
        }
    }
    follow(live, input.clone(), |next, stdin| {
        assert_eq!(next()["data"], "old");
        assert_eq!(next()["pendingAck"], true);
        assert_eq!(next()["sequence"], 2);
        assert_eq!(next()["data"], "new");
        writeln!(stdin, "{}", json!({"message":"queued"})).unwrap();
    });
    input["request"]["body"] = json!("");
    let refused = live.said(&["api", "protocol", "--json"], &input.to_string(), &[]);
    assert_eq!(
        refused["error"]["message"],
        "The broker refused the MQTT subscription."
    );
    peer.join().unwrap();
}
