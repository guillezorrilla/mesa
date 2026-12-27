//! What each line of a Codex rollout says (agents/codex/transcripts.ts and steps.ts
//! `codexStepEvents`): a message, a call as steps, the edits a patch makes. codex_rollout.rs reads
//! whether its latest turn goes on.

use serde_json::{Map, Value, json};

use crate::agents::reading::codex_command::{self, script_output};
use crate::agents::reading::turns::{
    Event, HUNK_LINES, Inspection, Message, Step, StepKind, first_line, first_line_of, keep,
    message_of, result_text, text, tool,
};
use crate::shared::formats::schema::{is_js_space, js_trim};

/// Codex's messageIn: a response item that is a message.
pub(super) fn codex_message(entry: &Map<String, Value>, line: &str) -> Option<Message> {
    let payload = entry.get("payload")?;
    (entry.get("type") == Some(&json!("response_item"))
        && payload.get("type") == Some(&json!("message")))
    .then(|| message_of(Some(payload), entry.get("timestamp"), line))?
}

/// Codex's tools by kind; any other name is `other`.
pub(super) fn codex_kind(name: &str) -> &'static str {
    match name {
        "shell" | "exec" | "exec_command" | "local_shell" => "command",
        "update_plan" => "plan",
        "web_search" => "web",
        "view_image" => "read",
        "spawn_agent" => "agent",
        _ => "other",
    }
}

/// codexStepEvents: function, custom and shell calls start tool calls (apply_patch its edits),
/// their outputs finish them, a reasoning summary is a thought.
pub(super) fn codex_events(entry: &Map<String, Value>) -> Option<Vec<Event>> {
    let none = Some(Vec::new());
    if entry.get("type") != Some(&json!("response_item")) {
        return none;
    }
    let Some(payload) = entry.get("payload") else {
        return none;
    };
    let field = |k: &str| text(payload.get(k));
    Some(match payload.get("type").and_then(Value::as_str) {
        Some("function_call" | "custom_tool_call" | "local_shell_call") => {
            codex_call(payload)?.into_iter().map(Event::Start).collect()
        }
        Some("function_call_output" | "custom_tool_call_output")
            if !field("call_id").is_empty() =>
        {
            let output = result_text(payload.get("output"))?;
            let (printed, failed) = script_output(&output);
            vec![Event::Result {
                id: field("call_id").to_owned(),
                failed: failed || exit_failed(printed),
                output: printed.to_owned(),
            }]
        }
        Some("web_search_call") => {
            let query = payload.get("action").and_then(|a| a.get("query"));
            let mut step = tool(field("id"), "web", "web_search", first_line(query), "done");
            step.inspect = Inspection::input(&payload["action"]);
            vec![Event::Start(step)]
        }
        Some("reasoning") => {
            let summary = match payload.get("summary") {
                Some(Value::Array(parts)) => parts
                    .iter()
                    .map(|p| text(p.get("text")))
                    .collect::<Vec<_>>()
                    .join("\n\n"),
                _ => String::new(),
            };
            if js_trim(&summary).is_empty() {
                return none;
            }
            vec![Event::Start(Step {
                id: field("id").to_owned(),
                status: "done",
                kind: StepKind::Thought {
                    text: keep(&summary)?,
                },
                inspect: Inspection::default(),
                at: None,
            })]
        }
        _ => Vec::new(),
    })
}

/// `outputOf`'s check: a JSON output that says it exited non-zero.
fn exit_failed(output: &str) -> bool {
    let head: String = {
        let mut units = 0;
        output
            .chars()
            .take_while(|c| {
                units += c.len_utf16();
                units <= 2000
            })
            .collect()
    };
    for line in head.lines().take_while(|line| *line != "Output:") {
        if let Some(code) = line
            .strip_prefix("Process exited with code ")
            .and_then(|s| s.trim().parse::<i32>().ok())
        {
            return code != 0;
        }
    }
    let mut rest = head.as_str();
    while let Some(at) = rest.find("\"exit_code\"") {
        rest = &rest[at + 11..];
        let after = rest.trim_start_matches(is_js_space);
        let Some(after) = after.strip_prefix(':') else {
            continue;
        };
        let after = after.trim_start_matches(is_js_space);
        let digits = after.strip_prefix('-').unwrap_or(after);
        let n = digits.bytes().take_while(u8::is_ascii_digit).count();
        if n > 0 {
            let exit = &after[..after.len() - digits.len() + n];
            return exit != "0";
        }
    }
    false
}

/// A call's `arguments`, parsed when they are a JSON object (an array reads as one with no
/// fields); `None` when JSON.parse and serde_json might read them apart.
fn arguments_of(raw: Option<&Value>) -> Option<Map<String, Value>> {
    Some(match crate::shared::formats::js_json::parse(text(raw))? {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    })
}

/// `a ?? b`: a field that is neither missing nor null.
fn given<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    map.get(key).filter(|v| !v.is_null())
}

/// The command before it is shortened for display.
fn command_line(command: Option<&Value>) -> String {
    match command {
        Some(Value::Array(words)) => {
            let words: Vec<&str> = words.iter().map(|w| w.as_str().unwrap_or("")).collect();
            codex_command::of_words(&words)
        }
        other => text(other).to_owned(),
    }
}

/// callSteps: one call as its steps.
fn codex_call(payload: &Value) -> Option<Vec<Step>> {
    let field = |k: &str| text(payload.get(k));
    let id = if field("call_id").is_empty() {
        field("id")
    } else {
        field("call_id")
    };
    let name = if field("name").is_empty() {
        "local_shell"
    } else {
        field("name")
    };
    if id.is_empty() {
        return Some(Vec::new());
    }
    let args = arguments_of(payload.get("arguments"))?;
    let input = if field("input").is_empty() {
        text(args.get("input"))
    } else {
        field("input")
    };
    if name == "apply_patch" {
        return patch_edits(id, input);
    }
    if name == "exec" && payload.get("type") == Some(&json!("custom_tool_call")) {
        return codex_command::script_steps(id, input);
    }
    let kind = codex_kind(name);
    let full = if payload.get("type") == Some(&json!("local_shell_call")) {
        command_line(payload.get("action").and_then(|a| a.get("command")))
    } else if kind == "command" {
        let input = Value::String(input.to_owned());
        command_line(
            given(&args, "command")
                .or(given(&args, "cmd"))
                .or(Some(&input)),
        )
    } else {
        let empty = json!("");
        first_line(
            given(&args, "query")
                .or(given(&args, "path"))
                .or(given(&args, "message"))
                .or(Some(&empty)),
        )
    };
    let raw = payload
        .get("arguments")
        .or(payload.get("action"))
        .or(payload.get("input"));
    let mut step = tool(id, kind, name, first_line_of(&full), "running");
    step.inspect = Inspection::input(raw.unwrap_or(&Value::Null));
    step.inspect.single_command = kind == "command" && !full.contains(['\n', '\r']);
    Some(vec![step])
}

/// patchEdits: each file an apply_patch patch adds, deletes or updates, as an edit.
pub(super) fn patch_edits(id: &str, patch: &str) -> Option<Vec<Step>> {
    let mut edits: Vec<(String, Vec<String>)> = Vec::new();
    for line in patch.split('\n') {
        let named = ["*** Add File: ", "*** Delete File: ", "*** Update File: "]
            .iter()
            .find_map(|p| line.strip_prefix(p))
            .filter(|rest| !rest.is_empty() && !rest.contains(['\r', '\u{2028}', '\u{2029}']));
        if let Some(rest) = named {
            edits.push((js_trim(rest).to_owned(), Vec::new()));
        } else if line.starts_with(['-', '+', ' '])
            && !line.starts_with("***")
            && let Some(last) = edits.last_mut()
        {
            last.1.push(line.to_owned());
        }
    }
    Some(
        edits
            .into_iter()
            .enumerate()
            .map(|(at, (path, lines))| Step {
                id: if at > 0 {
                    format!("{id}:{at}")
                } else {
                    id.to_owned()
                },
                status: "running",
                inspect: Inspection {
                    input: keep(&lines.join("\n")),
                    edit_name: Some("apply_patch".into()),
                    ..Inspection::default()
                },
                kind: StepKind::Edit {
                    path,
                    added: lines.iter().filter(|l| l.starts_with('+')).count(),
                    removed: lines.iter().filter(|l| l.starts_with('-')).count(),
                    hunk: lines.into_iter().take(HUNK_LINES).collect(),
                },
                at: None,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exits_and_patch_edits() {
        assert!(exit_failed(r#"{"exit_code": 2}"#));
        assert!(!exit_failed(r#"{"exit_code":0}"#));
        let steps = patch_edits("c", "*** Update File: a.rs\n+x\n-y\n*** Add File: b\n+z").unwrap();
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[1].id, "c:1");
    }
}
