//! The end of a new bot's brief while its record says `setup: pending`: its first chat asks the
//! person for what is missing, a step at a time, and each step ends in a proposal.

use serde_json::Value;

use crate::bots::projects;
use crate::shared::text::listed::listed;

/// The active goal of `bot` its setup is about, the first.
fn goal(bot: &Value) -> Option<&Value> {
    let goals = bot["goals"].as_array()?;
    goals.iter().find(|goal| goal["state"] == "active")
}

pub(crate) fn pending(bot: &Value) -> bool {
    bot["setup"] == "pending"
}

/// Ends the setup of `bot` once it has a goal, for a caller that saw its milestones answered.
pub(crate) fn settle(bot: &mut Value) {
    if goal(bot).is_some()
        && let Some(bot) = bot.as_object_mut()
    {
        bot.shift_remove("setup");
    }
}

/// What the bot does first in place of waiting for work, going by what it has.
pub(crate) fn steps(bot: &Value) -> String {
    let name = bot["name"].as_str().unwrap_or_default();
    let place = match projects::of(bot)[..] {
        [project] => format!("{project}: its README, its tests and CI, its open issues"),
        [_, ..] => format!(
            "{}: the README, the tests and CI and the open issues of each",
            listed(&projects::of(bot))
        ),
        [] => "what the goal is about, with what you can read from here".to_owned(),
    };
    let mut steps = vec![
        "Say in two lines what a bot is: a named agent that stays, with standing goals, a memory, and wakes of its own that are off until the person turns them on.".to_owned(),
        format!(
            "Say that your name is {name} and ask whether it fits. For another: mesa bots propose rename <name>."
        ),
    ];
    let (of, when) = match goal(bot) {
        Some(goal) => {
            let id = goal["id"].as_str().unwrap_or_default();
            steps[1].push_str(&format!(" You have your goal, {id}: do not ask for one."));
            (id.to_owned(), "When they have answered, ")
        }
        None => {
            steps.push(
                "Ask for a standing goal: something to keep true or make better for as long as they want it, not a task that ends. When your name suggests work, offer two or three such goals to choose from. Then: mesa bots propose goal \"<goal>\".".to_owned(),
            );
            ("<goal id>".to_owned(), "Once the goal is applied, ")
        }
    };
    steps.push(format!(
        "{when}look into {place}. Read only. Then propose one to three milestones for the goal, each with a measure you can take yourself and a target: mesa bots propose milestones {of} '[{{text: ..., measure: ..., target: ...}}]'."
    ));
    steps.push(
        "Offer check-ins, and a Heartbeat when the goal needs steady work, and say that each wake costs tokens. Propose them switched off unless the person asks for them on: mesa bots propose check-ins --daily on --weekly monday --switched-off, mesa bots propose heartbeat on --every 4h --switched-off.".to_owned(),
    );
    let steps: Vec<String> = steps
        .iter()
        .enumerate()
        .map(|(n, step)| format!("{}. {step}", n + 1))
        .collect();
    format!(
        "You are new, and this chat sets you up. Ask only for what is missing, one step at a time, and wait for the person's answer before the next:
{}
Each proposal needs --reason and changes nothing until the person applies it: tell them it waits in Needs you on your Home in the Mesa app, with Apply and Decline (outside this window, mesa bots apply <id> does the same). Name goals and milestones by their words, never by their ids. mesa bots proposals {name} says what waits already: do not propose it twice. When the person wants something else first, do that.",
        steps.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_bot_with_no_goal_is_asked_for_one() {
        let steps = steps(&json!({"name": "release-watcher", "project": "lantern-cove"}));
        for part in [
            "your name is release-watcher",
            "offer two or three such goals",
            "look into lantern-cove",
            "milestones <goal id>",
            "each wake costs tokens",
            "--switched-off",
        ] {
            assert!(steps.contains(part), "{part}: {steps}");
        }
    }

    #[test]
    fn a_bot_with_a_goal_is_asked_for_its_milestones() {
        let bot = json!({"name": "scout", "goals": [
            {"id": "g1", "text": "Rest", "state": "paused"},
            {"id": "g2", "text": "Keep the tables right", "state": "active"},
        ]});
        let steps = steps(&bot);
        assert!(steps.contains("You have your goal, g2"), "{steps}");
        assert!(steps.contains("propose milestones g2"), "{steps}");
        assert!(steps.contains("what the goal is about"), "{steps}");
        assert!(!steps.contains("Ask for a standing goal"), "{steps}");
    }

    #[test]
    fn setup_ends_only_with_a_goal() {
        let mut bot = json!({"name": "scout", "setup": "pending"});
        settle(&mut bot);
        assert!(pending(&bot));
        bot["goals"] = json!([{"id": "g1", "text": "Keep", "state": "active"}]);
        settle(&mut bot);
        assert!(!pending(&bot));
    }
}
