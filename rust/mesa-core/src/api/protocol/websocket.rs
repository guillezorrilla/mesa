//! One local socket per invocation. Only an explicit follow accepts more sends.
use super::timed_socket::TimedSocket;
use super::{Emit, Resolved};
use super::{messages::Messages, socket_io};
use serde_json::json;
use std::io::ErrorKind;
use std::net::SocketAddr;

use std::time::{Duration, Instant};
use tungstenite::client::{IntoClientRequest, client_with_config};
use tungstenite::http::HeaderName;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, Message};

#[derive(Clone, Copy)]
pub(super) enum Mode<'a> {
    Text,
    Binary,
    Event(&'a str),
}

const FAILED: &str = "WebSocket connection failed. Check the peer and timeout.";
pub(super) fn send(
    mut request: Resolved<'_>,
    addr: SocketAddr,
    timeout: u64,
    expected: &str,
    mode: Mode<'_>,
    follow: bool,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    if let Mode::Event(name) = mode {
        socket_io::prepare(&mut request.url, name)?;
    }
    let mut upgrade = request
        .url
        .as_str()
        .into_client_request()
        .map_err(|_| FAILED)?;
    for (key, value) in request.headers {
        let key = HeaderName::from_bytes(key.as_bytes()).map_err(|_| FAILED)?;
        if matches!(key.as_str(), "upgrade" | "connection")
            || key.as_str().starts_with("sec-websocket-")
        {
            return Err("WebSocket handshake headers are set automatically.".into());
        }
        upgrade
            .headers_mut()
            .append(key, value.parse().map_err(|_| "Invalid WebSocket header.")?);
    }
    let limit = Duration::from_millis(timeout);
    let start = Instant::now();
    let tcp = TimedSocket::connect(addr, limit).map_err(|_| FAILED)?;
    let config = WebSocketConfig::default()
        .max_frame_size(Some(4 << 20))
        .max_message_size(Some(4 << 20));
    let (mut socket, _) = client_with_config(upgrade, tcp, Some(config))
        .map_err(|_| "WebSocket upgrade failed. Check the URL and authorization.")?;
    if matches!(mode, Mode::Event(_)) {
        socket_io::join(&mut socket)?;
    }
    socket.get_mut().polling = true;
    emit(json!({"type":"connected"}))?;
    let mut messages = Messages::new(request.body, expected, follow);
    while start.elapsed() < limit {
        if let Some(text) = messages.next()? {
            let packet = match mode {
                Mode::Event(name) => Message::text(format!("42{}", json!([name, text]))),
                Mode::Text => Message::text(text.clone()),
                Mode::Binary => Message::binary(
                    data_encoding::BASE64
                        .decode(text.as_bytes())
                        .map_err(|_| "Enter a padded base64 message.")?,
                ),
            };
            let size = packet.len();
            socket.send(packet).map_err(|_| FAILED)?;
            if matches!(mode, Mode::Binary) {
                messages.record("Sent", &format!("Binary frame ({size} bytes)"), emit)?;
            } else {
                messages.record("Sent", &text, emit)?;
            }
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                if matches!(mode, Mode::Event(_)) {
                    let Some(data) = socket_io::receive(&mut socket, &text)? else {
                        continue;
                    };
                    messages.record("Received", data, emit)?;
                } else {
                    messages.record("Received", &text, emit)?;
                }
                if !follow {
                    socket.close(None).map_err(|_| FAILED)?;
                    return Ok(());
                }
            }
            Ok(Message::Close(frame)) => {
                let _ = socket.flush();
                let code = frame.map(|frame| u16::from(frame.code));
                emit(json!({"type":"closed","code":code}))?;
                if code.is_some_and(|code| !matches!(code, 1000 | 1001)) {
                    return Err("The peer closed the WebSocket with an error.".into());
                }
                return Ok(());
            }
            Ok(Message::Binary(bytes)) => {
                if matches!(mode, Mode::Event(_)) {
                    return Err("Socket.IO binary attachments are unsupported.".into());
                }
                // Arbitrary binary payloads cannot be scrubbed as text.
                let summary = format!("Binary frame ({} bytes)", bytes.len());
                let text = std::str::from_utf8(&bytes).unwrap_or(&summary);
                messages.record("Received", text, &mut |mut event| {
                    event["binaryBytes"] = json!(bytes.len());
                    emit(event)
                })?;
                if !follow {
                    socket.close(None).map_err(|_| FAILED)?;
                    return Ok(());
                }
            }
            Ok(_) => {}
            Err(Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return Err(FAILED.into()),
        }
    }
    Err("WebSocket timed out. Connect again to start a new session.".into())
}
