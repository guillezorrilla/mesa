//! One local socket per invocation. Only an explicit follow accepts more sends.
use super::peer::{Peer, Stream};
use super::{Emit, Resolved};
use super::{messages::Messages, socket_io};
use serde_json::json;
use std::io::ErrorKind;

use std::time::{Duration, Instant};
use tungstenite::client::{IntoClientRequest, client_with_config};
use tungstenite::http::{HeaderName, HeaderValue};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, Message, WebSocket};

#[derive(Clone, Copy)]
pub(super) enum Mode<'a> {
    Text,
    Binary,
    Event(&'a str),
}

pub(super) const FAILED: &str = "WebSocket connection failed. Check the peer and timeout.";

/// An open socket, with the request's own headers on its handshake.
pub(super) fn open(
    request: &Resolved<'_>,
    peer: &Peer<'_>,
    limit: Duration,
    protocol: Option<&'static str>,
) -> Result<WebSocket<Stream>, String> {
    let mut upgrade = request
        .url
        .as_str()
        .into_client_request()
        .map_err(|_| FAILED)?;
    for (key, value) in &request.headers {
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
    if let Some(name) = protocol {
        upgrade
            .headers_mut()
            .insert("sec-websocket-protocol", HeaderValue::from_static(name));
    }
    let config = WebSocketConfig::default()
        .max_frame_size(Some(4 << 20))
        .max_message_size(Some(4 << 20));
    let stream = peer.connect(limit, FAILED)?;
    client_with_config(upgrade, stream, Some(config))
        .map(|(socket, _)| socket)
        .map_err(|_| "WebSocket upgrade failed. Check the URL and authorization.".into())
}

pub(super) fn send(
    mut request: Resolved<'_>,
    peer: &Peer<'_>,
    timeout: u64,
    expected: &str,
    mode: Mode<'_>,
    follow: bool,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    if let Mode::Event(name) = mode {
        socket_io::prepare(&mut request.url, name)?;
    }
    let limit = Duration::from_millis(timeout);
    let start = Instant::now();
    let mut socket = open(&request, peer, limit, None)?;
    if matches!(mode, Mode::Event(_)) {
        socket_io::join(&mut socket)?;
    }
    socket.get_mut().poll();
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
            messages.check(if matches!(mode, Mode::Binary) {
                size
            } else {
                text.len()
            })?;
            socket.send(packet).map_err(|_| FAILED)?;
            if matches!(mode, Mode::Binary) {
                messages.binary("Sent", size, emit)?;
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
                messages.binary("Received", bytes.len(), emit)?;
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
