//! What a bot is asked by its Heartbeat and its check-ins, built from its goals when one is due.

use serde_json::Value;

use crate::bots::goals;
use crate::bots::note::reports;

/// The prompt of `preset` for `bot` on the local day `day`.
pub(crate) fn text(bot: &Value, preset: &str, day: &str) -> String {
    let name = bot["name"].as_str().unwrap_or_default();
    let (what, ask) = match preset {
        "heartbeat" => (
            "Heartbeat",
            "Pick the next step that moves one of these goals on and do it, or hand it to a worker. If nothing is worth doing now, do nothing. Work quietly: write to the person only when you need them, else end with one short line.".to_owned(),
        ),
        "daily" => (
            "Daily check-in",
            format!(
                "Take a fresh reading of each milestone by its measure, record it with mesa bots reading {name} <milestone> <value>, and say it here with the one before. Then go on with the next step toward the goal that needs it most, yourself or with a worker."
            ),
        ),
        "weekly" => (
            "Weekly report",
            format!(
                "Write a report of the last 7 days: for each goal what moved, each milestone's reading against its target, what is stuck and why, and what comes next. {}",
                save(name, "weekly", day)
            ),
        ),
        _ => (
            "Monthly review",
            format!(
                "Review the last month: for each goal whether it is still the right one, and whether its milestones measure it and can be reached. Propose the goals or milestones to add, change, pause or finish with mesa bots propose, each with its reason; only the person changes them. {}",
                save(name, "monthly", day)
            ),
        ),
    };
    format!(
        "[mesa] {what}. It comes on a schedule; nobody typed it. Your goals:\n{}\n\n{ask}",
        goals::lines(bot)
    )
}

fn save(name: &str, kind: &str, day: &str) -> String {
    let path = reports::path(name, kind, day);
    format!(
        "Save it with mesa vault save note --title \"{name} {kind} {day}\" --path {path}, its text on stdin, then tell the person the main points here in a few lines."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_preset_names_the_goals_and_what_to_do() {
        let bot = json!({"name": "scout", "goals": [{"id": "g1", "text": "Keep the tables right", "state": "active"}]});
        for (preset, part) in [
            ("heartbeat", "next step"),
            ("daily", "fresh reading"),
            ("weekly", "--path bots/scout/reports/2026-01-02-weekly.md"),
            ("monthly", "--path bots/scout/reports/2026-01-02-monthly.md"),
        ] {
            let text = text(&bot, preset, "2026-01-02");
            assert!(text.contains("- g1 Keep the tables right\n\n"), "{text}");
            assert!(text.contains(part), "{text}");
        }
    }
}
