//! A Setup session (sessions/start/setup-session.ts, open.ts `setupBesideFor`): under
//! `setupWhile: parallel`, a plain terminal, child of the session on a new worktree, whose first
//! line runs that worktree's setup and logs its outcome as a hook event; the note naming it in the
//! goal its agent is given.

use serde_json::{Map, Value, json};

use crate::sessions::start::launch::{Ctx, Refusal};
use crate::shared::process::shell_word;

/// `setupLine`: the setup argv shown and run, then its outcome logged as a SetupDone or
/// SetupFailed hook event through `self hook claude`; sh's 127 says why for a whole command line.
pub fn line(argv: &[String], me: &[String]) -> String {
    let words = |w: &[String]| {
        w.iter()
            .map(|w| shell_word(w))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let me = words(me);
    let log = |event: &str| {
        let json = format!("{{\"hook_event_name\":\"{event}\"}}");
        format!(
            "printf '%s' {} | {me} hook claude >/dev/null 2>&1",
            shell_word(&json)
        )
    };
    let plain: Vec<&str> = argv.iter().map(String::as_str).collect();
    let why = crate::projects::trust::one_string_hint(&plain)
        .map(|hint| {
            format!(
                "; [ \"$status\" -eq 127 ] && printf '%s\\n' {}",
                shell_word(&hint)
            )
        })
        .unwrap_or_default();
    [
        format!("printf '%s\\n' {}", shell_word(&format!("$ {}", argv.join(" ")))),
        words(argv),
        "status=$?".to_owned(),
        format!(
            "if [ \"$status\" -eq 0 ]; then {}; else {}; printf '\\nsetup failed (exit %s)\\n' \"$status\"{why}; fi",
            log("SetupDone"),
            log("SetupFailed")
        ),
    ]
    .join("; ")
}

/// `notedGoal`: `goal` with `setupNote`, for the agent; as it is for no goal, no Setup session,
/// or a slash command or skill (`/`, `$`), whose words after it are its arguments.
pub fn noted_goal(goal: Option<&str>, setup: Option<&str>) -> Option<String> {
    let goal = goal.filter(|g| !g.is_empty())?;
    Some(match setup {
        Some(s) if !goal.starts_with(['/', '$']) => format!(
            "{goal}\n\nWorktree setup runs in your child Setup session {s} (mesa show {s} --json): check it before relying on what it installs."
        ),
        _ => goal.to_owned(),
    })
}

/// `setupBesideFor`'s opener: openSession of a terminal in `project` (registered at `dir`), child
/// of `owner`, in `cwd`, running `setup` first, then named `name`: its id, or core's refusal.
pub fn open(
    ctx: &Ctx,
    owner: &str,
    project: &str,
    dir: &str,
    cwd: &str,
    setup: &[String],
    name: &str,
) -> Option<Result<String, Refusal>> {
    let line = crate::sessions::start::open::login_line(Some(&line(setup, &ctx.me)));
    if let Some(message) = crate::sessions::start::launch::command_refusal(&line) {
        return Some(Err(("usage", message)));
    }
    let mut fields = Map::new();
    fields.insert("kind".into(), json!("terminal"));
    fields.insert("project".into(), json!(project));
    fields.insert("agent".into(), json!("terminal"));
    fields.insert("parent".into(), json!(owner));
    fields.insert("cwd".into(), json!(cwd));
    fields.insert("name".into(), json!(name));
    let command = |_: &Map<String, Value>| Some(line.clone());
    let start = crate::sessions::start::launch::Start {
        carried: Vec::new(),
        additional: Vec::new(),
        worktree: None,
        project: Some(dir),
        skills: None,
        codex_untrusted: None,
        command: &command,
        in_place: false,
    };
    Some(
        crate::sessions::start::launch::launch(ctx, fields, &start)?
            .map(|(record, _)| record["id"].as_str().unwrap_or_default().to_owned()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_a_goal_but_a_command() {
        assert_eq!(
            noted_goal(Some("/review x"), Some("ab")),
            Some("/review x".into())
        );
        assert_eq!(noted_goal(None, Some("ab")), None);
        assert!(noted_goal(Some("g"), Some("ab")).unwrap().starts_with(
            "g\n\nWorktree setup runs in your child Setup session ab (mesa show ab --json)"
        ));
        assert_eq!(noted_goal(Some("g"), None), Some("g".into()));
    }
}
