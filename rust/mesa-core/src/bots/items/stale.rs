//! An open item nothing changed on for as many days as its bot's `staleDays`: only a mark for the
//! person, worked out when read. Nothing is done about it.

use serde_json::{Value, json};

use crate::shared::formats::schema::iso_ms;
use crate::shared::state::{now_iso, now_ms};
use crate::tasks::activity;

const DAY_MS: i64 = 24 * 60 * 60_000;

/// Keeps that `item` changed now, where its activity does not say so.
pub(super) fn touch(item: &mut Value) {
    item["changedAt"] = json!(now_iso());
}

/// For how many whole days nothing changed on `item`, once those are `after` or more. A snooze that
/// ended counts as a change.
pub(super) fn days(item: &Value, after: i64) -> Option<i64> {
    let entries = activity::entries(item).iter().map(|e| &e["at"]);
    let own = ["createdAt", "changedAt", "snoozedUntil"].map(|key| &item[key]);
    let times = entries.chain(own).chain([&item["confirmed"]["at"]]);
    let last = times.filter_map(|at| iso_ms(at.as_str()?)).max()?;
    Some((now_ms() - last) / DAY_MS).filter(|days| *days >= after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::state::iso;

    #[test]
    fn counts_from_the_last_change_of_any_kind() {
        let ago = |days: i64| json!(iso(now_ms() - days * DAY_MS));
        let mut item = json!({"number": 1, "createdAt": ago(20), "activity": [{"at": ago(9)}]});
        assert_eq!((days(&item, 9), days(&item, 10)), (Some(9), None));
        for key in ["changedAt", "snoozedUntil"] {
            item[key] = ago(4);
            assert_eq!(days(&item, 1), Some(4), "{key}");
            item[key] = Value::Null;
        }
        item["confirmed"] = json!({"at": ago(2)});
        assert_eq!(days(&item, 1), Some(2));
    }
}
