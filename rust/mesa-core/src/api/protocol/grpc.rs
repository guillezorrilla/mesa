//! Invoke one RPC described by a pasted .proto, or by the server's own reflection. Never read a file.
use super::{Emit, Resolved, peer::Peer};
use crate::api::transport::TLS;
use prost_reflect::prost_types::FileDescriptorProto;
use prost_reflect::{
    DescriptorPool, DynamicMessage, MessageDescriptor, MethodDescriptor, SerializeOptions,
    prost::Message,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;
use tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use tonic::metadata::{Ascii, Binary, KeyRef, MetadataKey, MetadataMap, MetadataValue};
use tonic::transport::{Certificate, Channel, ClientTlsConfig, Endpoint};
use tonic::{Code, Request, Status, client::Grpc};

const INVALID: &str = "Paste a valid, self-contained .proto contract without imports.";
const METHOD: &str = "Choose a method from the contract, such as fleet.Ships/List.";
const BODY: &str = "Enter a JSON message matching the request type.";
const FAILED: &str = "Cannot connect to the gRPC peer.";
const UNKNOWN: &str = "The server's reflection answer is not usable. Paste the .proto contract.";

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

fn failed(s: Status) -> String {
    format!("gRPC {:?} ({}).", s.code(), s.code() as i32)
}

/// Google's own types are known. Any other import has to come from reflection.
fn contract(schema: &str) -> Result<DescriptorPool, String> {
    if schema.len() > 1 << 20 {
        return Err("Use a .proto contract up to 1 MiB.".into());
    }
    let file = protox_parse::parse("request.proto", schema).map_err(|_| INVALID)?;
    let mut pool = DescriptorPool::global();
    if file
        .dependency
        .iter()
        .any(|name| pool.get_file_by_name(name).is_none())
    {
        return Err(INVALID.into());
    }
    pool.add_file_descriptor_proto(file).map_err(|_| INVALID)?;
    Ok(pool)
}

fn metadata(rows: &[(String, String)]) -> Result<MetadataMap, String> {
    let mut map = MetadataMap::new();
    for (key, value) in rows {
        let key = key.to_ascii_lowercase();
        if key.starts_with("grpc-")
            || matches!(
                key.as_str(),
                "connection" | "te" | "content-type" | "upgrade" | "user-agent"
            )
        {
            return Err("Use metadata without reserved gRPC headers.".into());
        }
        if key.ends_with("-bin") {
            let key = MetadataKey::<Binary>::from_bytes(key.as_bytes())
                .map_err(|_| "Invalid metadata name.")?;
            let bytes = data_encoding::BASE64
                .decode(value.as_bytes())
                .map_err(|_| "Enter -bin metadata as padded base64.")?;
            map.append_bin(key, MetadataValue::from_bytes(&bytes));
            continue;
        }
        let key = MetadataKey::<Ascii>::from_bytes(key.as_bytes())
            .map_err(|_| "Invalid metadata name.")?;
        map.append(
            key,
            value.parse().map_err(|_| "Use ASCII metadata values.")?,
        );
    }
    Ok(map)
}

/// The method and its messages, read before anything is sent to it.
fn invocation(
    pool: &DescriptorPool,
    method: &str,
    body: &str,
) -> Result<(MethodDescriptor, Vec<DynamicMessage>), String> {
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
        for line in body.lines().filter(|line| !line.trim().is_empty()) {
            if messages.len() == 500 {
                return Err("Send up to 500 gRPC messages.".into());
            }
            messages.push(parse(line)?);
        }
        if messages.is_empty() {
            return Err("Enter one JSON message per line.".into());
        }
    } else {
        messages.push(parse(body)?);
    }
    Ok((rpc, messages))
}

/// One question to the server's reflection service, in the version it speaks.
struct Reflection {
    client: Grpc<Channel>,
    metadata: MetadataMap,
    pool: DescriptorPool,
    version: &'static str,
}

impl Reflection {
    fn new(channel: Channel, metadata: MetadataMap) -> Result<Self, String> {
        let source = include_str!("reflection.proto");
        let mut pool = DescriptorPool::new();
        for version in ["v1", "v1alpha"] {
            let text = source.replace("VERSION", version);
            let file = protox_parse::parse(version, &text).map_err(|_| UNKNOWN)?;
            pool.add_file_descriptor_proto(file).map_err(|_| UNKNOWN)?;
        }
        Ok(Self {
            client: Grpc::new(channel).max_decoding_message_size(4 << 20),
            metadata,
            pool,
            version: "v1",
        })
    }

    async fn ask(&mut self, question: Value) -> Result<Value, String> {
        loop {
            let package = format!("grpc.reflection.{}", self.version);
            let message = |name: &str| {
                self.pool
                    .get_message_by_name(&format!("{package}.{name}"))
                    .ok_or(UNKNOWN)
            };
            let asked = DynamicMessage::deserialize(message("ServerReflectionRequest")?, &question)
                .map_err(|_| UNKNOWN)?;
            let mut call = Request::new(tokio_stream::iter([asked]));
            *call.metadata_mut() = self.metadata.clone();
            let path = format!("/{package}.ServerReflection/ServerReflectionInfo");
            let codec = Protobuf(message("ServerReflectionResponse")?);
            self.client.ready().await.map_err(|_| FAILED)?;
            let answer = async {
                let path = path.parse().map_err(|_| Status::internal(UNKNOWN))?;
                let answer = self.client.streaming(call, path, codec).await?;
                answer.into_inner().message().await
            };
            match answer.await {
                Err(s) if s.code() == Code::Unimplemented && self.version == "v1" => {
                    self.version = "v1alpha";
                }
                Err(s) if s.code() == Code::Unimplemented => {
                    return Err("This server has no reflection. Paste its .proto contract.".into());
                }
                Err(s) => return Err(failed(s)),
                Ok(answer) => {
                    let answer = serde_json::to_value(answer.ok_or(UNKNOWN)?);
                    return answer.map_err(|_| UNKNOWN.into());
                }
            }
        }
    }

    async fn services(&mut self) -> Result<Vec<String>, String> {
        let answer = self.ask(json!({"listServices":""})).await?;
        let listed = answer["listServicesResponse"]["service"].as_array();
        Ok(listed
            .ok_or(UNKNOWN)?
            .iter()
            .filter_map(|s| s["name"].as_str())
            .filter(|name| !name.starts_with("grpc.reflection."))
            .map(str::to_owned)
            .collect())
    }

    /// The files that define `services`, with everything they import.
    async fn contract(&mut self, services: &[String]) -> Result<DescriptorPool, String> {
        let mut pool = DescriptorPool::global();
        let mut files: BTreeMap<String, FileDescriptorProto> = BTreeMap::new();
        let mut questions: Vec<Value> = services
            .iter()
            .map(|name| json!({"fileContainingSymbol":name}))
            .collect();
        let mut asked = 0;
        while let Some(question) = questions.pop() {
            asked += 1;
            if asked > 200 {
                return Err("This server's contract has too many files. Paste one .proto.".into());
            }
            let wanted = question["fileByFilename"].as_str();
            if wanted.is_some_and(|name| files.contains_key(name)) {
                continue;
            }
            let answer = self.ask(question).await?;
            let sent = answer["fileDescriptorResponse"]["fileDescriptorProto"].as_array();
            for file in sent.ok_or(UNKNOWN)? {
                let bytes = data_encoding::BASE64
                    .decode(file.as_str().unwrap_or_default().as_bytes())
                    .map_err(|_| UNKNOWN)?;
                let file = FileDescriptorProto::decode(&bytes[..]).map_err(|_| UNKNOWN)?;
                if pool.get_file_by_name(file.name()).is_none() {
                    files.insert(file.name().to_owned(), file);
                }
            }
            let missing = files
                .values()
                .flat_map(|file| &file.dependency)
                .filter(|name| !files.contains_key(*name) && pool.get_file_by_name(name).is_none());
            questions.extend(missing.map(|name| json!({"fileByFilename":name})));
        }
        pool.add_file_descriptor_protos(files.into_values())
            .map_err(|_| UNKNOWN)?;
        Ok(pool)
    }
}

/// Every method with an empty message of its input.
fn listing(pool: &DescriptorPool, services: &[String]) -> Value {
    let methods = services
        .iter()
        .filter_map(|name| pool.get_service_by_name(name))
        .flat_map(|service| service.methods().collect::<Vec<_>>())
        .map(|rpc| {
            let empty = DynamicMessage::new(rpc.input());
            let options = SerializeOptions::new().skip_default_fields(false);
            let input = empty
                .serialize_with_options(serde_json::value::Serializer, &options)
                .unwrap_or_default();
            json!({
                "name": format!("{}/{}", rpc.parent_service().full_name(), rpc.name()),
                "input": input,
                "clientStreaming": rpc.is_client_streaming(),
                "serverStreaming": rpc.is_server_streaming(),
            })
        })
        .collect::<Vec<_>>();
    json!({"type":"methods","methods":methods})
}

pub(super) struct Call<'a> {
    /// Empty asks the server's reflection.
    pub schema: &'a str,
    pub method: &'a str,
    pub expected: &'a str,
    /// List the methods instead of calling one.
    pub describe: bool,
}

pub(super) fn send(
    request: Resolved<'_>,
    peer: &Peer<'_>,
    timeout: u64,
    asked: Call<'_>,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    if request.url.path() != "/"
        || request.url.query().is_some()
        || request.url.fragment().is_some()
    {
        return Err("Use a gRPC origin such as http://127.0.0.1:50051.".into());
    }
    let given = match asked.schema.trim() {
        "" => None,
        text => Some(contract(text)?),
    };
    let method = asked.method.trim().trim_start_matches('/');
    let ready = match &given {
        Some(pool) if asked.describe => {
            let services: Vec<String> = pool.services().map(|s| s.full_name().into()).collect();
            return emit(listing(pool, &services));
        }
        Some(pool) => Some(invocation(pool, method, &request.body)?),
        None => None,
    };
    let metadata = metadata(&request.headers)?;
    let limit = Duration::from_millis(timeout);
    let mut endpoint =
        Endpoint::from_shared(request.url.origin().ascii_serialization()).map_err(|_| FAILED)?;
    if peer.tls {
        let tls = ClientTlsConfig::new();
        let tls = match peer.ca {
            Some(path) => tls.ca_certificate(Certificate::from_pem(
                std::fs::read(path).map_err(|_| "Cannot read the private CA file.")?,
            )),
            None => tls.trust_anchors(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()),
        };
        endpoint = endpoint.tls_config(tls).map_err(|_| TLS)?;
    }
    let invoke = async {
        let channel = endpoint
            .connect()
            .await
            .map_err(|_| if peer.tls { TLS } else { FAILED })?;
        let (rpc, messages) = match ready {
            Some(ready) => ready,
            None => {
                let mut reflection = Reflection::new(channel.clone(), metadata.clone())?;
                if asked.describe {
                    let services = reflection.services().await?;
                    let pool = reflection.contract(&services).await?;
                    return emit(listing(&pool, &services));
                }
                let (service, _) = method.split_once('/').ok_or(METHOD)?;
                let pool = reflection.contract(&[service.to_owned()]).await?;
                invocation(&pool, method, &request.body)?
            }
        };
        let mut call = Request::new(tokio_stream::iter(messages));
        *call.metadata_mut() = metadata;
        call.set_timeout(limit);
        let path = format!("/{method}").parse().map_err(|_| METHOD)?;
        let mut client = Grpc::new(channel);
        client.ready().await.map_err(|_| FAILED)?;
        let response = client
            .streaming(call, path, Protobuf(rpc.output()))
            .await
            .map_err(failed)?;
        let headers = names(response.metadata());
        let mut stream = response.into_inner();
        let mut count = 0;
        let mut bytes = 0;
        while let Some(message) = stream.message().await.map_err(failed)? {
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
                json!({"type":"message","sequence":count,"direction":"Received","data":data,"matches":text.contains(asked.expected)}),
            )?;
        }
        if count == 0 && !rpc.is_server_streaming() {
            return Err("Missing unary gRPC response.".into());
        }
        let trailers = stream.trailers().await.map_err(failed)?;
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
