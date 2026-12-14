//! The profile's record of PR events forwarded into sessions, `pr-events.json`
//! (pr-events/pr-event-ledger.ts `prEventLedger`): each event id once claimed, and the checks a
//! forwarded failure left failing, so their fix is news.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{Value, json};

/// Ids kept: far more than the events of the sessions live at once.
const KEPT: usize = 2_000;

/// What was delivered: event ids, and the checks a delivered failure left failing.
#[derive(Default)]
pub struct Told {
    pub delivered: HashSet<String>,
    pub failing: HashSet<String>,
    /// `failing` as the file lists it.
    pub failing_list: Vec<String>,
}

/// The state's two lists, as `State` (a strict object of string arrays, each defaulting to [])
/// reads them. shortcut: a file that is not that shape is `None`, for the original's
/// invalid_config wording.
fn state(raw: Option<&Value>) -> Option<(Vec<String>, Vec<String>)> {
    let Some(raw) = raw else {
        return Some((Vec::new(), Vec::new()));
    };
    let o = raw.as_object()?;
    if o.keys().any(|k| k != "delivered" && k != "failing") {
        return None;
    }
    let list = |k: &str| -> Option<Vec<String>> {
        match o.get(k) {
            None => Some(Vec::new()),
            Some(v) => v
                .as_array()?
                .iter()
                .map(|s| s.as_str().map(str::to_owned))
                .collect(),
        }
    };
    Some((list("delivered")?, list("failing")?))
}

/// `read`: what was told, nothing when there is no file.
pub fn read(file: &Path) -> Option<Told> {
    let (delivered, failing) = state(crate::shared::state::read_json(file)?.as_ref())?;
    Some(Told {
        delivered: delivered.into_iter().collect(),
        failing: failing.iter().cloned().collect(),
        failing_list: failing,
    })
}

/// `change`: `f` over the state under the lock, the delivered ids cut to the newest `KEPT`.
pub fn change<R>(
    file: &Path,
    f: impl FnOnce(&mut Vec<String>, &mut Vec<String>) -> R,
) -> Option<R> {
    crate::shared::state::change_json::<R, ()>(file, |current| {
        let Some((mut delivered, mut failing)) = state(current) else {
            return crate::shared::state::Change::Original;
        };
        let result = f(&mut delivered, &mut failing);
        let cut = delivered.len().saturating_sub(KEPT);
        let next = json!({"delivered": delivered[cut..], "failing": failing});
        crate::shared::state::Change::Next(next, result)
    })?
    .ok()
}
