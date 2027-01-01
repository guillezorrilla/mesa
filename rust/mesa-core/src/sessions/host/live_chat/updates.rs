//! Live-only updates. A final block replaces its deltas under the same step id.
use super::{Inspection, Step, StepKind, Stream, keep};
use serde_json::{Value, json};

impl Stream {
    pub(super) fn thinking(&mut self, id: &str, text: &str, at: &str, done: bool) -> Option<()> {
        if id.is_empty() {
            return Some(());
        }
        let status = if done { "done" } else { "running" };
        if !self.begun.contains(id) {
            if !text.is_empty() {
                self.begin(Step {
                    id: id.to_owned(),
                    status,
                    kind: StepKind::Thought { text: keep(text)? },
                    at: Some(at.into()),
                    inspect: Inspection::default(),
                });
            }
            return Some(());
        }
        self.change(|step| {
            if step.id == id
                && let StepKind::Thought { text: body } = &mut step.kind
            {
                if done {
                    if !text.is_empty() {
                        *body = keep(text)?;
                    }
                } else {
                    body.push_str(text);
                    *body = keep(body)?;
                }
                step.status = status;
            }
            Some(())
        })
    }

    pub(super) fn answered(&mut self, sent: &Value, at: &str) {
        let input = &sent["input"];
        let Some(answers) = input["answers"].as_object().filter(|a| !a.is_empty()) else {
            return;
        };
        let mut step = crate::agents::reading::turns::tool(
            &format!("answer:{}", self.begun.len()),
            "answer",
            "Answered",
            String::new(),
            "done",
        );
        step.inspect = Inspection::input(&input["questions"]);
        step.inspect.result =
            keep(&crate::shared::formats::js_json::compact(&json!(answers))).map(Into::into);
        step.at = Some(at.into());
        self.begin(step);
    }

    fn plan(&mut self, tasks: &Value, at: &str) {
        if !tasks.is_array() {
            return;
        }
        let mut step = crate::agents::reading::turns::tool(
            &format!("plan:{}", self.begun.len()),
            "plan",
            "Plan",
            String::new(),
            "done",
        );
        step.at = Some(at.into());
        step.inspect = Inspection::input(&json!({"entries":tasks}));
        self.begin(step);
    }

    pub(super) fn output(&mut self, id: &str, delta: &str, at: &str) -> Option<()> {
        self.change(|step| {
            if step.id == id
                && !delta.is_empty()
                && let StepKind::Tool { output, .. } = &mut step.kind
            {
                output.push_str(delta);
                *output = keep(output)?;
                step.inspect.output_at = Some(at.into());
            }
            Some(())
        })
    }

    /// Read facts omitted by the older stream parsers directly from this journal entry.
    pub(super) fn facts(&mut self, raw: &Value, e: &Value, at: &str) {
        if e["sidechain"] == true {
            return;
        }
        if let Some(snapshot) = crate::usage::limits::codex_snapshot::rate_limits(raw) {
            self.stats.limits.saw(snapshot);
        }
        let params = &raw["params"];
        if raw["type"] == "plan" {
            self.plan(&raw["entries"], at);
        } else if raw["method"] == "turn/plan/updated" {
            self.plan(&params["plan"], at);
        }
        match e["type"].as_str() {
            Some("turn_started") => self.stats.start(at),
            Some("thread" | "init") => self.stats.model(&e["model"]),
            Some("assistant") => self.stats.model(&raw["message"]["model"]),
            Some("control_response") => self.stats.model(&raw["response"]["response"]["model"]),
            Some("token_usage") => self.stats.usage(&params["tokenUsage"]["total"], true),
            Some("result") => {
                self.stats.duration(&e["durationMs"]);
                self.stats.usage(&raw["usage"], false);
                if e["isError"] == true {
                    let why = [&raw["errors"][0], &raw["result"], &raw["subtype"]]
                        .into_iter()
                        .filter_map(Value::as_str)
                        .find(|s| !s.is_empty());
                    if let Some(why) = why {
                        self.stats.error(why);
                    }
                }
            }
            Some("turn_completed") => {
                self.stats.duration(&params["turn"]["durationMs"]);
                if let Some(why) = e["error"].as_str() {
                    self.stats.error(why);
                }
            }
            Some("error") if e["willRetry"] != true => {
                if let Some(why) = e["message"].as_str() {
                    self.stats.error(why);
                }
            }
            _ => {}
        }
    }

    pub(super) fn settle(&mut self, at: &str) {
        let footer = self.stats.finish(at);
        if !footer.is_null() {
            if let Some(reply) = self.items[self.turn_start..]
                .iter_mut()
                .rev()
                .find(|m| m["from"] == "agent")
            {
                reply["footer"] = footer;
            } else if let Some(reason) = footer["error"].as_str()
                && self.command.is_none()
            {
                self.add(at, reason, "agent");
                self.items.last_mut().unwrap()["footer"] = footer;
            }
        }
        self.turn_start = self.items.len();
        self.command = None;
    }
}
