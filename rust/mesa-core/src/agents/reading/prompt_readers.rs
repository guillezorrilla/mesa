//! Each agent's reader of the prompt its pane shows (agents/claude/prompt.ts, agents/codex/prompt.ts
//! over agents/prompt.ts): the dialog's kind, tool, summary and options from its last hook event
//! and its pane's tail.

use serde_json::{Map, Value, json};

use crate::shared::formats::schema::{is_js_space, js_trim};

use crate::sessions::answer::pending::{Choice, Prompt};

/// `dialogShowing`: the pane's last line offers Esc to cancel.
pub(crate) fn dialog_showing(tail: &str) -> bool {
    let trimmed = tail.trim_end_matches(is_js_space);
    trimmed
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .to_lowercase()
        .contains("esc to cancel")
}

/// A JavaScript line (`^...$` with the `m` flag).
fn lines(tail: &str) -> impl Iterator<Item = &str> {
    tail.split(['\n', '\r', '\u{2028}', '\u{2029}'])
}

/// A line that is `marker` (optional, with spaces after it) then `text`, with spaces around.
fn line_is(tail: &str, marker: char, text: &str) -> bool {
    lines(tail).any(|l| {
        let l = l.trim_start_matches(is_js_space);
        let l = l
            .strip_prefix(marker)
            .map_or(l, |rest| rest.trim_start_matches(is_js_space));
        l.strip_prefix(text)
            .is_some_and(|rest| rest.chars().all(is_js_space))
    })
}

/// `payloadField`.
pub fn field<'a>(payload: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    payload.and_then(Value::as_object).and_then(|o| o.get(key))
}

/// `toolSummary`: its command, file or address, else the tool's name.
pub fn tool_summary(tool: &str, input: Option<&Value>) -> String {
    for key in ["command", "file_path", "path", "url", "pattern"] {
        if let Some(Value::String(s)) = field(input, key)
            && !js_trim(s).is_empty()
        {
            return s.clone();
        }
    }
    tool.to_owned()
}

pub(crate) fn allow_deny(allow: &'static str) -> Vec<Choice> {
    vec![
        Choice {
            option: json!({"id": "allow", "label": "Allow"}),
            keys: vec![allow],
        },
        Choice {
            option: json!({"id": "deny", "label": "Deny"}),
            keys: vec!["Escape"],
        },
    ]
}

/// agents/claude/prompt.ts `claudePrompt`.
pub(crate) fn claude(tail: &str, event: Option<&Map<String, Value>>) -> Option<Prompt> {
    let event = event?;
    if !dialog_showing(tail) {
        return None;
    }
    let payload = event.get("payload");
    let tool = field(payload, "tool_name")?.as_str()?;
    let input = field(payload, "tool_input");
    if tool == "AskUserQuestion" {
        return question(input, tail).or_else(|| several(input, tail));
    }
    if event["event"] != "PermissionRequest" {
        return None;
    }
    if !tail.to_lowercase().contains("do you want") || !line_is(tail, '\u{276f}', "1. Yes") {
        return None;
    }
    Some(Prompt {
        kind: "permission",
        tool: Some(tool.to_owned()),
        summary: tool_summary(tool, input),
        options: allow_deny("1"),
        free_text: None,
        questions: Vec::new(),
    })
}

/// What AskUserQuestion's input asks: one question of 1 to 8 answers.
#[derive(Clone)]
pub struct Asked {
    pub text: String,
    /// Its short name, on its tab of the dialog.
    pub header: String,
    pub multi: bool,
    /// Each answer by number: `{id, label, description?}`.
    pub choices: Vec<Value>,
}

/// The most answers a question card shows.
pub const MOST_CHOICES: usize = 8;

/// `askedQuestion`: the one question AskUserQuestion's input asks, with 1 to MOST_CHOICES labelled
/// answers.
pub fn asked_question(input: Option<&Value>) -> Option<Asked> {
    match field(input, "questions")?.as_array()?.as_slice() {
        [asked] => read_question(asked),
        _ => None,
    }
}

/// Every question AskUserQuestion's input asks, in order; none when one of them does not read.
pub fn asked_questions(input: Option<&Value>) -> Option<Vec<Asked>> {
    let questions = field(input, "questions")?.as_array()?;
    let read: Vec<Asked> = questions.iter().map(read_question).collect::<Option<_>>()?;
    (!read.is_empty()).then_some(read)
}

fn read_question(asked: &Value) -> Option<Asked> {
    let text = field(Some(asked), "question")?.as_str()?;
    let options = field(Some(asked), "options")?.as_array()?;
    if options.is_empty() || options.len() > MOST_CHOICES {
        return None;
    }
    let mut choices = Vec::new();
    for (i, option) in options.iter().enumerate() {
        let label = field(Some(option), "label")?.as_str()?;
        let mut choice = json!({"id": (i + 1).to_string(), "label": label});
        if let Some(Value::String(d)) = field(Some(option), "description")
            && !d.is_empty()
        {
            choice["description"] = json!(d);
        }
        choices.push(choice);
    }
    let multi = field(Some(asked), "multiSelect") == Some(&Value::Bool(true));
    let header = field(Some(asked), "header").and_then(Value::as_str);
    Some(Asked {
        text: text.to_owned(),
        header: header.unwrap_or_default().to_owned(),
        multi,
        choices,
    })
}

/// `question`: one single-choice question on screen.
fn question(input: Option<&Value>, tail: &str) -> Option<Prompt> {
    let Asked {
        text,
        multi,
        choices,
        ..
    } = asked_question(input)?;
    if multi {
        return None;
    }
    if !tail.contains(&format!("1. {}", choices[0]["label"].as_str()?)) {
        return None;
    }
    let typed = (choices.len() + 1).to_string();
    let free = tail
        .contains(&format!("{typed}. Type something"))
        .then_some(typed);
    const DIGITS: [&str; 8] = ["1", "2", "3", "4", "5", "6", "7", "8"];
    Some(Prompt {
        kind: "question",
        tool: Some("AskUserQuestion".into()),
        summary: text,
        options: choices
            .into_iter()
            .enumerate()
            .map(|(i, option)| Choice {
                option,
                keys: vec![DIGITS[i]],
            })
            .collect(),
        free_text: free,
        questions: Vec::new(),
    })
}

/// Several questions, or one that takes several choices, while their dialog shows one of them.
fn several(input: Option<&Value>, tail: &str) -> Option<Prompt> {
    let questions = asked_questions(input)?;
    if let [one] = questions.as_slice()
        && !one.multi
    {
        return None;
    }
    crate::sessions::answer::dialog::showing(tail, &questions)?;
    Some(Prompt {
        kind: "question",
        tool: Some("AskUserQuestion".into()),
        summary: crate::sessions::answer::questions::summary(&questions),
        options: Vec::new(),
        free_text: None,
        questions,
    })
}

/// agents/codex/prompt.ts `codexPrompt`.
pub(crate) fn codex(tail: &str, event: Option<&Map<String, Value>>) -> Option<Prompt> {
    if !dialog_showing(tail) {
        return None;
    }
    let lower = tail.to_lowercase();
    let command = lower.contains("would you like to run the following command?");
    if !command && !lower.contains("would you like to make the following edits?") {
        return None;
    }
    if !line_is(tail, '\u{203a}', "1. Yes, proceed (y)") {
        return None;
    }
    let hooked = event
        .filter(|e| e["event"] == "PermissionRequest")
        .and_then(|e| e.get("payload"));
    let tool = match field(hooked, "tool_name") {
        Some(Value::String(named)) => named.clone(),
        _ if command => "Bash".into(),
        _ => "apply_patch".into(),
    };
    let summary = if hooked.is_some_and(|h| !crate::shared::formats::js_json::falsy(h)) {
        tool_summary(&tool, field(hooked, "tool_input"))
    } else {
        pane_summary(tail).unwrap_or_else(|| tool.clone())
    };
    Some(Prompt {
        kind: "permission",
        tool: Some(tool),
        summary,
        options: allow_deny("y"),
        free_text: None,
        questions: Vec::new(),
    })
}

/// `paneSummary`: the `$ command` line, else the edit's destination.
pub(crate) fn pane_summary(tail: &str) -> Option<String> {
    let after = |prefix: &str| {
        lines(tail).find_map(|l| {
            let rest = l.trim_start_matches(is_js_space).strip_prefix(prefix)?;
            (!rest.is_empty()).then(|| js_trim(rest).to_owned())
        })
    };
    after("$ ").or_else(|| after("Destination: "))
}
