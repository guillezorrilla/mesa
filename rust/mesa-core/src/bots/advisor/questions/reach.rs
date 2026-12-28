//! An advisor reached in its Home: whether it answers now, and what is typed there.

use serde_json::Value;

use crate::bots::{home, store as bots, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::input::send;
use crate::shared::formats::js_json::str_of;

/// Why `advisor` answers nothing now; none when it may.
pub(crate) fn unable(call: &Call, advisor: &Value) -> Result<Option<String>, Failure> {
    let name = str_of(advisor, "name");
    if bots::is_paused(advisor) {
        return Ok(Some(format!("{name} is paused")));
    }
    let over = usage::over_budget(call, advisor)?;
    Ok(over.then(|| format!("{name} has spent its budget of this week")))
}

/// `prompt` typed into the Home of `advisor`: why not, when it takes nothing now.
pub(crate) fn asked(call: &Call, advisor: &Value, prompt: &str) -> Result<Option<String>, Failure> {
    if let Some(why) = unable(call, advisor)? {
        return Ok(Some(why));
    }
    let name = str_of(advisor, "name");
    let asked = home::asked(call, name, None, prompt, send::Flags::default());
    Ok(asked
        .err()
        .map(|failure| format!("{name} could not be asked: {}", failure.message)))
}
