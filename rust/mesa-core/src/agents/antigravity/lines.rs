//! What Antigravity writes of its work, as Claude Code writes it, so one set of readers shows both:
//! its tool calls, and the lines of its transcripts
//! (~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript_full.jsonl, agy 1.6).

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// The transcript of conversation `id`, when there is one.
pub(crate) fn transcript(home: &str, id: &str) -> Option<PathBuf> {
    let file = Path::new(home)
        .join(".gemini/antigravity-cli/brain")
        .join(id)
        .join(".system_generated/logs/transcript_full.jsonl");
    file.exists().then_some(file)
}

/// The context window of Antigravity's Gemini models (its ACP `usage_update` says 1048576).
pub(crate) const WINDOW: f64 = 1_048_576.0;

/// The thinking levels Antigravity's models take, as its own picker lists them.
pub(crate) const EFFORTS: [&str; 4] = ["low", "medium", "high", "xhigh"];

/// `gemini-helium-high` as its model and thinking level; an id with no level is the model alone.
pub(crate) fn model_and_effort(id: &str) -> (&str, Option<&str>) {
    match id.rsplit_once('-') {
        Some((model, level)) if EFFORTS.contains(&level) => (model, Some(level)),
        _ => (id, None),
    }
}

/// A question as Claude Code's AskUserQuestion asks it.
pub(super) fn question<'a>(
    text: &str,
    labels: impl Iterator<Item = &'a str>,
    multi: bool,
) -> Value {
    let options: Vec<Value> = labels.map(|label| json!({"label": label})).collect();
    json!({"question": text, "options": options, "multiSelect": multi})
}

/// An Antigravity tool call as the name and input of the Claude Code tool that does the same; one
/// with no such tool keeps its own.
pub(crate) fn tool(name: &str, args: &Value) -> (String, Value) {
    let first = |keys: &[&str]| {
        let found = keys.iter().find_map(|k| args[*k].as_str());
        found.unwrap_or_default().to_owned()
    };
    let path = || {
        first(&[
            "Path",
            "AbsolutePath",
            "TargetFile",
            "FilePath",
            "DirectoryPath",
        ])
    };
    let (as_claude, input) = match name {
        "run_command" => {
            let mut input = json!({"command": first(&["CommandLine"])});
            if let Some(why) = args["toolSummary"].as_str() {
                input["description"] = json!(why);
            }
            if args["BypassSandbox"] == true {
                input["BypassSandbox"] = json!(true);
            }
            ("Bash", input)
        }
        "write_file" => (
            "Write",
            json!({"file_path": path(), "content": first(&["Content"])}),
        ),
        "edit_file" => (
            "Edit",
            json!({
                "file_path": path(),
                "old_string": first(&["Target"]),
                "new_string": first(&["Replacement"]),
            }),
        ),
        "view_file" | "read_file" => ("Read", json!({"file_path": path()})),
        "list_dir" => ("LS", json!({"path": path()})),
        "grep_search" | "find_by_name" => {
            ("Grep", json!({"pattern": first(&["Query", "Pattern"])}))
        }
        "ask_question" if args["questions"].is_array() => {
            let asked = args["questions"].as_array().into_iter().flatten();
            let asked = asked.map(|q| {
                let options = q["options"].as_array().into_iter().flatten();
                let text = q["question"].as_str().unwrap_or_default();
                let labels = options.filter_map(Value::as_str);
                question(text, labels, q["is_multi_select"] == true)
            });
            let questions: Vec<Value> = asked.collect();
            ("AskUserQuestion", json!({"questions": questions}))
        }
        "search_web" => ("WebSearch", json!({"query": first(&["Query", "query"])})),
        "read_url_content" => ("WebFetch", json!({"url": first(&["Url", "url"])})),
        _ => (name, args.clone()),
    };
    // A field this does not know leaves the call as Antigravity made it, rather than an empty one.
    let blank = input
        .as_object()
        .and_then(|fields| fields.values().next())
        .is_some_and(|v| v == "");
    if blank && as_claude != name {
        return (name.to_owned(), args.clone());
    }
    (as_claude.to_owned(), input)
}

/// What the person typed, out of what Antigravity wraps around it.
fn typed(content: &str) -> &str {
    let inside = content.split_once("<USER_REQUEST>").map(|(_, rest)| rest);
    inside
        .and_then(|rest| rest.split_once("</USER_REQUEST>"))
        .map_or(content, |(request, _)| request)
        .trim()
}

/// A tool's output without the two lines Antigravity puts over it.
fn output(content: &str) -> &str {
    let mut rest = content;
    for head in ["Created At: ", "Completed At: "] {
        if rest.starts_with(head) {
            rest = rest.split_once('\n').map_or("", |(_, after)| after);
        }
    }
    rest
}

/// One line of a transcript as the line Claude Code would have written; none for one that is no
/// message and no tool's. A call has no id here: it is the step its result will be.
pub(crate) fn as_claude(entry: &Map<String, Value>) -> Option<Map<String, Value>> {
    let text = |key: &str| entry.get(key).and_then(Value::as_str).unwrap_or_default();
    let step = entry.get("step_index").and_then(Value::as_u64)?;
    let (role, content) = match (text("source"), text("type")) {
        // SYSTEM_SDK: what the person sent through Mesa (hooks/antigravity.rs `persons`).
        ("USER_EXPLICIT" | "SYSTEM_SDK", "USER_INPUT") => ("user", json!(typed(text("content")))),
        ("MODEL", "PLANNER_RESPONSE") => {
            let mut blocks = Vec::new();
            if !text("thinking").trim().is_empty() {
                blocks.push(json!({"type": "thinking", "thinking": text("thinking")}));
            }
            if !text("content").trim().is_empty() {
                blocks.push(json!({"type": "text", "text": text("content")}));
            }
            let calls = entry.get("tool_calls").and_then(Value::as_array);
            for (at, call) in (1..).zip(calls.into_iter().flatten()) {
                let (name, input) = tool(call["name"].as_str().unwrap_or_default(), &call["args"]);
                let id = format!("step-{}", step + at);
                blocks.push(json!({"type": "tool_use", "id": id, "name": name, "input": input}));
            }
            ("assistant", json!(blocks))
        }
        ("MODEL", _) => {
            let failed = matches!(text("status"), "ERROR" | "CANCELED")
                || entry
                    .get("exit_code")
                    .is_some_and(|code| code.as_i64() != Some(0));
            let result = json!([{
                "type": "tool_result",
                "tool_use_id": format!("step-{step}"),
                "content": output(text("content")),
                "is_error": failed,
            }]);
            ("user", result)
        }
        _ => return None,
    };
    let line = json!({
        "type": role,
        "uuid": format!("step-{step}"),
        "timestamp": text("created_at"),
        "message": {"role": role, "content": content},
    });
    match line {
        Value::Object(line) => Some(line),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turns(lines: &[Value]) -> crate::agents::reading::turns::Turns {
        let lines: Vec<String> = lines.iter().map(Value::to_string).collect();
        let (messages, steps) =
            crate::agents::reading::turns::turns(&lines, "antigravity", true).unwrap();
        crate::agents::reading::turns::Turns {
            messages,
            steps,
            truncated: false,
        }
    }

    #[test]
    fn a_transcript_reads_as_what_was_said_and_done() {
        let at = "2026-12-01T10:00:00Z";
        let entries = [
            json!({"step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "created_at": at,
                "content": "<USER_REQUEST>\nCount the boats\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nx\n</ADDITIONAL_METADATA>"}),
            json!({"step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": at, "tool_calls": [
                {"name": "run_command", "args": {"CommandLine": "ls boats", "toolSummary": "List"}},
                {"name": "edit_file", "args": {"Path": "/w/log.md", "Target": "a", "Replacement": "b"}}]}),
            json!({"step_index": 2, "source": "MODEL", "type": "GENERIC", "status": "DONE", "exit_code": 2, "created_at": at,
                "content": "Created At: x\nCompleted At: y\nno such folder"}),
            json!({"step_index": 3, "source": "MODEL", "type": "GENERIC", "status": "DONE", "created_at": at, "content": "ok"}),
            json!({"step_index": 4, "source": "SYSTEM", "type": "SYSTEM_MESSAGE", "created_at": at, "content": "hidden"}),
            json!({"step_index": 5, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": at, "content": "None yet."}),
        ];
        let lines: Vec<_> = entries.iter().map(Value::to_string).collect();
        let captured = crate::agents::reading::turns::conversation(&lines, "antigravity").unwrap();
        assert_eq!(
            captured.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
            ["Count the boats", "None yet."]
        );
        let read = turns(&entries);
        let said: Vec<_> = read.messages.iter().filter(|m| !m.tool).collect();
        assert_eq!(
            said.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
            ["Count the boats", "None yet."]
        );
        let status: Vec<_> = read.steps.iter().map(|(s, _)| s.status).collect();
        assert_eq!(status, ["failed", "done"]);
        assert!(matches!(&read.steps[0].0.kind,
            crate::agents::reading::turns::StepKind::Tool { target, output, .. }
                if target == "ls boats" && output == "no such folder"));
    }

    #[test]
    fn a_call_it_does_not_know_keeps_its_own_words() {
        let args = json!({"Unknown": "x"});
        assert_eq!(tool("view_file", &args), ("view_file".into(), args.clone()));
        assert_eq!(tool("browser_open", &args).0, "browser_open");
        assert_eq!(
            model_and_effort("gemini-4-hydrogen-xhigh"),
            ("gemini-4-hydrogen", Some("xhigh"))
        );
        assert_eq!(model_and_effort("gemini-helium"), ("gemini-helium", None));
    }
}
