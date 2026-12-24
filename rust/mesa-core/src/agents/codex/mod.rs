//! What only Codex's app-server has (docs/spikes/structured-chat.md): the requests it waits on Mesa for
//! and the slash commands Mesa runs in its place. agents/runner.rs holds the process and the turn.

pub(crate) mod requests;

use serde_json::{Value, json};

/// Mesa's own variables for the shell Codex runs, on a command line in the session's window, which
/// has both: a person's [shell_environment_policy] may keep them from it, and what they set there
/// stays. Quoted for TOML, where an id of digits alone would be a number.
/// shortcut: their include_only still drops both, as Codex applies it last; add them there if asked.
pub(crate) const SHELL_IDENTITY: &str = concat!(
    r#" -c "shell_environment_policy.set.MESA_SESSION_ID=\"$MESA_SESSION_ID\"""#,
    r#" -c "shell_environment_policy.set.MESA_PROFILE=\"$MESA_PROFILE\"""#,
);

/// SHELL_IDENTITY as argv words, for the app-server of session `id`.
pub(crate) fn shell_identity(id: &str, profile: &str) -> Vec<String> {
    [("MESA_SESSION_ID", id), ("MESA_PROFILE", profile)]
        .into_iter()
        .flat_map(|(name, value)| {
            let value = crate::shared::formats::js_json::compact(&json!(value));
            let set = format!("shell_environment_policy.set.{name}={value}");
            ["-c".to_owned(), set]
        })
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
    fn an_id_of_digits_stays_a_string() {
        let args = shell_identity("12345678", "tide");
        assert_eq!(
            args[1],
            r#"shell_environment_policy.set.MESA_SESSION_ID="12345678""#
        );
    }
}
