//! The contract as the server itself describes it.
use super::{FAILED, Protobuf, failed};
use prost_reflect::prost_types::FileDescriptorProto;
use prost_reflect::{DescriptorPool, DynamicMessage, SerializeOptions, prost::Message};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use tonic::metadata::MetadataMap;
use tonic::transport::Channel;
use tonic::{Code, Request, Status, client::Grpc};

const UNKNOWN: &str = "The server's reflection answer is not usable. Paste the .proto contract.";

/// One question to the server's reflection service, in the version it speaks.
pub(super) struct Reflection {
    client: Grpc<Channel>,
    metadata: MetadataMap,
    pool: DescriptorPool,
    version: &'static str,
}

impl Reflection {
    pub fn new(channel: Channel, metadata: MetadataMap) -> Result<Self, String> {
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

    pub async fn services(&mut self) -> Result<Vec<String>, String> {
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
    pub async fn contract(&mut self, services: &[String]) -> Result<DescriptorPool, String> {
        let mut pool = DescriptorPool::global();
        let mut files: BTreeMap<String, FileDescriptorProto> = BTreeMap::new();
        let mut questions: Vec<Value> = services
            .iter()
            .map(|name| json!({"fileContainingSymbol":name}))
            .collect();
        let mut queued = BTreeSet::new();
        let mut asked = 0;
        while let Some(question) = questions.pop() {
            let wanted = question["fileByFilename"].as_str();
            if wanted.is_some_and(|name| files.contains_key(name)) {
                continue;
            }
            asked += 1;
            if asked > 200 {
                return Err("This server's contract has too many files. Paste one .proto.".into());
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
                .filter(|name| !files.contains_key(*name) && pool.get_file_by_name(name).is_none())
                .filter(|name| queued.insert(name.to_string()));
            questions.extend(missing.map(|name| json!({"fileByFilename":name})));
        }
        pool.add_file_descriptor_protos(files.into_values())
            .map_err(|_| UNKNOWN)?;
        Ok(pool)
    }
}

/// Every method with an empty message of its input.
pub(super) fn listing(pool: &DescriptorPool, services: &[String]) -> Value {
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
