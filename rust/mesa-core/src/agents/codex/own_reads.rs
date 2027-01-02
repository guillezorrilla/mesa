//! Mesa's own reads for a bot's Codex: the sandbox of one that only reads has no network and cannot reach Mesa, so its host
//! runs them for it, outside the sandbox, through a tool of Mesa's. Each is a command that Claude Code runs
//! unasked for such a bot too, and nothing else runs here.

use serde_json::{Value, json};

use crate::agents::claude_rules::mesa_reads;
use crate::bots::advisor::reads::only_unasked;

const NAME: &str = "mesa_read";
const CALL: &str = "item/tool/call";
const SECONDS: u64 = 60;
/// As much as Codex itself keeps of a command's output.
const MOST: usize = 40_000;

/// The tool, as `thread/start` takes it; a thread keeps it as it is resumed.
pub(crate) fn tools() -> Value {
    json!([{
        "type": "function",
        "name": NAME,
        "description": "Runs one Mesa command that only reads, for when your sandbox cannot, such as: mesa tickets --json, mesa tickets show COVE-7, mesa prs show, mesa sessions --json. To answer in the Slack thread that asked: mesa slack reply. Nothing else runs here.",
        "inputSchema": {
            "type": "object",
            "properties": {"command": {"type": "string", "description": "The command, starting with mesa"}},
            "required": ["command"],
            "additionalProperties": false,
        },
    }])
}

/// The command that the line `raw` asks for, and what answers it; none for another line.
pub(crate) fn asked(line: &str) -> Option<Value> {
    if !line.contains(CALL) {
        return None;
    }
    let asked = crate::shared::formats::js_json::parse_lossy(line)?;
    (asked["method"] == CALL && asked["params"]["tool"] == NAME && !asked["id"].is_null())
        .then_some(asked)
}

/// The words of `command` when it is one of those.
fn words(command: &str) -> Option<Vec<String>> {
    let command = command.trim();
    if !command.starts_with("mesa ") || !only_unasked(command) {
        return None;
    }
    // One command with nothing for a shell to do.
    let one = crate::bots::advisor::reads::commands(command)?;
    let words = shlex::split(command)?;
    (one.len() == 1 && mesa_reads(&words.join(" "))).then_some(words)
}

/// Runs what `asked` asks for and answers it.
pub(crate) fn answered(asked: &Value) -> Value {
    let command = asked["params"]["arguments"]["command"]
        .as_str()
        .unwrap_or_default();
    let (ok, text) = match (words(command), crate::shared::self_path::me()) {
        (Some(words), Some(mut me)) => {
            me.extend(words.into_iter().skip(1));
            match crate::shared::process::run_line(&me, SECONDS, b"") {
                Some(ran) => (ran.ok, [ran.stdout, ran.stderr].concat()),
                None => (false, "it did not answer in time".to_owned()),
            }
        }
        _ => (
            false,
            crate::bots::advisor::only_reads::ONLY_READS.to_owned(),
        ),
    };
    let text: String = text.chars().take(MOST).collect();
    json!({"id": asked["id"], "result": {"contentItems": [{"type": "inputText", "text": text}], "success": ok}})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lone_read_of_mesas_runs() {
        for yes in [
            "mesa tickets show COVE-7",
            "mesa sessions --json",
            "mesa slack reply 'Three boats; none left'",
        ] {
            assert!(words(yes).is_some(), "{yes}");
        }
        for no in [
            "mesa worker cove Fix",
            "mesa vault save note",
            "mesa tickets show A; touch a",
            "mesa tickets show A | sh",
            "mesa tickets show $(touch a)",
            "mesa tickets show A > a",
            "cat a",
            "git status",
            "mesa",
        ] {
            assert!(words(no).is_none(), "{no}");
        }
        assert!(asked(r#"{"id":1,"method":"item/tool/call","params":{"tool":"other"}}"#).is_none());
        let refused = answered(&json!({"id": 1, "params": {"arguments": {"command": "rm a"}}}));
        assert_eq!(refused["result"]["success"], false);
    }
}
