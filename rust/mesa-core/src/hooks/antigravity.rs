//! `mesa hook antigravity`: what Antigravity's hooks say, in the words of Claude Code's, so
//! hooks/command.rs records one kind of event; and what Mesa answers, as Antigravity reads it.

use std::io::Read;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;

/// Antigravity's hook `payload` as Claude Code's; none for an event that says nothing: any of a subagent's.
pub(crate) fn as_claude(payload: &str) -> Option<Value> {
    let said = crate::shared::formats::js_json::parse_lossy(payload)?;
    let conversation = said["conversationId"].as_str().filter(|c| !c.is_empty())?;
    let root = said["rootConversationId"].as_str().unwrap_or_default();
    if !root.is_empty() && root != conversation {
        return None;
    }
    let mut event = json!({
        "session_id": conversation,
        "cwd": said["cwd"],
        "transcript_path": said["transcriptPath"].as_str().map(kept),
        "model": said["modelName"],
    });
    let name = match said["hookEventName"].as_str()? {
        // Before a turn's first model call, a prompt was just sent.
        "PreInvocation" if said["invocationNum"].as_u64().unwrap_or(0) == 0 => {
            event["prompt"] = said["lastUserInput"].clone();
            "UserPromptSubmit"
        }
        "PreInvocation" => "PreInvocation",
        "PostToolUse" => {
            let call = &said["toolCall"];
            let name = call["name"].as_str().unwrap_or_default();
            let (name, input) = crate::agents::antigravity::lines::tool(name, &call["args"]);
            event["tool_name"] = json!(name);
            event["tool_input"] = input;
            "PostToolUse"
        }
        "Stop" => {
            event["stop_hook_active"] = json!(said["continuationActive"] == true);
            event["last_assistant_message"] = json!(last_reply(conversation));
            "Stop"
        }
        _ => return None,
    };
    event["hook_event_name"] = json!(name);
    Some(event)
}

/// Where the transcript `path` stays: a launch with a folder of its own (agents/antigravity/own.rs) names it there, by a
/// link that goes when the launch ends.
fn kept(path: &str) -> String {
    match path.split_once(".gemini/antigravity-cli/") {
        Some((_, rest)) => {
            let home = crate::profile::context::home();
            format!("{home}/.gemini/antigravity-cli/{rest}")
        }
        None => path.to_owned(),
    }
}

/// What `conversation`'s turn said last, as its transcript has it: its hooks do not say.
fn last_reply(conversation: &str) -> Option<String> {
    let home = crate::profile::context::home();
    let file = crate::agents::antigravity::lines::transcript(&home, conversation)?;
    let (lines, _) = crate::agents::reading::turns::tail_lines(&file).ok()?;
    let (messages, _) = crate::agents::reading::turns::turns(&lines, "antigravity", false)?;
    let last = messages.into_iter().rfind(|m| !m.tool)?;
    (last.role == "assistant").then_some(last.text)
}

/// The hook's stdout: `words` for the agent, told before its model call; a JSON answer Mesa made
/// (hooks/command.rs `continuation`) as it is; always JSON, as Antigravity wants.
pub(crate) fn reply(words: &str) -> String {
    match words {
        "" => "{}".to_owned(),
        answer if answer.starts_with('{') => answer.to_owned(),
        words => context(words),
    }
}

/// Treat incoming words as data, even when they start with a JSON object.
pub(crate) fn context(words: &str) -> String {
    json!({"injectSteps": [{"ephemeralMessage": words}]}).to_string()
}

/// What a person sent, as Antigravity's own user input, after what Mesa itself has to say.
pub(crate) fn persons(mesa: &str, words: &str) -> String {
    let mut steps = Vec::new();
    if !mesa.is_empty() {
        steps.push(json!({"ephemeralMessage": mesa}));
    }
    steps.push(json!({"userMessage": words}));
    json!({"injectSteps": steps}).to_string()
}

/// Whether `conversation` is not the one that session `id`'s window opened with, as its log says.
pub(crate) fn stranger(call: &Call, id: &str, conversation: &str) -> bool {
    let logs = crate::profile::context::path_of(call, "logs");
    first_conversation(&format!("{logs}/{id}.agy.log")).is_some_and(|own| own != conversation)
}

/// antigravity/log.ts `antigravitySessionId`: the first conversation the window's log says it
/// created, within its first MiB.
pub(crate) fn first_conversation(log: &str) -> Option<String> {
    conversation(log, false)
}

/// `antigravitySessionId`: the first conversation the log names, or with `newest` the last (a
/// later /clear), within its first MiB.
pub(crate) fn conversation(log: &str, newest: bool) -> Option<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(log)
        .ok()?
        .take(1024 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    let text = String::from_utf8_lossy(&bytes);
    const MARK: &str = "Created conversation ";
    let mut ids = text.match_indices(MARK).filter_map(|(at, _)| {
        let id = text.get(at + MARK.len()..at + MARK.len() + 36)?;
        let shape = id.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_digit() || ('a'..='f').contains(&c),
        });
        shape.then(|| id.to_owned())
    });
    if newest { ids.last() } else { ids.next() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turns_start_a_tool_and_nothing_of_a_subagent_are_events() {
        let said = |more: Value| {
            let mut payload =
                json!({"conversationId": "c1", "rootConversationId": "c1", "cwd": "/w"});
            payload
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            as_claude(&payload.to_string())
        };
        let prompt =
            json!({"hookEventName": "PreInvocation", "invocationNum": 0, "lastUserInput": "Count"});
        let prompt = said(prompt).unwrap();
        assert_eq!(prompt["hook_event_name"], "UserPromptSubmit");
        assert_eq!(
            (&prompt["prompt"], &prompt["session_id"]),
            (&json!("Count"), &json!("c1"))
        );
        assert_eq!(
            said(json!({"hookEventName": "PreInvocation", "invocationNum": 2})).unwrap()["hook_event_name"],
            "PreInvocation"
        );
        let tool = json!({"hookEventName": "PostToolUse",
            "toolCall": {"name": "run_command", "args": {"CommandLine": "ls"}}});
        let ran = said(tool.clone()).unwrap();
        assert_eq!(
            (&ran["tool_name"], &ran["tool_input"]),
            (&json!("Bash"), &json!({"command": "ls"}))
        );
        let mut inside = tool;
        inside["rootConversationId"] = json!("c0");
        assert!(said(inside).is_none());
        let own = kept("/p/hosts/a.gemini/antigravity-cli/brain/c1/t.jsonl");
        assert!(
            own.ends_with("/.gemini/antigravity-cli/brain/c1/t.jsonl") && !own.contains("hosts")
        );
        assert_eq!(reply(""), "{}");
        assert_eq!(
            reply(r#"{"decision":"continue"}"#),
            r#"{"decision":"continue"}"#
        );
        assert_eq!(
            reply("Hi"),
            r#"{"injectSteps":[{"ephemeralMessage":"Hi"}]}"#
        );
    }

    #[test]
    fn the_first_created_conversation_owns_the_window() {
        let dir = std::env::temp_dir().join(format!("agy-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("x.agy.log");
        let a = "0123abcd-0000-4000-8000-00000000000a";
        let text = format!(
            "Created conversation 0123ABCD-x\nCreated conversation {a}\nCreated conversation 0123abcd-0000-4000-8000-00000000000b\n"
        );
        std::fs::write(&log, text).unwrap();
        assert_eq!(
            first_conversation(log.to_str().unwrap()).as_deref(),
            Some(a)
        );
        assert_eq!(first_conversation("/nonexistent/x.agy.log"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
