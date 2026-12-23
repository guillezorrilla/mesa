//! What waited too long for an advisor, or can never be answered by it, passed to the person.

use serde_json::Value;

use crate::bots::advisor::questions::reach::unable;
use crate::bots::advisor::review::hold;
use crate::bots::advisor::store;
use crate::bots::crew::Crew;
use crate::bots::store as bots;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::js_json::str_of;

const MINUTE: i64 = 60_000;
/// How long an advisor that does nothing may leave what waits for it, and one that works.
const SILENT: i64 = 30 * MINUTE;
const WORKING: i64 = 120 * MINUTE;

/// Passes to the person what waits for an advisor that was removed, is paused, has spent its budget,
/// or said nothing for too long.
pub(crate) fn pass_on(call: &Call) {
    // What fails here is tried again by the next command that looks.
    let _ = try_pass_on(call);
}

fn try_pass_on(call: &Call) -> Result<(), Failure> {
    let waits: Vec<Value> = store::list_all(call)?
        .into_iter()
        .filter(store::waits)
        .collect();
    if waits.is_empty() {
        return Ok(());
    }
    let all = bots::list(call)?;
    let crew = Crew::load(call)?;
    for entry in &waits {
        let advisor = bots::by_id(&all, &entry["advisor"]);
        let why = match advisor {
            None => Some("its advisor was removed".to_owned()),
            Some(advisor) => match unable(call, advisor) {
                Ok(Some(why)) => Some(why),
                // One that cannot be read is silent all the same, and holds up no other.
                _ => silent(&crew, advisor, entry),
            },
        };
        if let Some(why) = why {
            let _ = hold::let_go(call, entry, &why);
        }
    }
    Ok(())
}

fn silent(crew: &Crew, advisor: &Value, entry: &Value) -> Option<String> {
    let name = str_of(advisor, "name");
    let since = crate::shared::formats::schema::iso_ms(str_of(entry, "at"))?;
    let waited = crate::shared::state::now_ms() - since;
    let works = || {
        let live = crew.live(name);
        live.iter().any(|r| r["lastState"]["state"] == "working")
    };
    let silent = waited > WORKING || (waited > SILENT && !works());
    silent.then(|| format!("{name} said nothing for {} minutes", waited / MINUTE))
}
