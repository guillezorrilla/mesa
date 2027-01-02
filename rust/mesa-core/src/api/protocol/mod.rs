//! One explicit exchange. The desktop follows the same events the CLI collects.
mod ai;
mod data;
mod graphql;
mod graphql_socket;
mod grpc;
mod kafka;
mod mcp;
mod messages;
mod mqtt;
mod peer;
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
pub(crate) use mcp::listed_tools;
use peer::Peer;
pub(super) use peer::{Access, connect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};
use std::process::ExitCode;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Client {
    #[serde(rename = "AI")]
    Ai(ai::Config),
    Data(data::Config),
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
    Mcp(mcp::Config),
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

impl Client {
    /// The URL schemes this client takes, or none for plain HTTP.
    pub(super) fn schemes(&self, url: &str) -> &'static [&'static str] {
        match self {
            Self::WebSocket { .. } | Self::SocketIo { .. } => &["ws", "wss"],
            Self::Kafka(_) => &["kafka", "kafkas"],
            Self::Mqtt(_) => &["mqtt", "mqtts"],
            Self::Data(_) => &["sqlite", "csv", "postgres"],
            Self::GraphQL {
                stream: Some(true), ..
            } if url.starts_with("ws") => &["ws", "wss"],
            Self::Mcp(_) if url.starts_with("stdio:") => &["stdio"],
            _ => &[],
        }
    }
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
        describe,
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
    let mut client = request.client.clone().ok_or("Choose a protocol client.")?;
    if describe {
        client = match client {
            Client::GraphQL { .. } => {
                request.body = graphql::INTROSPECTION.into();
                Client::GraphQL {
                    schema: String::new(),
                    operation_name: "IntrospectionQuery".into(),
                    stream: None,
                    variables: "{}".into(),
                }
            }
            Client::Grpc { .. } | Client::Data(_) => client,
            _ => return Err("This client has no schema to read.".into()),
        };
        request.client = Some(client.clone());
    }
    let client = &client;
    if matches!(client, Client::Kafka(config) if config.consuming()) {
        request.body.clear();
    }
    let command = if matches!(client, Client::Mcp(_)) && request.url.trim().starts_with("stdio:") {
        Some(mcp::words(&request.url)?)
    } else {
        None
    };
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
        | Client::Data(_)
        | Client::Grpc { .. } => {}
        // A handshake has no media type.
        Client::GraphQL {
            stream: Some(true), ..
        } if request.url.starts_with("ws") => {}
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
        Client::Ai(config) => {
            header("Content-Type", "application/json");
            if config.provider == ai::Provider::Anthropic {
                header("anthropic-version", "2023-06-01");
            }
        }
        Client::Mcp(config) => {
            config.validate()?;
            if command.is_none() {
                header("Content-Type", "application/json");
                header("Accept", "application/json, text/event-stream");
            }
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
            | Client::Data(_)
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
    let access = connection.protocol_access()?;
    match (&request.auth, access.login) {
        (Some(super::Auth::Curl(super::Scheme::Basic)), Some(_))
            if matches!(client, Client::Kafka(_) | Client::Mqtt(_) | Client::Data(_)) => {}
        (Some(super::Auth::Curl(super::Scheme::Basic)), None) => {
            return Err("Supply the username and password for this send.".into());
        }
        (Some(super::Auth::Curl(_)), _) | (_, Some(_)) => {
            return Err("Use header authorization for this protocol client.".into());
        }
        _ => {}
    }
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
        Client::Ai(config) => {
            // Not scanned for credential names: `max_tokens` is no secret.
            resolved.body = config.payload(&resolved.body, resolved.url.host_str())?;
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
            .map(|v| v.value.clone())
            .chain(access.login.map(|(_, password)| password.to_owned())),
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
        let prose = matches!(event["type"].as_str(), Some("delta" | "ai" | "rows"));
        for (key, value) in event.as_object_mut().unwrap() {
            if key == "methods" {
                // Its messages hold defaults only. Masking one would send the mask.
                for method in value.as_array_mut().into_iter().flatten() {
                    scrub(&mut method["name"], prose);
                }
            } else if !matches!(key.as_str(), "type" | "direction")
                && (key == "data" || !value.is_number())
            {
                scrub(value, prose);
            }
        }
        emit(event)
    };
    let timeout = request.settings.timeout_ms;
    if let Client::Data(config) = client {
        return config.send(resolved, access, confirm, describe, timeout, emit);
    }
    if let (Client::Mcp(config), Some(words)) = (client, &command) {
        // Starting a program is confirmed each time, as it is written and as it will run.
        if access.origin != Some(request.url.trim()) {
            return Err(CONFIRM_ORIGIN.into());
        }
        crate::profile::managed::current().map_err(|_| "Check the managed configuration.")?;
        return mcp::send(resolved, Some(words), timeout, config, emit);
    }
    let peer = Peer::check(&mut resolved, access, confirm)?;
    match client {
        Client::WebSocket { expected, binary } => websocket::send(
            resolved,
            &peer,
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
            &peer,
            timeout,
            expected,
            websocket::Mode::Event(event),
            follow,
            emit,
        ),
        Client::Kafka(config) => config.send(resolved, &peer, timeout, emit),
        Client::Mqtt(config) => mqtt::send(resolved, &peer, timeout, config, follow, emit),
        Client::Grpc {
            schema,
            method,
            expected,
        } => {
            let asked = grpc::Call {
                schema,
                method,
                expected,
                describe,
            };
            grpc::send(resolved, &peer, timeout, asked, emit)
        }
        Client::Mcp(config) => mcp::send(resolved, None, timeout, config, emit),
        Client::Ai(config) => config.send(resolved, timeout, emit),
        Client::GraphQL { .. } if matches!(resolved.url.scheme(), "ws" | "wss") => {
            graphql_socket::send(resolved, &peer, timeout, emit)
        }
        _ => wire::send(resolved, timeout, client, emit),
    }
}
