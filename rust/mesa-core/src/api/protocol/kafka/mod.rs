//! Direct leader only. Never follow broker addresses or retry an ambiguous write.
//! https://kafka.apache.org/40/design/protocol/ (Produce v3, Fetch v4).
mod records;
mod schema;

use super::timed_socket::TimedSocket;
use super::{Emit, Resolved};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::time::Duration;

const BAD: &str = "Invalid or unsupported Kafka response.";
const FAILED: &str = "Kafka connection failed or timed out. Check the broker before retrying.";
const MAX: i32 = 4 << 20;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    topic: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    schema: String,
    operation: Operation,
    offset: String,
    count: u16,
    expected: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
enum Operation {
    Produce,
    Consume,
}

fn take<'a>(input: &mut &'a [u8], size: usize) -> Result<&'a [u8], String> {
    input.split_off(..size).ok_or_else(|| BAD.into())
}

fn number<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], String> {
    take(input, N)?.try_into().map_err(|_| BAD.into())
}

enum Reply<'a> {
    Ack(i64),
    Records(&'a [u8]),
}
impl Config {
    pub(super) fn consuming(&self) -> bool {
        self.operation == Operation::Consume
    }
    fn packet(&self, body: &str, timeout: u64, offset: i64) -> Vec<u8> {
        let produce = self.operation == Operation::Produce;
        let mut out = Vec::new();
        let (key, version) = if produce { (0i16, 3i16) } else { (1, 4) };
        out.extend(key.to_be_bytes());
        out.extend(version.to_be_bytes());
        out.extend(1i32.to_be_bytes()); // correlation
        out.extend(b"\0\x04mesa");
        if produce {
            out.extend((-1i16).to_be_bytes()); // no transaction
            out.extend(1i16.to_be_bytes()); // leader ack
            out.extend((timeout as i32).to_be_bytes());
        } else {
            out.extend((-1i32).to_be_bytes()); // consumer
            out.extend((timeout as i32 / 2).min(500).to_be_bytes());
            out.extend(1i32.to_be_bytes()); // minimum bytes
            out.extend(MAX.to_be_bytes());
            out.push(0); // read uncommitted
        }
        out.extend(1i32.to_be_bytes());
        out.extend((self.topic.len() as i16).to_be_bytes());
        out.extend(self.topic.as_bytes());
        out.extend(1i32.to_be_bytes());
        out.extend(0i32.to_be_bytes()); // partition zero
        if produce {
            let batch = records::encode(body);
            out.extend((batch.len() as i32).to_be_bytes());
            out.extend(batch);
        } else {
            out.extend(offset.to_be_bytes());
            out.extend(MAX.to_be_bytes());
        }
        out
    }

    fn response<'a>(&self, mut input: &'a [u8]) -> Result<Reply<'a>, String> {
        if i32::from_be_bytes(number(&mut input)?) != 1 {
            return Err(BAD.into());
        }
        if self.operation == Operation::Consume {
            take(&mut input, 4)?;
        }
        if i32::from_be_bytes(number(&mut input)?) != 1
            || i16::from_be_bytes(number(&mut input)?) != self.topic.len() as i16
            || take(&mut input, self.topic.len())? != self.topic.as_bytes()
            || i32::from_be_bytes(number(&mut input)?) != 1
            || i32::from_be_bytes(number(&mut input)?) != 0
        {
            return Err(BAD.into());
        }
        let code = i16::from_be_bytes(number(&mut input)?);
        if code != 0 {
            return Err(format!(
                "Kafka error {code}. Check the topic and partition 0 leader."
            ));
        }
        if self.operation == Operation::Produce {
            let offset = i64::from_be_bytes(number(&mut input)?);
            if offset < 0 || input.len() != 12 {
                return Err(BAD.into());
            }
            return Ok(Reply::Ack(offset));
        }
        take(&mut input, 16)?; // high watermark and last stable offset
        if !matches!(i32::from_be_bytes(number(&mut input)?), -1 | 0) {
            return Err(BAD.into());
        }
        let size = i32::from_be_bytes(number(&mut input)?);
        if size != input.len() as i32 {
            return Err(BAD.into());
        }
        Ok(Reply::Records(input))
    }

    pub(super) fn send(
        &self,
        request: Resolved<'_>,
        addr: SocketAddr,
        timeout: u64,
        emit: &mut Emit<'_>,
    ) -> Result<(), String> {
        if matches!(self.topic.as_str(), "" | "." | "..")
            || self.topic.len() > 249
            || !self
                .topic
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(
                "Enter one Kafka topic using letters, digits, dots, underscores or hyphens.".into(),
            );
        }
        let schema = schema::Schema::read(&self.schema)?;
        let mut offset = if self.consuming() {
            if !(1..=500).contains(&self.count) {
                return Err("Read between 1 and 500 Kafka records.".into());
            }
            self.offset
                .parse::<i64>()
                .ok()
                .filter(|n| *n >= 0)
                .ok_or("Enter a nonnegative Kafka offset.")?
        } else {
            schema::check(&request.body, schema.as_ref())?;
            0
        };
        let mut packet = self.packet(&request.body, timeout, offset);
        let mut socket =
            TimedSocket::connect(addr, Duration::from_millis(timeout)).map_err(|_| FAILED)?;
        emit(json!({"type":"connected"}))?;
        let mut sequence = 0;
        let mut bytes = 0;
        loop {
            let reply = exchange(&mut socket, &packet)?;
            match self.response(&reply)? {
                Reply::Ack(at) => {
                    return emit(
                        json!({"type":"message","sequence":1,"direction":"Sent","offset":at.to_string(),"data":request.body,"matches":true}),
                    );
                }
                Reply::Records(data) => {
                    let start = offset;
                    records::decode(data, start, |at, text| {
                        if at < offset {
                            return Err(BAD.into());
                        }
                        schema::check(text, schema.as_ref())?;
                        bytes += text.len();
                        if bytes > MAX as usize {
                            return Err("Kafka records exceeded 4 MiB.".into());
                        }
                        offset = at.checked_add(1).ok_or(BAD)?;
                        sequence += 1;
                        emit(
                            json!({"type":"message","sequence":sequence,"direction":"Received","offset":at.to_string(),"data":text,"matches":text.contains(&self.expected)}),
                        )?;
                        Ok(sequence < self.count)
                    })?;
                    if sequence == self.count {
                        return Ok(());
                    }
                    if !data.is_empty() && start == offset {
                        return Err(BAD.into());
                    }
                    if data.is_empty() {
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    packet = self.packet("", timeout, offset);
                }
            }
        }
    }
}

fn exchange(socket: &mut TimedSocket, packet: &[u8]) -> Result<Vec<u8>, String> {
    let mut size = [0; 4];
    socket
        .write_all(&(packet.len() as i32).to_be_bytes())
        .and_then(|_| socket.write_all(packet))
        .and_then(|_| socket.read_exact(&mut size))
        .map_err(|_| FAILED)?;
    let size = i32::from_be_bytes(size);
    if !(4..=MAX + 1024).contains(&size) {
        return Err(BAD.into());
    }
    let mut reply = vec![0; size as usize];
    socket.read_exact(&mut reply).map_err(|_| FAILED)?;
    Ok(reply)
}
