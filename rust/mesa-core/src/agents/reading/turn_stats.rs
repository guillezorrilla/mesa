//! Per-turn facts reported by an agent or measured between two recorded timestamps.
use crate::shared::formats::schema::iso_ms;
use serde_json::{Value, json};

#[derive(Clone, Default)]
pub struct TurnStats {
    pub started: Option<i64>,
    model: Option<String>,
    pub limits: crate::usage::limits::codex_turn::CodexTurn,
    previous: Option<Value>,
    fields: Value,
}

impl TurnStats {
    pub fn start(&mut self, at: &str) {
        self.started = iso_ms(at);
        self.fields = Value::Null;
    }

    pub fn model(&mut self, model: &Value) {
        if let Some(name) = model
            .as_str()
            .filter(|m| !m.is_empty() && *m != "<synthetic>")
        {
            self.model = Some(name.into());
        }
    }

    pub fn usage(&mut self, usage: &Value, cumulative: bool) {
        let mut counts = Value::Null;
        for (key, native) in [
            ("inputTokens", "input_tokens"),
            ("outputTokens", "output_tokens"),
            ("cacheReadTokens", "cache_read_input_tokens"),
            ("cacheCreationTokens", "cache_creation_input_tokens"),
            ("cachedInputTokens", "cached_input_tokens"),
            ("reasoningOutputTokens", "reasoning_output_tokens"),
        ] {
            if let Some(n) = usage.get(key).or(usage.get(native)).and_then(Value::as_f64)
                && (0.0..=9_007_199_254_740_991.0).contains(&n)
                && n.fract() == 0.0
            {
                counts[key] = json!(n as u64);
            }
        }
        if counts.is_null() {
            return;
        }
        if cumulative {
            let previous = self.previous.replace(counts.clone());
            for (key, n) in counts.as_object_mut().unwrap() {
                let base = previous.as_ref().and_then(|p| p[key].as_u64()).unwrap_or(0);
                let delta = n.as_u64().unwrap().saturating_sub(base);
                *n = json!(delta + self.fields["usage"][key].as_u64().unwrap_or(0));
            }
        }
        self.fields["usage"] = counts;
    }

    pub fn duration(&mut self, ms: &Value) {
        if ms.as_f64().is_some_and(|n| n >= 0.0) {
            self.fields["elapsedMs"] = ms.clone();
        }
    }

    pub fn error(&mut self, reason: &str) {
        if !reason.is_empty() {
            self.fields["error"] = json!(super::turns::keep(reason));
        }
    }

    pub fn finish(&mut self, at: &str) -> Value {
        let mut fields = self.footer(at);
        let reset = self
            .limits
            .ended(self.model.as_deref().unwrap_or_default())
            .flatten();
        if fields["error"].is_string()
            && let Some(reset) = reset
        {
            fields["resetsAt"] = json!(crate::shared::state::iso(reset));
        }
        self.start("");
        fields
    }

    pub fn footer(&self, at: &str) -> Value {
        let mut fields = self.fields.clone();
        if let Some(reason) = fields["error"].as_str()
            && let Some(now) = iso_ms(at)
            && let Some(Some(reset)) = crate::usage::limits::message::claude(reason, now)
        {
            fields["resetsAt"] = json!(crate::shared::state::iso(reset));
        }
        if let Some(model) = &self.model {
            fields["model"] = json!(model);
        }
        if fields["elapsedMs"].is_null()
            && let (Some(start), Some(end)) = (self.started, iso_ms(at))
            && end >= start
        {
            fields["elapsedMs"] = json!(end - start);
        }
        fields
    }
}
