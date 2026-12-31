//! Peers behind TLS with an invented CA, and what may leave for another machine.
use super::{http, peers::packet, streams::Streams};
use crate::common::Live;
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio_stream::wrappers::TcpListenerStream;
use tungstenite::Message;

/// A TLS end in front of the plain peer at `target`, and the CA that signed it.
struct Front {
    addr: SocketAddr,
    ca: PathBuf,
}

fn front(live: &Live, target: SocketAddr, protocol: &str) -> Front {
    let mut authority = CertificateParams::new(vec![]).unwrap();
    authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    // LibreSSL takes a leaf with its issuer's name for a self-signed one.
    authority
        .distinguished_name
        .push(rcgen::DnType::CommonName, "Harbor CA");
    let authority = CertifiedIssuer::self_signed(authority, KeyPair::generate().unwrap()).unwrap();
    let key = KeyPair::generate().unwrap();
    let cert = CertificateParams::new(vec!["127.0.0.1".to_owned()])
        .unwrap()
        .signed_by(&key, &authority)
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let ca = live.home.join(format!("ca-{}.pem", addr.port()));
    std::fs::write(&ca, authority.pem()).unwrap();
    let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(
        vec![cert.der().clone()],
        rustls::pki_types::PrivateKeyDer::try_from(key.serialize_der()).unwrap(),
    )
    .unwrap();
    config.alpn_protocols = vec![protocol.into()];
    let config = Arc::new(config);
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let config = config.clone();
            std::thread::spawn(move || relay(client, target, config));
        }
    });
    Front { addr, ca }
}

/// One thread for both ways: a short read timeout on each side lets the other speak.
fn relay(client: TcpStream, target: SocketAddr, config: Arc<rustls::ServerConfig>) {
    let quiet = |e: &std::io::Error| {
        matches!(
            e.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        )
    };
    let mut tls = rustls::StreamOwned::new(rustls::ServerConnection::new(config).unwrap(), client);
    while tls.conn.is_handshaking() {
        if tls.conn.complete_io(&mut tls.sock).is_err() {
            return;
        }
    }
    let mut plain = TcpStream::connect(target).unwrap();
    let wait = Some(Duration::from_millis(5));
    tls.sock.set_read_timeout(wait).unwrap();
    plain.set_read_timeout(wait).unwrap();
    let mut buf = [0; 16384];
    loop {
        match tls.read(&mut buf) {
            Ok(0) => return,
            Ok(size) => plain.write_all(&buf[..size]).unwrap(),
            Err(e) if quiet(&e) => {}
            Err(_) => return,
        }
        match plain.read(&mut buf) {
            Ok(0) => {
                tls.conn.send_close_notify();
                let _ = tls.flush();
                return;
            }
            Ok(size) => {
                if tls
                    .write_all(&buf[..size])
                    .and_then(|_| tls.flush())
                    .is_err()
                {
                    return;
                }
            }
            Err(e) if quiet(&e) => {}
            Err(_) => return,
        }
    }
}

pub(super) fn input(url: &str, client: Value, body: &str) -> Value {
    json!({"variables":[],"request":{"id":"r","name":"Peer","url":url,"folder":"","method":"POST",
        "headers":[],"description":"","body":body,"client":client,
        "settings":{"timeoutMs":5000,"followRedirects":false,"verifyTls":true,"httpVersion":"Auto","maxRedirects":10}}})
}

pub(super) fn send(live: &Live, input: &Value) -> Value {
    live.said(&["api", "protocol", "--json"], &input.to_string(), &[])
}

fn reason(result: &Value) -> &str {
    assert_eq!(result["ok"], false, "{result}");
    result["error"]["message"].as_str().unwrap()
}

#[test]
fn api_protocol_tls_needs_a_trusted_peer() {
    let live = Live::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let peer = front(&live, listener.local_addr().unwrap(), "http/1.1");
    let origin = format!("wss://{}", peer.addr);
    let client = json!({"kind":"WebSocket","expected":"dock"});
    let mut draft = input(&origin, client, "hello");
    assert!(reason(&send(&live, &draft)).contains("TLS"));
    draft["connection"] = json!({"privateCa":peer.ca});
    let asked = send(&live, &draft);
    assert_eq!(asked["error"]["details"]["reason"], "confirm_origin");
    draft["connection"]["origin"] = json!(origin);
    let echo = std::thread::spawn(move || {
        // The refused handshake never reached this side.
        let (tcp, _) = listener.accept().unwrap();
        let mut socket = tungstenite::accept(tcp).unwrap();
        assert_eq!(socket.read().unwrap(), Message::text("hello"));
        socket.send(Message::text("dock 1")).unwrap();
        socket.close(None).unwrap();
        while socket.read().is_ok() {}
    });
    let result = send(&live, &draft);
    assert_eq!(result["data"]["events"][2]["data"], "dock 1", "{result}");
    echo.join().unwrap();
}

#[test]
fn api_protocol_another_machine_is_confirmed_and_private_values_need_tls() {
    let live = Live::new();
    let client = json!({"kind":"WebSocket","expected":""});
    let mut draft = input("ws://outside.invalid", client, "hello");
    let asked = send(&live, &draft);
    assert_eq!(asked["error"]["details"]["reason"], "confirm_origin");
    draft["connection"] = json!({"origin":"ws://outside.invalid"});
    draft["once"] =
        json!([{"key":"token","value":"invented-once","enabled":true,"description":""}]);
    draft["request"]["body"] = json!("{{token}}");
    assert!(reason(&send(&live, &draft)).contains("Use TLS"));
}

#[test]
fn api_protocol_mqtt_signs_in_over_tls_with_qos_2() {
    let live = Live::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let peer = front(&live, listener.local_addr().unwrap(), "mqtt");
    let broker = std::thread::spawn(move || {
        let (mut tcp, _) = listener.accept().unwrap();
        let hello = packet(&mut tcp, 0x10);
        assert!(hello.ends_with(b"\0\x04crew\0\x0dinvented-once"));
        tcp.write_all(&[0x20, 2, 0, 0]).unwrap();
        let sub = packet(&mut tcp, 0x82);
        tcp.write_all(&[0x90, 3, sub[0], sub[1], 2]).unwrap();
        let publish = packet(&mut tcp, 0x34);
        let id = [publish[6], publish[7]];
        tcp.write_all(&[0x50, 2, id[0], id[1]]).unwrap();
        assert_eq!(packet(&mut tcp, 0x62), id);
        tcp.write_all(&[0x70, 2, id[0], id[1]]).unwrap();
        tcp.write_all(b"\x30\x09\x00\x04portnew").unwrap();
        let _ = tcp.read(&mut [0]);
    });
    let origin = format!("mqtts://{}", peer.addr);
    let client = json!({"kind":"MQTT","topic":"port","expected":"new","qos":2});
    let mut draft = input(&origin, client, "dock");
    draft["request"]["auth"] = json!("basic");
    draft["connection"] = json!({"origin":origin,"privateCa":peer.ca,
        "credentials":{"username":"crew","password":"invented-once"}});
    let result = send(&live, &draft);
    let events = &result["data"]["events"];
    assert_eq!(events[0]["pendingAck"], true, "{result}");
    assert_eq!(events[2], json!({"type":"puback","messageSequence":1}));
    assert_eq!(events[3]["data"], "new");
    broker.join().unwrap();
}

#[test]
fn api_protocol_kafka_signs_in_before_it_reads() {
    let live = Live::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let peer = front(&live, listener.local_addr().unwrap(), "mqtt");
    let broker = std::thread::spawn(move || {
        let (mut tcp, _) = listener.accept().unwrap();
        assert!(kafka_packet(&mut tcp).ends_with(b"\0\x05PLAIN"));
        kafka_reply(&mut tcp, b"\0\0\0\0\0\x01\0\x05PLAIN");
        let login = kafka_packet(&mut tcp);
        assert_eq!(&login[..4], &[0, 36, 0, 0]);
        assert!(login.ends_with(b"\0crew\0invented-once"));
        // 58: SASL_AUTHENTICATION_FAILED.
        kafka_reply(&mut tcp, b"\0\x3a\xff\xff\0\0\0\0");
        assert_eq!(tcp.read(&mut [0]).unwrap_or(0), 0);
    });
    let origin = format!("kafkas://{}", peer.addr);
    let client = json!({"kind":"Kafka","operation":"Consume","topic":"port","offset":"0","count":1,"expected":""});
    let mut draft = input(&origin, client, "");
    draft["request"]["auth"] = json!("basic");
    draft["connection"] = json!({"origin":origin,"privateCa":peer.ca});
    assert!(reason(&send(&live, &draft)).contains("username"));
    draft["connection"]["credentials"] = json!({"username":"crew","password":"invented-once"});
    assert!(reason(&send(&live, &draft)).contains("refused this sign-in"));
    broker.join().unwrap();
}

fn kafka_packet(tcp: &mut TcpStream) -> Vec<u8> {
    let mut size = [0; 4];
    tcp.read_exact(&mut size).unwrap();
    let mut packet = vec![0; u32::from_be_bytes(size) as usize];
    tcp.read_exact(&mut packet).unwrap();
    packet
}

/// A Kafka answer to correlation 1.
fn kafka_reply(tcp: &mut TcpStream, body: &[u8]) {
    let mut reply = ((body.len() + 4) as i32).to_be_bytes().to_vec();
    reply.extend(1i32.to_be_bytes());
    reply.extend(body);
    tcp.write_all(&reply).unwrap();
}

#[test]
fn api_protocol_grpc_reads_the_contract_from_the_server() {
    let live = Live::new();
    for old in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let peer = front(&live, listener.local_addr().unwrap(), "h2");
        let (stop, done) = tokio::sync::oneshot::channel::<()>();
        let server = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async {
                let (_reporter, health) = tonic_health::server::health_reporter();
                let reflection = || {
                    tonic_reflection::server::Builder::configure()
                        .register_encoded_file_descriptor_set(tonic_health::pb::FILE_DESCRIPTOR_SET)
                };
                let tcp = tokio::net::TcpListener::from_std(listener).unwrap();
                tonic::transport::Server::builder()
                    .add_service(health)
                    .add_service(Streams)
                    .add_optional_service((!old).then(|| reflection().build_v1().unwrap()))
                    .add_optional_service(old.then(|| reflection().build_v1alpha().unwrap()))
                    .serve_with_incoming_shutdown(TcpListenerStream::new(tcp), async {
                        let _ = done.await;
                    })
                    .await
                    .unwrap();
            });
        });
        let origin = format!("https://{}", peer.addr);
        let client = json!({"kind":"gRPC","schema":"","method":"grpc.health.v1.Health/Check","expected":"SERVING"});
        let mut draft = input(&origin, client, "{}");
        draft["connection"] = json!({"origin":origin,"privateCa":peer.ca});
        let called = send(&live, &draft);
        assert_eq!(called["data"]["events"][0]["matches"], true, "{called}");
        draft["describe"] = json!(true);
        let listed = send(&live, &draft);
        let methods = listed["data"]["events"][0]["methods"].as_array().unwrap();
        let watch = methods
            .iter()
            .find(|m| m["name"] == "grpc.health.v1.Health/Watch")
            .unwrap();
        assert_eq!(watch["input"], json!({"service":""}));
        assert_eq!(watch["serverStreaming"], true);
        stop.send(()).unwrap();
        server.join().unwrap();
    }
}

#[test]
fn api_protocol_http_clients_trust_only_the_private_ca() {
    let live = Live::new();
    let plain = http::serve(&live, |req| {
        assert_eq!(req.header("x-api-key"), Some("invented-once"));
        let reply = json!({"model":"tide-1","choices":[{"message":{"content":"dock"},"finish_reason":"stop"}],
            "usage":{"prompt_tokens":3,"completion_tokens":1}});
        Some((
            200,
            "Content-Type: application/json\r\n".into(),
            reply.to_string().into_bytes(),
        ))
    });
    let peer = front(
        &live,
        plain.trim_start_matches("http://").parse().unwrap(),
        "http/1.1",
    );
    live.tool(
        "curl",
        r#"config=$(cat)
printf '%s\n' "$config" | grep -q '^url = "https://127\.0\.0\.1:' || exit 97
printf '%s\n' "$config" | grep -q '^cacert = "/' || exit 60
exec /usr/bin/curl "$@" <<CONFIG
$config
CONFIG
"#,
    );
    let origin = format!("https://{}", peer.addr);
    let client = json!({"kind":"AI","provider":"OpenAI","model":"tide-1","expected":"dock"});
    let mut draft = input(&format!("{origin}/v1/chat/completions"), client, "Where?");
    draft["request"]["headers"] =
        json!([{"key":"X-API-Key","value":"{{key}}","enabled":true,"description":""}]);
    draft["once"] = json!([{"key":"key","value":"invented-once","enabled":true,"description":""}]);
    draft["connection"] = json!({"origin":origin});
    assert!(reason(&send(&live, &draft)).contains("TLS"));
    draft["connection"]["privateCa"] = json!(peer.ca);
    let result = send(&live, &draft);
    assert_eq!(result["data"]["events"][1]["matches"], true, "{result}");
}

#[test]
fn api_jar_supplies_the_certificate_kept_for_an_origin() {
    let live = Live::new();
    let base = http::serve(&live, |_| Some((200, String::new(), b"port".to_vec())));
    let target = base.trim_start_matches("http://").parse().unwrap();
    let peer = front(&live, target, "http/1.1");
    live.tool("curl", r#"exec /usr/bin/curl --noproxy '*' "$@""#);
    let origin = format!("https://{}", peer.addr);
    let mut draft = input(&format!("{origin}/ships"), Value::Null, "");
    draft["request"].as_object_mut().unwrap().remove("client");
    draft["request"]["method"] = json!("GET");
    draft["request"]["settings"]["privateCa"] = json!(true);
    draft["connection"] = json!({"origin":origin});
    draft["jar"] = json!("west");
    let send = |draft: &Value| live.said(&["api", "send", "--json"], &draft.to_string(), &[]);
    assert_eq!(send(&draft)["ok"], false);
    let kept =
        json!({"workspace":"west","action":"setCertificates","origin":origin,"privateCa":peer.ca});
    let listed = live.said(&["api", "jar", "--json"], &kept.to_string(), &[]);
    assert_eq!(
        listed["data"]["certificates"][0]["origin"], origin,
        "{listed}"
    );
    let result = send(&draft);
    assert_eq!(result["data"]["body"], "port", "{result}");
    let missing = json!({"workspace":"west","action":"setCertificates","origin":origin,"privateCa":"/none.pem"});
    assert_eq!(
        live.said(&["api", "jar", "--json"], &missing.to_string(), &[])["ok"],
        false
    );
}
