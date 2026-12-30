//! Invoke one RPC described by a self-contained .proto. Never resolve imports from disk.
use super::{Emit, Resolved};
use prost_reflect::{DescriptorPool, DynamicMessage, MessageDescriptor, prost::Message};
use serde_json::json;
use std::time::Duration;
use tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use tonic::metadata::{Ascii, KeyRef, MetadataKey, MetadataMap};
use tonic::{Request, Status, client::Grpc, transport::Endpoint};

#[derive(Clone)]
struct Protobuf(MessageDescriptor);

impl Codec for Protobuf {
    type Encode = DynamicMessage;
    type Decode = DynamicMessage;
    type Encoder = Self;
    type Decoder = Self;

    fn encoder(&mut self) -> Self {
        self.clone()
    }
    fn decoder(&mut self) -> Self {
        self.clone()
    }
}

impl Encoder for Protobuf {
    type Item = DynamicMessage;
    type Error = Status;

    fn encode(&mut self, item: Self::Item, dst: &mut EncodeBuf<'_>) -> Result<(), Status> {
        item.encode(dst)
            .map_err(|_| Status::invalid_argument("Invalid message."))
    }
}

impl Decoder for Protobuf {
    type Item = DynamicMessage;
    type Error = Status;

    fn decode(&mut self, src: &mut DecodeBuf<'_>) -> Result<Option<Self::Item>, Status> {
        DynamicMessage::decode(self.0.clone(), src)
            .map(Some)
            .map_err(|_| Status::data_loss("Invalid protobuf response."))
    }
}

fn names(metadata: &MetadataMap) -> Vec<String> {
    metadata
        .keys()
        .map(|key| match key {
            KeyRef::Ascii(name) => name.as_str().to_owned(),
            KeyRef::Binary(name) => name.as_str().to_owned(),
        })
        .collect()
}

pub(super) fn send(
    request: Resolved<'_>,
    timeout: u64,
    schema: &str,
    method: &str,
    expected: &str,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    const INVALID: &str = "Paste a valid, self-contained .proto contract without imports.";
    const METHOD: &str = "Choose a method from the contract, such as fleet.Ships/List.";
    const BODY: &str = "Enter a JSON message matching the request type.";
    const FAILED: &str = "Cannot connect to the local gRPC peer.";
    if request.url.scheme() != "http"
        || request.url.path() != "/"
        || request.url.query().is_some()
        || request.url.fragment().is_some()
    {
        return Err("Use a plaintext gRPC origin such as http://127.0.0.1:50051.".into());
    }
    if schema.len() > 1 << 20 {
        return Err("Use a .proto contract up to 1 MiB.".into());
    }
    let file = protox_parse::parse("request.proto", schema).map_err(|_| INVALID)?;
    if !file.dependency.is_empty() {
        return Err(INVALID.into());
    }
    let mut pool = DescriptorPool::new();
    pool.add_file_descriptor_proto(file).map_err(|_| INVALID)?;
    let method = method.trim().trim_start_matches('/');
    let (service, name) = method.split_once('/').ok_or(METHOD)?;
    let service = pool.get_service_by_name(service).ok_or(METHOD)?;
    let rpc = service.methods().find(|m| m.name() == name).ok_or(METHOD)?;
    let parse = |body: &str| {
        let mut json = serde_json::Deserializer::from_str(body);
        let message = DynamicMessage::deserialize(rpc.input(), &mut json).map_err(|_| BODY)?;
        json.end().map_err(|_| BODY)?;
        Ok::<_, &str>(message)
    };
    let mut messages = Vec::new();
    if rpc.is_client_streaming() {
        for line in request.body.lines().filter(|line| !line.trim().is_empty()) {
            if messages.len() == 500 {
                return Err("Send up to 500 gRPC messages.".into());
            }
            messages.push(parse(line)?);
        }
        if messages.is_empty() {
            return Err("Enter one JSON message per line.".into());
        }
    } else {
        messages.push(parse(&request.body)?);
    }
    let mut call = Request::new(tokio_stream::iter(messages));
    for (key, value) in request.headers {
        let key = key.to_ascii_lowercase();
        if key.starts_with("grpc-")
            || key.ends_with("-bin")
            || matches!(
                key.as_str(),
                "connection" | "te" | "content-type" | "upgrade" | "user-agent"
            )
        {
            return Err("Use ASCII metadata without reserved gRPC headers.".into());
        }
        let key = MetadataKey::<Ascii>::from_bytes(key.as_bytes())
            .map_err(|_| "Invalid metadata name.")?;
        call.metadata_mut().append(
            key,
            value.parse().map_err(|_| "Use ASCII metadata values.")?,
        );
    }
    let limit = Duration::from_millis(timeout);
    call.set_timeout(limit);
    let endpoint =
        Endpoint::from_shared(request.url.origin().ascii_serialization()).map_err(|_| FAILED)?;
    let path = format!("/{method}").parse().map_err(|_| METHOD)?;
    let invoke = async {
        let channel = endpoint.connect().await.map_err(|_| FAILED)?;
        let mut client = Grpc::new(channel);
        client.ready().await.map_err(|_| FAILED)?;
        let status = |s: Status| format!("gRPC {:?} ({}).", s.code(), s.code() as i32);
        let response = client
            .streaming(call, path, Protobuf(rpc.output()))
            .await
            .map_err(status)?;
        let headers = names(response.metadata());
        let mut stream = response.into_inner();
        let mut count = 0;
        let mut bytes = 0;
        while let Some(message) = stream.message().await.map_err(status)? {
            count += 1;
            if !rpc.is_server_streaming() && count > 1 {
                return Err("Expected a single gRPC response.".to_owned());
            }
            let data = serde_json::to_value(message).map_err(|_| "Invalid protobuf response.")?;
            let text = data.to_string();
            bytes += text.len();
            if count > 500 || bytes > 4 << 20 {
                return Err("Stopped after 500 messages or 4 MiB.".into());
            }
            emit(
                json!({"type":"message","sequence":count,"direction":"Received","data":data,"matches":text.contains(expected)}),
            )?;
        }
        if count == 0 && !rpc.is_server_streaming() {
            return Err("Missing unary gRPC response.".into());
        }
        let trailers = stream.trailers().await.map_err(status)?;
        emit(
            json!({"type":"grpc","code":0,"headers":headers,"trailers":trailers.as_ref().map(names).unwrap_or_default()}),
        )
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| FAILED)?
        .block_on(async {
            tokio::time::timeout(limit, invoke)
                .await
                .map_err(|_| "gRPC request timed out.")?
        })
}
