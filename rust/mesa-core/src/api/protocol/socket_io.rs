//! Socket.IO 4 over Engine.IO 4 WebSocket, default namespace and named text events.
use serde_json::Value;
use std::io::{Read, Write};
use tungstenite::{Message, WebSocket};
use url::Url;

const HANDSHAKE: &str = "Expected a Socket.IO 4 handshake on the default namespace.";

pub(super) fn prepare(url: &mut Url, name: &str) -> Result<(), String> {
    if name.trim().is_empty()
        || name.len() > 256
        || matches!(
            name,
            "connect"
                | "connect_error"
                | "disconnect"
                | "disconnecting"
                | "newListener"
                | "removeListener"
        )
    {
        return Err("Enter a non-reserved Socket.IO event name up to 256 bytes.".into());
    }
    if url
        .query_pairs()
        .any(|(key, _)| matches!(key.as_ref(), "EIO" | "transport" | "sid"))
    {
        return Err("Engine.IO sets EIO, transport and sid automatically.".into());
    }
    if url.path() == "/" {
        url.set_path("/socket.io/");
    }
    url.query_pairs_mut()
        .append_pair("EIO", "4")
        .append_pair("transport", "websocket");
    Ok(())
}

pub(super) fn join(socket: &mut WebSocket<impl Read + Write>) -> Result<(), String> {
    for prefix in ["0", "40"] {
        let Message::Text(text) = socket.read().map_err(|_| HANDSHAKE)? else {
            return Err(HANDSHAKE.into());
        };
        let payload = text.strip_prefix(prefix).ok_or(HANDSHAKE)?;
        let open: Value = serde_json::from_str(payload).map_err(|_| HANDSHAKE)?;
        if !open["sid"].is_string() {
            return Err(HANDSHAKE.into());
        }
        if prefix == "0" {
            socket.send(Message::text("40")).map_err(|_| HANDSHAKE)?;
        }
    }
    Ok(())
}

pub(super) fn receive<'a>(
    socket: &mut WebSocket<impl Read + Write>,
    text: &'a str,
) -> Result<Option<&'a str>, String> {
    if text == "2" {
        socket
            .send(Message::text("3"))
            .map_err(|_| "Engine.IO heartbeat failed.")?;
        return Ok(None);
    }
    if matches!(text, "1" | "41") {
        return Err("The server disconnected the Socket.IO session.".into());
    }
    let bad = "Expected a named Socket.IO event without binary data or acknowledgements.";
    let data = text.strip_prefix("42").ok_or(bad)?;
    let event: Value = serde_json::from_str(data).map_err(|_| bad)?;
    if !event[0].is_string() {
        return Err(bad.into());
    }
    Ok(Some(data))
}
