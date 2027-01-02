//! A paired phone and its loopback broker, using the phone protocol's test vectors.

use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Child, Stdio};
use std::sync::LazyLock;
use std::time::Duration;

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use super::{Live, identity::encode, until};

/// A Structured session's host inside the fixture home.
pub fn host(live: &Live, id: &str) -> UnixListener {
    let dir = live.home.join(".mesa/default/hosts");
    std::fs::create_dir_all(&dir).unwrap();
    let listener = UnixListener::bind(dir.join(format!("{id}.sock"))).unwrap();
    listener.set_nonblocking(true).unwrap();
    listener
}

/// Read the next host request, leaving the reply to the fixture.
pub fn request(host: &UnixListener) -> (UnixStream, Value) {
    let mut next = None;
    until("a request to the host", || {
        match host.accept() {
            Ok((socket, _)) => next = Some(socket),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return false,
            Err(e) => panic!("accepting the host request: {e}"),
        }
        true
    });
    let socket = next.unwrap();
    socket.set_nonblocking(false).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut line = String::new();
    BufReader::new(&socket).read_line(&mut line).unwrap();
    (socket, serde_json::from_str(&line).unwrap())
}

pub const PHONE: &str = "keychain/mesa.default.phone.pairing";
static VECTORS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../packages/core/src/phone/protocol/vectors.json"
    ))
    .unwrap()
});

pub fn paired(live: &Live, broker: &str) {
    let pairing = json!({"broker": broker, "pairingId": VECTORS["pairingId"], "macToken": "tide",
        "privateKey": VECTORS["macPrivateKey"], "publicKey": VECTORS["macPublicKey"],
        "phoneKey": VECTORS["phonePublicKey"], "createdAt": "2026-01-01T10:00:00.000Z",
        "expiresAt": "2026-01-01T10:10:00.000Z", "pairedAt": "2026-01-01T10:01:00.000Z",
        "sentSeq": 0, "takenSeq": 0});
    live.write(PHONE, &pairing.to_string());
}

/// `mesa phone serve`, killed when the case ends.
pub struct Serves(pub Child);

impl Drop for Serves {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn serve(live: &Live) -> Serves {
    Serves(
        live.command(&["phone", "serve"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    )
}

/// Unpadded base64url from the vectors or a sealed box.
fn decode(value: &Value) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut bytes = Vec::new();
    let (mut bits, mut held) = (0u32, 0);
    for digit in value.as_str().unwrap().bytes() {
        let n = alphabet.iter().position(|&b| b == digit).unwrap();
        bits = (bits << 6) | n as u32;
        held += 6;
        if held >= 8 {
            held -= 8;
            bytes.push((bits >> held) as u8);
        }
    }
    bytes
}

fn key(name: &str) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &decode(&VECTORS[name])).unwrap())
}

fn aad() -> Aad<String> {
    Aad::from(format!(
        "mesa-phone/v1 {}",
        VECTORS["pairingId"].as_str().unwrap()
    ))
}

pub struct Phone {
    _serves: Serves,
    socket: WebSocket<TcpStream>,
    seq: u64,
}

impl Phone {
    pub fn connect(live: &Live) -> Phone {
        live.local_network();
        let broker = TcpListener::bind("127.0.0.1:0").unwrap();
        paired(live, &format!("http://{}", broker.local_addr().unwrap()));
        let mut serves = serve(live);
        broker.set_nonblocking(true).unwrap();
        let mut stream = None;
        until("the phone listener's connection", || {
            assert_eq!(serves.0.try_wait().unwrap(), None);
            match broker.accept() {
                Ok((tcp, _)) => stream = Some(tcp),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return false,
                Err(e) => panic!("accepting the phone listener: {e}"),
            }
            true
        });
        let tcp = stream.unwrap();
        tcp.set_nonblocking(false).unwrap();
        // The phone's call timeout also keeps a missed hook from passing on the 15 s fallback.
        tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut phone = Phone {
            _serves: serves,
            socket: tungstenite::accept(tcp).unwrap(),
            seq: 0,
        };
        assert_eq!(
            phone.frame(),
            json!({"t": "auth", "token": "tide", "ping": true})
        );
        phone.send(json!({"t": "ready"}));
        phone
    }

    /// The result of a successful call.
    pub fn call(&mut self, call: Value) -> Value {
        let mut reply = self.response(call);
        assert!(reply["error"].is_null(), "{reply}");
        reply["result"].take()
    }

    /// A call the phone waits longer for, as one that starts a session.
    pub fn slow(&mut self, call: Value) -> Value {
        let wait = |phone: &Phone, secs| {
            let limit = Some(Duration::from_secs(secs));
            phone.socket.get_ref().set_read_timeout(limit).unwrap();
        };
        wait(self, 90);
        let reply = self.response(call);
        wait(self, 10);
        reply
    }

    /// One request and its single-box reply through the loopback broker.
    pub fn response(&mut self, call: Value) -> Value {
        let id = self.ask("phoneToMacKey", call);
        let reply = self.read();
        assert_eq!(reply["kind"], "response", "{reply}");
        assert_eq!(reply["id"], id, "{reply}");
        reply
    }

    /// One request sealed with the vectors' `sealer`, taken by the Mac: its id.
    pub fn ask(&mut self, sealer: &str, call: Value) -> String {
        self.seq += 1;
        let id = self.seq.to_string();
        let request = json!({"v": 1, "seq": self.seq, "at": "2026-01-01T10:01:00.000Z",
            "kind": "request", "id": id, "call": call});
        let mut body = serde_json::to_vec(&request).unwrap();
        let mut sealed = decode(&VECTORS["nonce"]);
        sealed[..8].copy_from_slice(&self.seq.to_be_bytes());
        let nonce = Nonce::try_assume_unique_for_key(&sealed).unwrap();
        key(sealer)
            .seal_in_place_append_tag(nonce, aad(), &mut body)
            .unwrap();
        sealed.extend(body);
        self.send(json!({"t": "msg", "id": self.seq, "box": encode(&sealed)}));
        assert_eq!(self.frame(), json!({"t": "ack", "upTo": self.seq}));
        id
    }

    fn send(&mut self, frame: Value) {
        self.socket.send(Message::text(frame.to_string())).unwrap();
    }

    fn frame(&mut self) -> Value {
        let message = self.socket.read().expect("a frame from mesa phone serve");
        serde_json::from_str(message.to_text().unwrap()).unwrap()
    }

    pub fn read(&mut self) -> Value {
        let frame = self.frame();
        assert_eq!(frame["t"], "send", "{frame}");
        let mut sealed = decode(&frame["box"]);
        let (nonce, body) = sealed.split_at_mut(12);
        let nonce = Nonce::try_assume_unique_for_key(nonce).unwrap();
        let text = key("macToPhoneKey")
            .open_in_place(nonce, aad(), body)
            .unwrap();
        serde_json::from_slice(text).unwrap()
    }
}
