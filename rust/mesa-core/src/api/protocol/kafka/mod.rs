//! Direct leader only. Never follow broker addresses or retry an ambiguous write.
//! https://kafka.apache.org/40/design/protocol/ (Produce v3, Fetch v4).
mod records;

use super::peer::{Peer, Stream};
use super::{Emit, Resolved};
use crate::api::schema::Schema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::{Read, Write};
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
        let (key, version) = if produce { (0, 3) } else { (1, 4) };
        let mut out = header(key, version);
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
        peer: &Peer<'_>,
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
        let schema = payload_schema(&self.schema)?;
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
            fits(&request.body, schema.as_ref())?;
            0
        };
        let mut packet = self.packet(&request.body, timeout, offset);
        let mut socket = peer.connect(Duration::from_millis(timeout), FAILED)?;
        if let Some((user, password)) = peer.login {
            sign_in(&mut socket, user, password)?;
        }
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
                        fits(text, schema.as_ref())?;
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

fn header(key: i16, version: i16) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(key.to_be_bytes());
    out.extend(version.to_be_bytes());
    out.extend(1i32.to_be_bytes()); // correlation
    out.extend(b"\0\x04mesa");
    out
}

/// SASL/PLAIN: SaslHandshake v1, then SaslAuthenticate v0.
fn sign_in(socket: &mut Stream, user: &str, password: &str) -> Result<(), String> {
    const REFUSED: &str = "The Kafka broker refused this sign-in. Nothing was read or written.";
    if user.contains('\0') || password.contains('\0') {
        return Err("A Kafka sign-in cannot contain NUL.".into());
    }
    let mut hello = header(17, 1);
    hello.extend(b"\0\x05PLAIN");
    let mut login = header(36, 0);
    let token = format!("\0{user}\0{password}");
    login.extend((token.len() as i32).to_be_bytes());
    login.extend(token.as_bytes());
    for packet in [hello, login] {
        let reply = exchange(socket, &packet).map_err(|_| REFUSED)?;
        let mut reply = &reply[..];
        take(&mut reply, 4)?;
        if i16::from_be_bytes(number(&mut reply)?) != 0 {
            return Err(REFUSED.into());
        }
    }
    Ok(())
}

fn exchange(socket: &mut Stream, packet: &[u8]) -> Result<Vec<u8>, String> {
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

fn payload_schema(source: &str) -> Result<Option<Schema>, String> {
    let given = !source.trim().is_empty();
    given.then(|| Schema::read(source)).transpose()
}

fn fits(text: &str, schema: Option<&Schema>) -> Result<(), String> {
    let value = serde_json::from_str(text).map_err(|_| "Expected a Kafka JSON record.")?;
    match schema.and_then(|schema| schema.fault(&value, "")) {
        Some(_) => Err("Kafka record does not match the payload schema.".into()),
        None => Ok(()),
    }
}
