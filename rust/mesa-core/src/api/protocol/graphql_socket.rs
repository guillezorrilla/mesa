//! A GraphQL operation over WebSocket, by the graphql-transport-ws protocol.
use super::peer::{Peer, Stream};
use super::{Emit, Resolved, graphql, websocket};
use serde_json::{Value, json};
use std::time::Duration;
use tungstenite::{Message, WebSocket};

const ENDED: &str = "GraphQL stream ended before the complete event.";

fn say(socket: &mut WebSocket<Stream>, message: Value) -> Result<(), String> {
    socket
        .send(Message::text(message.to_string()))
        .map_err(|_| websocket::FAILED.into())
}

/// The next message of the operation. A ping is answered on the way.
fn hear(socket: &mut WebSocket<Stream>) -> Result<Value, String> {
    loop {
        let text = match socket.read().map_err(|_| ENDED)? {
            Message::Text(text) => text,
            Message::Close(_) => return Err(ENDED.into()),
            _ => continue,
        };
        let message: Value =
            serde_json::from_str(&text).map_err(|_| "Expected a graphql-transport-ws message.")?;
        if message["type"] == "ping" {
            say(socket, json!({"type":"pong"}))?;
        } else if message["type"] != "pong" {
            return Ok(message);
        }
    }
}

pub(super) fn send(
    request: Resolved<'_>,
    peer: &Peer<'_>,
    timeout: u64,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    let limit = Duration::from_millis(timeout);
    let mut socket = websocket::open(&request, peer, limit, Some("graphql-transport-ws"))?;
    say(&mut socket, json!({"type":"connection_init"}))?;
    if hear(&mut socket)?["type"] != "connection_ack" {
        return Err("The server did not accept the GraphQL connection.".into());
    }
    emit(json!({"type":"connected"}))?;
    let operation: Value = serde_json::from_str(&request.body).map_err(|_| ENDED)?;
    say(
        &mut socket,
        json!({"id":"1","type":"subscribe","payload":operation}),
    )?;
    let mut bytes = 0;
    for sequence in 1..=500 {
        let mut message = hear(&mut socket)?;
        match message["type"].as_str() {
            Some("next") => {
                let text = message["payload"].take().to_string();
                bytes += text.len();
                if bytes > 4 << 20 {
                    break;
                }
                let mut result = graphql::response(&text)?;
                result["sequence"] = json!(sequence);
                emit(result)?;
            }
            Some("error") => {
                emit(json!({"type":"graphql","sequence":sequence,"data":null,
                    "errors":message["payload"]}))?;
                return Err("The server refused the GraphQL operation.".into());
            }
            Some("complete") => {
                let _ = socket.close(None);
                return Ok(());
            }
            _ => return Err("Expected a GraphQL next, error or complete message.".into()),
        }
    }
    Err("Stopped at the limit of 500 messages or 4 MiB.".into())
}
