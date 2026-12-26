//! A bot's name made from its goal, as the app's New bot makes one
//! (apps/desktop/src/features/bots/botName.ts).

use serde_json::Value;

use crate::bots::store;

/// Words that say nothing of what a bot looks after.
const SMALL: &[&str] = &[
    "a", "an", "and", "are", "at", "for", "from", "in", "is", "it", "its", "my", "of", "on", "or",
    "our", "that", "the", "this", "to", "with", "your",
];

/// A name from the first words of `goal` that say something, one no bot in `bots` has.
pub(crate) fn from_goal(goal: &str, bots: &[Value]) -> String {
    let start: String = goal.chars().take(200).collect();
    let slug = crate::shared::text::slug::word_slug(&start, store::NAME_CHARS).unwrap_or_default();
    let words: Vec<&str> = slug
        .split('-')
        .filter(|word| !word.is_empty() && !SMALL.contains(word))
        .take(3)
        .collect();
    // Room for the number.
    let name = crate::shared::text::slug::truncated(&words.join("-"), store::NAME_CHARS - 3);
    let name = if name.is_empty() { "bot" } else { &name };
    free(name, bots)
}

/// `name`, or it with the first number no bot in `bots` has.
fn free(name: &str, bots: &[Value]) -> String {
    let mut free = name.to_owned();
    let mut n = 2;
    while store::position(bots, &free).is_some() {
        free = format!("{name}-{n}");
        n += 1;
    }
    free
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_a_bot_after_its_goal_as_the_app_does() {
        assert_eq!(
            from_goal("Keep the CI of our tests green", &[]),
            "keep-ci-tests"
        );
        assert_eq!(from_goal("It is for the", &[]), "bot");
        let bots = [
            json!({"name": "watch-tides"}),
            json!({"name": "watch-tides-2"}),
        ];
        assert_eq!(from_goal("Watch the tides", &bots), "watch-tides-3");
        assert!(store::is_name(&from_goal(&"tidetable".repeat(9), &[])));
    }
}
