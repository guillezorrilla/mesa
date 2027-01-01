//! What only Codex's app-server has (docs/spikes/structured-chat.md): the requests it waits on Mesa for
//! and the slash commands Mesa runs in its place. agents/runner.rs holds the process and the turn.

pub(crate) mod own_reads;
pub(crate) mod queue;
pub(crate) mod requests;

use std::path::Path;

use serde_json::{Value, json};

/// Mesa's own variables for the shell Codex runs, on a command line in the session's window, which
/// has both: a person's [shell_environment_policy] may keep them from it, and what they set there
/// stays. Quoted for TOML, where an id of digits alone would be a number.
const SHELL_IDENTITY: &str = concat!(
    r#" -c "shell_environment_policy.set.MESA_SESSION_ID=\"$MESA_SESSION_ID\"""#,
    r#" -c "shell_environment_policy.set.MESA_PROFILE=\"$MESA_PROFILE\"""#,
);

/// The person's `include_only` with Mesa's variables in it, as Codex applies it after what is set;
/// none when they have none.
/// shortcut: only the user's config.toml is read; read a project's .codex/config.toml if one sets it.
fn included() -> Option<String> {
    let home = crate::hooks::codex::home(Path::new(&crate::profile::context::home()));
    let text = std::fs::read_to_string(home.join("config.toml")).ok()?;
    include_only(&crate::shared::formats::toml::parse(&text)?)
}

fn include_only(config: &Value) -> Option<String> {
    let mut names = config["shell_environment_policy"]["include_only"]
        .as_array()
        .filter(|names| !names.is_empty())?
        .clone();
    names.extend(["MESA_SESSION_ID", "MESA_PROFILE"].map(Value::from));
    let names = crate::shared::formats::js_json::compact(&json!(names));
    Some(format!("shell_environment_policy.include_only={names}"))
}

/// Mesa's variables for the shell of a Codex in a terminal, as words of its command line.
pub(crate) fn terminal_identity() -> String {
    let included =
        included().map(|set| format!(" -c {}", crate::shared::process::shell_word(&set)));
    format!("{SHELL_IDENTITY}{}", included.unwrap_or_default())
}

/// The same as argv words, for the app-server of session `id`.
pub(crate) fn shell_identity(id: &str, profile: &str) -> Vec<String> {
    [("MESA_SESSION_ID", id), ("MESA_PROFILE", profile)]
        .into_iter()
        .map(|(name, value)| {
            let value = crate::shared::formats::js_json::compact(&json!(value));
            format!("shell_environment_policy.set.{name}={value}")
        })
        .chain(included())
        .flat_map(|set| ["-c".to_owned(), set])
        .collect()
}

/// The slash commands Codex's app-server has a request for, which commands.rs lists for a hosted one.
pub(crate) const HOSTED_COMMANDS: [&str; 2] = ["compact", "review"];

/// The request message `text` is a command for: its method, and its params besides the thread.
pub(crate) fn command(text: &str) -> Option<(&'static str, Value)> {
    let text = crate::shared::formats::schema::js_trim(text).strip_prefix('/')?;
    let (name, more) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    match (name, more.trim()) {
        ("compact", _) => Some(("thread/compact/start", json!({}))),
        ("review", "") => {
            let target = json!({"type": "uncommittedChanges"});
            Some(("review/start", json!({"target": target})))
        }
        ("review", asked) => {
            let target = json!({"type": "custom", "instructions": asked});
            Some(("review/start", json!({"target": target})))
        }
        _ => None,
    }
}

/// Whether `method` opens the thread the session is on.
pub(crate) fn opens_thread(method: &str) -> bool {
    ["thread/start", "thread/resume", "thread/fork"].contains(&method)
}

/// What Mesa itself says in the chat, as a message item of Codex's own.
pub(crate) fn said(id: &str, text: &str) -> String {
    let item = json!({"type": "agentMessage", "id": id, "text": text});
    let said = json!({"method": "item/completed", "params": {"item": item}});
    crate::shared::formats::js_json::compact(&said)
}

/// Whether `method` starts a turn, which a refusal of it ends.
pub(crate) fn starts_turn(method: &str) -> bool {
    ["turn/start", "thread/compact/start", "review/start"].contains(&method)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_commands_are_requests_and_other_text_is_a_message() {
        assert_eq!(command(" /compact ").unwrap().0, "thread/compact/start");
        let (method, params) = command("/review").unwrap();
        assert_eq!(method, "review/start");
        assert_eq!(params["target"]["type"], "uncommittedChanges");
        let (_, params) = command("/review the tide table").unwrap();
        assert_eq!(params["target"]["instructions"], "the tide table");
        assert!(command("/reviews").is_none() && command("look at /review").is_none());
    }

    #[test]
    fn what_a_person_includes_only_gets_mesas_names() {
        let config = json!({"shell_environment_policy": {"include_only": ["PATH", "TIDE_*"]}});
        assert_eq!(
            include_only(&config).unwrap(),
            r#"shell_environment_policy.include_only=["PATH","TIDE_*","MESA_SESSION_ID","MESA_PROFILE"]"#
        );
        assert!(include_only(&json!({"shell_environment_policy": {}})).is_none());
    }

    #[test]
    fn an_id_of_digits_stays_a_string() {
        let args = shell_identity("12345678", "tide");
        assert_eq!(
            args[1],
            r#"shell_environment_policy.set.MESA_SESSION_ID="12345678""#
        );
    }
}
