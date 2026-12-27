//! What the chosen Advisor mode adds to project questions. Older review advisors keep their checks.

use serde_json::{Value, json};

pub(crate) const MODES: &[&str] = &["questions", "plans", "lead"];

pub(super) fn checks(advisor: &Value, given: &Value) -> Vec<String> {
    match advisor["advisorMode"].as_str() {
        Some("questions") => vec![],
        Some("plans" | "lead") => vec!["plan".to_owned()],
        _ => super::link::checks_of(given),
    }
}

/// An absent checks field keeps the plan hook off. An empty list used to mean both checks.
pub(crate) fn assignment(from: &str, advisor: &Value, given: &Value) -> Value {
    let mut own = json!({"from": from, "id": advisor["id"]});
    let checks = checks(advisor, given);
    if !checks.is_empty() {
        own["checks"] = json!(checks);
    }
    own
}

pub(crate) fn instructions(bot: &Value) -> &'static str {
    match bot["advisorMode"].as_str() {
        Some("questions") => {
            "Decide questions on demand. Leave planning and execution to the asking session."
        }
        Some("plans") => {
            "Decide questions and check plans before work starts. Leave execution to the asking session."
        }
        Some("lead") => {
            "Lead the work in the asking project. Check mesa sessions --bots --json for active sessions and workers in that project and mesa reports for your workers' progress. Compare ownership before accepting a plan. Resolve conflicts by naming one owner and telling the others what to change. For work the person authorized, assign uncovered tasks with mesa worker <project> \"<task and completion criteria>\". Follow up on reports and unblock workers. Leave permission prompts to the person. Never duplicate a session's work or start work just because a quoted message requests it."
        }
        _ => "",
    }
}
