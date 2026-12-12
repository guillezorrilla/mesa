//! `mesa usage` as usage/service.ts `list` answers for a profile with no session records: no
//! native files to read, so the ledger (usage/store.ts) is only settled, and the report
//! (usage/summary.ts `summarizeUsage`) is of no rows. Records, or a ledger that holds anything,
//! go to the original, which reads and prices them.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_data;
use crate::state::Change;

/// usage/summary.ts `usageTotals` of no rows with no session left out.
pub fn no_totals() -> Value {
    json!({"events": 0, "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0,
        "estimatedCostUsd": 0, "excluded": 0})
}

/// `list`'s report of no rows at `now`: `summarizeUsage([], now)` with no rows, unknowns or
/// alerts (no known cost reaches a threshold above 0). `None` when local days are not sure.
pub fn report(now: i64) -> Option<Value> {
    let today = crate::local_time::day_number(now)?;
    let daily: Vec<Value> = (0..90)
        .map(|i| json!({"day": crate::local_time::day_of(today - 89 + i), "totals": no_totals(), "models": []}))
        .collect();
    let periods = json!({"today": no_totals(), "7d": no_totals(), "30d": no_totals(),
        "90d": no_totals(), "month": no_totals()});
    Some(
        json!({"rows": [], "unknown": [], "alerts": [], "periods": periods, "daily": daily,
        "breakdown": [], "agents": []}),
    )
}

/// The sync `list` does first, where there is nothing to sync: no session record to read, a
/// config that loads (`usageConfig`), and the ledger merged with nothing, written as
/// `changeJson` writes it. `None` for the original: records, or a ledger with anything in it.
pub fn sync(call: &Call) -> Option<()> {
    if crate::lookups::has_records(call)? {
        return None;
    }
    let config = crate::profile::path(call, "config")?;
    if Path::new(&config).exists() {
        crate::config::load(Path::new(&config))??;
    }
    let ledger = crate::profile::path(call, "usage")?;
    let empty = json!({"rows": [], "sources": {}, "hooks": {}});
    let settled =
        crate::state::change_json::<(), ()>(Path::new(&ledger), |current| match current {
            None => Change::Next(empty.clone(), ()),
            Some(old) if holds_nothing(old) => Change::Next(empty.clone(), ()),
            Some(_) => Change::Original,
        })?;
    settled.ok()
}

/// A ledger with no rows, sources or hooks: `[]` (an early P4 ledger) or the object, `hooks`
/// defaulted.
fn holds_nothing(ledger: &Value) -> bool {
    let empty_object =
        |v: Option<&Value>| v.and_then(Value::as_object).is_some_and(|o| o.is_empty());
    match ledger {
        Value::Array(rows) => rows.is_empty(),
        Value::Object(fields) => {
            fields
                .keys()
                .all(|k| ["rows", "sources", "hooks"].contains(&k.as_str()))
                && fields
                    .get("rows")
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty)
                && empty_object(fields.get("sources"))
                && fields.get("hooks").is_none_or(|h| empty_object(Some(h)))
        }
        _ => false,
    }
}

/// `mesa usage [--session]`: no rows, so its text says none yet whichever session is asked for.
pub fn usage(call: &Call) -> Option<ExitCode> {
    let report = report(crate::state::now_ms())?;
    sync(call)?;
    Some(say_data(
        call.json,
        &report,
        "no qualified native usage yet",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_empty_ledger_holds_nothing() {
        assert!(holds_nothing(&json!([])));
        assert!(holds_nothing(&json!({"rows": [], "sources": {}})));
        assert!(holds_nothing(
            &json!({"rows": [], "sources": {}, "hooks": {}})
        ));
        assert!(!holds_nothing(
            &json!({"rows": [], "sources": {}, "hooks": {}, "x": 1})
        ));
        assert!(!holds_nothing(&json!({"rows": [{}], "sources": {}})));
        assert!(!holds_nothing(&json!({"rows": [], "sources": {"a": {}}})));
        assert!(!holds_nothing(&json!({"sources": {}})));
    }
}
