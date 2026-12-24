//! A form Antigravity asks the person to fill in (ACP's `elicitation/create`, its `ask_question`), as
//! the questions Claude Code's AskUserQuestion asks. Mesa answers one question at a time, so each is
//! a request of its own and the form goes back once all of them are answered.

use serde_json::{Map, Value, json};

use crate::agents::antigravity::lines::question;

/// The most answers a question card shows (agents/reading/prompt_readers.rs).
const MOST: usize = 8;

struct Question {
    /// Its field in the form, and the one that takes typed words.
    key: String,
    other: Option<String>,
    text: String,
    /// What the form takes for each answer, and the answer as it is shown.
    options: Vec<(Value, String)>,
    multi: bool,
    answer: Option<String>,
}

pub(super) struct Form {
    /// Antigravity's id of its request.
    pub rpc: Value,
    /// The tool call that asks.
    pub call: String,
    questions: Vec<Question>,
    content: Map<String, Value>,
}

/// The form's answer to send, and what the tool call shows for it.
pub(super) struct Filled {
    pub result: Value,
    pub said: String,
    pub declined: bool,
}

fn text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

fn read(fields: &Map<String, Value>, key: &str, field: &Value) -> Option<Question> {
    let multi = field["type"] == "array";
    let choices = if multi { &field["items"] } else { field };
    let listed = ["oneOf", "anyOf", "enum"];
    let listed = listed.iter().find_map(|k| choices[*k].as_array())?;
    let options: Vec<(Value, String)> = listed
        .iter()
        .map(|o| match o {
            Value::String(_) => Some((o.clone(), text(o)?)),
            _ => {
                let value = &o["const"];
                Some((value.clone(), text(&o["title"]).or(text(value))?))
            }
        })
        .collect::<Option<_>>()?;
    if options.is_empty() || options.len() > MOST {
        return None;
    }
    let other = format!("{key}_other");
    Some(Question {
        key: key.to_owned(),
        other: fields.contains_key(&other).then_some(other),
        text: text(&field["title"]).or(text(&field["description"]))?,
        options,
        multi,
        answer: None,
    })
}

/// The answers `given` names, joined as Mesa joins several; none when it is the person's own words.
fn picked(options: &[(Value, String)], given: &str) -> Option<Vec<Value>> {
    options.iter().find_map(|(value, label)| {
        let rest = given.strip_prefix(label.as_str())?;
        if rest.is_empty() {
            return Some(vec![value.clone()]);
        }
        let more = picked(options, rest.strip_prefix(", ")?)?;
        Some([vec![value.clone()], more].concat())
    })
}

impl Form {
    /// The form of request `rpc`; none when it has a field a question card cannot show.
    pub fn of(rpc: &Value, params: &Value) -> Option<Form> {
        if params["mode"].as_str().is_some_and(|mode| mode != "form") {
            return None;
        }
        let fields = params["requestedSchema"]["properties"].as_object()?;
        let typed = |key: &str| {
            let of = key.strip_suffix("_other");
            of.is_some_and(|of| fields.contains_key(of))
        };
        let questions: Vec<Question> = fields
            .iter()
            .filter(|(key, _)| !typed(key))
            .map(|(key, field)| read(fields, key, field))
            .collect::<Option<_>>()?;
        (!questions.is_empty()).then(|| Form {
            rpc: rpc.clone(),
            call: text(&params["toolCallId"]).unwrap_or_default(),
            questions,
            content: Map::new(),
        })
    }

    fn id(&self, at: usize) -> String {
        let rpc = self.rpc.to_string();
        format!("{}:{}:{at}", self.call, rpc.trim_matches('"'))
    }

    /// Which of its questions the request `id` is.
    pub fn asks(&self, id: &str) -> Option<usize> {
        (0..self.questions.len()).find(|at| self.id(*at) == id)
    }

    /// Its questions as Claude Code's requests, the first one last: Mesa shows the newest.
    pub fn requests(&self) -> Vec<Value> {
        let all = self.questions.iter().enumerate().rev();
        all.map(|(at, q)| {
            let labels = q.options.iter().map(|(_, label)| label.as_str());
            json!({"type": "control_request", "request_id": self.id(at), "request": {
                "subtype": "can_use_tool",
                "tool_name": "AskUserQuestion",
                "tool_use_id": self.call,
                "input": {"questions": [question(&q.text, labels, q.multi)]},
            }})
        })
        .collect()
    }

    /// The requests not answered yet.
    pub fn open(&self) -> Vec<String> {
        let all = self.questions.iter().enumerate();
        all.filter(|(_, q)| q.answer.is_none())
            .map(|(at, _)| self.id(at))
            .collect()
    }

    /// Takes the answer in `input` (AskUserQuestion's `answers`) to question `at`: the form's own
    /// once it was the last, or once one cannot be given.
    pub fn answer(&mut self, at: usize, input: &Value) -> Option<Filled> {
        let answers = input["answers"].as_object();
        let given = answers.and_then(|a| text(a.values().next()?));
        let q = &mut self.questions[at];
        let given = given.unwrap_or_default();
        let (key, value) = match (picked(&q.options, &given), &q.other) {
            (Some(values), _) if q.multi => (&q.key, json!(values)),
            (Some(mut values), _) if values.len() == 1 => (&q.key, values.remove(0)),
            (_, Some(other)) if !given.is_empty() => (other, json!(given)),
            _ => return Some(declined("It takes only one of its own answers")),
        };
        self.content.insert(key.clone(), value);
        q.answer = Some(given);
        let said: Option<Vec<String>> = self
            .questions
            .iter()
            .map(|q| Some(format!("{}: {}", q.text, q.answer.as_ref()?)))
            .collect();
        Some(Filled {
            said: said?.join("\n"),
            result: json!({"action": "accept", "content": self.content}),
            declined: false,
        })
    }
}

/// A form that gets no answer, and why.
pub(super) fn declined(why: &str) -> Filled {
    Filled {
        result: json!({"action": "decline"}),
        said: why.to_owned(),
        declined: true,
    }
}
