//! Whether a bot's due Heartbeat or check-in is to run now, and what it asks then.

use crate::bots::goals::prompts;
use crate::bots::{goals, store, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// The failure of a run that is let pass, not tried again: its message is the reason.
pub(crate) const SKIPPED: &str = "skipped";
/// Why a Heartbeat is skipped while its Home works or waits on the person.
pub(crate) const BUSY: &str = "busy";

/// Why one is skipped once the bot has spent its `budgetUsdPerWeek`.
pub(crate) const BUDGET: &str = "budget";

/// What `preset` asks the bot `name` now, or the `SKIPPED` failure that says why it is let pass.
pub(crate) fn prompt(call: &Call, name: &str, preset: &str) -> Result<String, Failure> {
    let bot = store::get(call, name)?;
    let skipped = |why: &str| Err(Failure::new(SKIPPED, why));
    if store::is_paused(&bot) {
        return skipped("paused");
    }
    if !goals::any(&bot) {
        return skipped("no active goal");
    }
    if usage::over_budget(call, &bot)? {
        return skipped(BUDGET);
    }
    let today = crate::shared::local_time::today();
    Ok(prompts::text(&bot, preset, &today))
}
