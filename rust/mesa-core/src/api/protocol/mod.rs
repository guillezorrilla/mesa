//! One explicit local exchange. The desktop follows the same events the CLI collects.
mod graphql;
mod grpc;
mod kafka;
mod mcp;
mod messages;
mod mqtt;
mod soap;
mod socket_io;
mod sse;
mod timed_socket;
mod websocket;
mod wire;

use super::{
    Pair, SendInput, input,
    transport::{CONFIRM_ORIGIN, Resolved},
};
use crate::cli::{
    dispatch::Call,
    output::{Failure, say_data},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};
use std::process::ExitCode;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Client {
    Kafka(kafka::Config),
    #[serde(rename = "Socket.IO")]
    SocketIo {
        event: String,
        expected: String,
    },
    #[serde(rename = "MQTT")]
    Mqtt(mqtt::Config),
    WebSocket {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        binary: Option<bool>,
        expected: String,
    },
    #[serde(rename = "gRPC")]
    Grpc {
        schema: String,
        method: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        expected: String,
    },
    GraphQL {
        schema: String,
        operation_name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stream: Option<bool>,
        variables: String,
    },
    #[serde(rename = "MCP")]
    Mcp {
        method: String,
    },
    #[serde(rename = "SOAP")]
    Soap {
        action: String,
        #[serde(default, skip_serializing_if = "soap::Version::is_default")]
        version: soap::Version,
    },
    #[serde(rename = "SSE")]
    Sse {
        last_event_id: String,
        event_name: String,
    },
}

pub(super) fn schema(call: &Call, source: &str) -> Result<ExitCode, Failure> {
    let queries = graphql::queries(source).map_err(Failure::usage)?;
    let text = queries
        .iter()
        .filter_map(|q| q["body"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    Ok(say_data(call.json, &json!(queries), &text))
}

fn line(value: Value) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{value}")
        .and_then(|_| out.flush())
        .map_err(|_| "Reader closed.".into())
}

pub(super) fn run(call: &Call) -> Result<ExitCode, Failure> {
    if call.values.given("follow") {
        line(json!({"type":"ready"})).map_err(Failure::internal)?;
        let mut source = String::new();
        let read = std::io::stdin()
            .lock()
            .take(8 << 20)
            .read_line(&mut source)
            .map_err(|_| String::from("Cannot read request."));
        let result = read.and_then(|size| {
            if size == 8 << 20 && !source.ends_with('\n') {
                return Err("Use a request line under 8 MiB.".into());
            }
            exchange(&source, true, &mut line)
        });
        let reason = result.as_ref().err().map(|message| match message.as_str() {
            CONFIRM_ORIGIN => "confirm_origin",
            reason => reason,
        });
        line(json!({"type":"end","ok":result.is_ok(),"reason":reason}))
            .map_err(Failure::internal)?;
        return Ok(if result.is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    let mut events = Vec::new();
    exchange(&input()?, false, &mut |event| {
        events.push(event);
        Ok(())
    })
    .map_err(|message| {
        if message == CONFIRM_ORIGIN {
            Failure::usage(message).with(json!({"reason":"confirm_origin"}))
        } else if events.is_empty() {
            Failure::usage(message)
        } else {
            Failure::internal(message).with(json!({"events":events}))
        }
    })?;
    let data = json!({"events":events});
    Ok(say_data(call.json, &data, &data.to_string()))
}

type Emit<'a> = dyn FnMut(Value) -> Result<(), String> + 'a;

fn exchange(source: &str, follow: bool, emit: &mut Emit<'_>) -> Result<(), String> {
    let SendInput {
        mut request,
        mut variables,
        authorization,
        connection,
        once,
        files,
        ..
    } = serde_json::from_str(source)
        .map_err(|_| "Pipe JSON containing a client request and variables.")?;
    variables.extend_from_slice(&once);
    request.validate()?;
    if !files.is_empty()
        || request
            .body_draft
            .as_ref()
            .is_some_and(super::BodyDraft::is_upload)
    {
        return Err("Use an HTTP request for file or multipart uploads.".into());
    }
    let client = request.client.as_ref().ok_or("Choose a protocol client.")?;
    if matches!(client, Client::Kafka(config) if config.consuming()) {
        request.body.clear();
    }
    let mut header = |key: &str, value: &str| {
        request.headers.push(Pair {
            key: key.into(),
            value: value.into(),
            enabled: true,
            description: String::new(),
        });
    };
    match client {
        Client::WebSocket { .. }
        | Client::SocketIo { .. }
        | Client::Kafka(_)
        | Client::Mqtt(_)
        | Client::Grpc { .. } => {}
        Client::GraphQL { schema, stream, .. } => {
            if !schema.trim().is_empty() {
                graphql::queries(schema)?;
            }
            header("Content-Type", "application/json");
            header(
                "Accept",
                if *stream == Some(true) {
                    "text/event-stream"
                } else {
                    "application/graphql-response+json, application/json"
                },
            );
        }
        Client::Mcp { method } => {
            mcp::validate(method)?;
            header("Content-Type", "application/json");
            header("Accept", "application/json, text/event-stream");
        }
        Client::Soap { action, version } => {
            if action.contains(['"', '\\']) || action.contains("{{") {
                return Err("Enter a literal, unquoted SOAP action.".into());
            }
            // SOAP 1.2 moved the action into the media type.
            match version {
                soap::Version::V11 => {
                    header("Content-Type", "text/xml; charset=utf-8");
                    header("SOAPAction", &format!("\"{action}\""));
                }
                soap::Version::V12 => header(
                    "Content-Type",
                    &format!("application/soap+xml; charset=utf-8; action=\"{action}\""),
                ),
            }
        }
        Client::Sse { last_event_id, .. } => {
            // A peer-supplied resume ID must never be expanded as an environment variable.
            if last_event_id.contains("{{") || last_event_id.len() > 1024 {
                return Err("Use a literal event ID up to 1024 bytes.".into());
            }
            header("Accept", "text/event-stream");
            if !last_event_id.is_empty() {
                header("Last-Event-ID", last_event_id);
            }
        }
    }
    request.method = if matches!(
        client,
        Client::Sse { .. }
            | Client::WebSocket { .. }
            | Client::SocketIo { .. }
            | Client::Kafka(_)
            | Client::Mqtt(_)
    ) {
        "GET"
    } else {
        "POST"
    }
    .into();
    request.settings.verify_tls = true;
    // The transport checks all preceding headers against the inherited one.
    request
        .prepare_send(&authorization)
        .map_err(|err| err.message)?;
    if matches!(request.auth, Some(super::Auth::Curl(_))) {
        return Err("Use header authorization for protocol clients.".into());
    }
    let origin = connection.protocol_origin()?;
    let client = request.client.as_ref().ok_or("Choose a protocol client.")?;
    let mut resolved = Resolved::new(&request, &variables, &[])?;
    match client {
        Client::GraphQL {
            operation_name,
            variables,
            ..
        } => {
            let body = graphql::payload(&resolved.body, operation_name, variables)?;
            resolved.set_json_body(body);
        }
        Client::Soap { version, .. } => {
            soap::fault(&resolved.body, *version)?;
        }
        Client::Sse { .. } => resolved.body.clear(),
        _ => {}
    }
    let confirm = !resolved.private.is_empty() || !once.is_empty();
    let mut private = std::mem::take(&mut resolved.private);
    private.extend(
        once.iter()
            .chain(variables.iter().filter(|v| super::sensitive(&v.key)))
            .map(|v| v.value.clone()),
    );
    // A peer may echo a binary body as a text frame.
    if confirm
        && matches!(
            client,
            Client::WebSocket {
                binary: Some(true),
                ..
            }
        )
        && let Ok(bytes) = data_encoding::BASE64.decode(resolved.body.as_bytes())
        && let Ok(text) = String::from_utf8(bytes)
    {
        private.push(text);
    }
    let scrub = super::transport::scrub(private)?;
    let emit = &mut |mut event: Value| {
        for (key, value) in event.as_object_mut().unwrap() {
            if !matches!(key.as_str(), "type" | "direction")
                && (key == "data" || !value.is_number())
            {
                scrub(value);
            }
        }
        emit(event)
    };
    let timeout = request.settings.timeout_ms;
    let addr = wire::validate(&resolved, origin, confirm)?;
    match client {
        Client::WebSocket { expected, binary } => websocket::send(
            resolved,
            addr,
            timeout,
            expected,
            if *binary == Some(true) {
                websocket::Mode::Binary
            } else {
                websocket::Mode::Text
            },
            follow,
            emit,
        ),
        Client::SocketIo { event, expected } => websocket::send(
            resolved,
            addr,
            timeout,
            expected,
            websocket::Mode::Event(event),
            follow,
            emit,
        ),
        Client::Kafka(config) => config.send(resolved, addr, timeout, emit),
        Client::Mqtt(config) => mqtt::send(resolved, addr, timeout, config, follow, emit),
        Client::Grpc {
            schema,
            method,
            expected,
        } => grpc::send(resolved, timeout, schema, method, expected, emit),
        Client::Mcp { method } => mcp::send(resolved, timeout, method, emit),
        _ => wire::send(resolved, timeout, client, emit),
    }
}
