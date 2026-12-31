//! A model as the API under test: one prompt, one reply, and the tokens it cost. Never an agent.
use super::{Emit, Resolved, sse, wire};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Read;

const INVALID: &str = "Expected a reply from this kind of model API. Check the provider and URL.";
/// Ends the event stream once the reply is complete. Never shown.
const COMPLETE: &str = "complete";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub enum Provider {
    /// Chat Completions, which most other providers and local servers also speak.
    OpenAI,
    /// Messages.
    Anthropic,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    pub(super) provider: Provider,
    model: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    system: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) stream: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    expected: String,
}

#[derive(Default)]
struct Reply {
    text: String,
    model: Option<String>,
    input: Option<u64>,
    output: Option<u64>,
    stop: Option<String>,
}

impl Reply {
    fn note(&mut self, model: &Value, usage: &Value, names: [&str; 2], stop: &Value) {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        self.model = text(model).or(self.model.take());
        self.input = usage[names[0]].as_u64().or(self.input);
        self.output = usage[names[1]].as_u64().or(self.output);
        self.stop = text(stop).or(self.stop.take());
    }
}

impl Config {
    pub(super) fn payload(&self, prompt: &str, host: Option<&str>) -> Result<String, String> {
        if self.model.trim().is_empty() || prompt.trim().is_empty() {
            return Err("Enter a model and a prompt.".into());
        }
        if self.max_tokens == Some(0) || self.temperature.is_some_and(|t| !(0. ..=2.).contains(&t))
        {
            return Err("Use at least 1 token and a temperature from 0 to 2.".into());
        }
        let user = json!({"role":"user","content":prompt});
        let mut body = json!({"model":self.model.trim(),"messages":[user]});
        match self.provider {
            Provider::Anthropic => {
                body["max_tokens"] = json!(self.max_tokens.unwrap_or(1024));
                if !self.system.is_empty() {
                    body["system"] = json!(self.system);
                }
            }
            Provider::OpenAI => {
                if !self.system.is_empty() {
                    body["messages"] = json!([{"role":"system","content":self.system}, user]);
                }
                if let Some(most) = self.max_tokens {
                    // OpenAI renamed the field. Servers that copy its API keep the first name.
                    let name = if host == Some("api.openai.com") {
                        "max_completion_tokens"
                    } else {
                        "max_tokens"
                    };
                    body[name] = json!(most);
                }
                if self.stream {
                    body["stream_options"] = json!({"include_usage":true});
                }
            }
        }
        if let Some(value) = self.temperature {
            body["temperature"] = json!(value);
        }
        if self.stream {
            body["stream"] = json!(true);
        }
        Ok(body.to_string())
    }

    fn whole(&self, body: &Value, reply: &mut Reply) -> Result<(), String> {
        match self.provider {
            Provider::OpenAI => {
                let choice = &body["choices"][0];
                let message = &choice["message"];
                let text = message["content"].as_str().or(message["refusal"].as_str());
                reply.text = text.ok_or(INVALID)?.into();
                let names = ["prompt_tokens", "completion_tokens"];
                reply.note(
                    &body["model"],
                    &body["usage"],
                    names,
                    &choice["finish_reason"],
                );
            }
            Provider::Anthropic => {
                let parts = body["content"].as_array().ok_or(INVALID)?;
                reply.text = parts.iter().filter_map(|p| p["text"].as_str()).collect();
                let names = ["input_tokens", "output_tokens"];
                reply.note(&body["model"], &body["usage"], names, &body["stop_reason"]);
            }
        }
        Ok(())
    }

    /// The text one event adds, or an end.
    fn part(&self, event: &Value, reply: &mut Reply) -> Result<String, String> {
        let data = event["data"].as_str().unwrap_or_default();
        if self.provider == Provider::OpenAI && data.trim() == "[DONE]" {
            return Err(COMPLETE.into());
        }
        let data: Value = serde_json::from_str(data).map_err(|_| INVALID)?;
        if !data["error"].is_null() {
            return Err("The model reported an error during the stream.".into());
        }
        let text = match self.provider {
            Provider::OpenAI => {
                let choice = &data["choices"][0];
                let names = ["prompt_tokens", "completion_tokens"];
                reply.note(
                    &data["model"],
                    &data["usage"],
                    names,
                    &choice["finish_reason"],
                );
                choice["delta"]["content"].as_str()
            }
            Provider::Anthropic => {
                let names = ["input_tokens", "output_tokens"];
                match data["type"].as_str() {
                    Some("message_start") => {
                        let start = &data["message"];
                        reply.note(&start["model"], &start["usage"], names, &Value::Null);
                    }
                    Some("message_delta") => {
                        let stop = &data["delta"]["stop_reason"];
                        reply.note(&Value::Null, &data["usage"], names, stop);
                    }
                    Some("message_stop") => return Err(COMPLETE.into()),
                    _ => {}
                }
                data["delta"]["text"].as_str()
            }
        };
        Ok(text.unwrap_or_default().to_owned())
    }

    pub(super) fn send(
        &self,
        request: Resolved<'_>,
        timeout: u64,
        emit: &mut Emit<'_>,
    ) -> Result<(), String> {
        wire::exchange(&request, timeout, |reader| {
            let mut answer = wire::reply(reader)?;
            emit(json!({"type":"status","status":answer.status,"contentType":answer.mime}))?;
            let mut reply = Reply::default();
            let streamed =
                answer.status == 200 && answer.mime.eq_ignore_ascii_case("text/event-stream");
            if streamed {
                let mut count = 0;
                let read = sse::unbounded(&mut answer.body, &mut |event| {
                    let text = self.part(&event, &mut reply)?;
                    if text.is_empty() {
                        return Ok(());
                    }
                    reply.text.push_str(&text);
                    count += 1;
                    emit(json!({"type":"delta","sequence":count,"text":text}))
                });
                match read {
                    Err(reason) if reason == COMPLETE => {}
                    Err(reason) => return Err(reason),
                    Ok(_) if answer.body.limit() == 0 => {
                        return Err("Response exceeded 4 MiB.".into());
                    }
                    Ok(_) => return Err("The stream ended before the reply was complete.".into()),
                }
            } else {
                let mut text = String::new();
                answer
                    .body
                    .read_to_string(&mut text)
                    .map_err(|_| "Expected UTF-8 response text.")?;
                let body: Value = serde_json::from_str(&text).unwrap_or_default();
                if answer.status != 200 {
                    let said = body["error"]["message"].as_str().unwrap_or(INVALID);
                    emit(json!({"type":"ai","error":said}))?;
                    return Err(format!("HTTP {} from the model.", answer.status));
                }
                self.whole(&body, &mut reply)?;
            }
            emit(json!({
                "type":"ai", "text":reply.text, "model":reply.model, "stopReason":reply.stop,
                "usage":{"input":reply.input,"output":reply.output},
                "matches":reply.text.contains(&self.expected),
            }))?;
            Ok(if streamed {
                sse::End::Complete
            } else {
                sse::End::Eof
            })
        })
    }
}
