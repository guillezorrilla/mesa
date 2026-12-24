//! The Automations of the chosen projects. Each arrives switched off.

use super::bots::off;
use crate::cli::output::Failure;
use crate::profile::moves::item::Unit;
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::sort::{Look, Sorted, Verdict};

/// The rules of no bot; a bot's go with it.
pub(in crate::profile::moves) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let bots = sorted.bots();
    for (key, rule) in lists::all(look.from, List::Automations)? {
        let text = |key: &str| rule[key].as_str();
        let name = text("name").unwrap_or_default();
        let chosen = text("project").map_or(look.along, |p| look.chosen(p));
        if !chosen || text("bot").is_some_and(|bot| bots.contains(bot)) {
            continue;
        }
        let mut unit = Unit::new("automation", name, name);
        let verdict = match (text("bot"), text("session")) {
            (Some(bot), _) => Verdict::Stays(format!("it belongs to the bot {bot}, which stays")),
            (_, Some(id)) if !sorted.has("session", id) => {
                Verdict::Stays(format!("it writes to the session {id}, which stays"))
            }
            _ => Verdict::unless(look.others(&rule.to_string())),
        };
        unit.entry(List::Automations, &key, &rule, &off(&rule));
        sorted.put(look, unit, verdict);
    }
    Ok(())
}
