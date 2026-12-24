//! When a reset Claude Code wrote in words happens: its `/usage` reply (usage/limits/plan_usage.rs) and its
//! limit message (usage/limits/message.rs) write one alike.

const DAY_MS: i64 = 86_400_000;

/// `3:40am`, `6pm`, `15:00`: hours and minutes.
fn clock(text: &str) -> Option<(i64, i64)> {
    let lower = text.trim().to_ascii_lowercase();
    let (time, half) = match (lower.strip_suffix("am"), lower.strip_suffix("pm")) {
        (Some(t), _) => (t, Some(0)),
        (_, Some(t)) => (t, Some(12)),
        _ => (lower.as_str(), None),
    };
    let (h, m) = time.trim().split_once(':').unwrap_or((time.trim(), "0"));
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    let h = match half {
        Some(add) if (1..=12).contains(&h) => h % 12 + add,
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// When a reset Claude wrote happens (`Nov 16 at 2:10pm (America/Vancouver)`, `6pm
/// (America/Vancouver)`, the zone the Mac's when none is named): the first such time from
/// `now_ms` on, in milliseconds since 1970; none for text in another shape.
pub fn resets_at(text: &str, now_ms: i64) -> Option<i64> {
    use crate::shared::local_time::{offset_ms, utc_of_wall, zone_offset_ms};
    let text = text.trim();
    let (when, zone) = match text.strip_suffix(')').and_then(|t| t.rsplit_once(" (")) {
        Some((when, zone)) => (when.trim(), Some(zone)),
        None => (text, None),
    };
    let offset = |utc: i64| match zone {
        Some(zone) => zone_offset_ms(zone, utc),
        None => offset_ms(utc),
    };
    let (day, time) = match when.split_once(" at ") {
        Some((day, time)) => (Some(day), time),
        None => (None, when),
    };
    let (h, m) = clock(time)?;
    let wall_now = now_ms + offset(now_ms)?;
    let (year, month, today, _) = crate::shared::state::civil(wall_now);
    let wall = |y: i64, mo: i64, d: i64| {
        crate::shared::calendar::days_from_civil(y, mo, d) * DAY_MS + (h * 60 + m) * 60_000
    };
    let wall = match day {
        Some(day) => {
            let (name, d) = day.trim().split_once(' ')?;
            let mo = MONTHS.iter().position(|m| *m == name)? as i64 + 1;
            let d: i64 = d.trim().parse().ok().filter(|d| (1..=31).contains(d))?;
            // A date a day or more behind now is next year's (a reset late in December read in January's terms).
            let this = wall(year, mo, d);
            if this < wall_now - DAY_MS {
                wall(year + 1, mo, d)
            } else {
                this
            }
        }
        None => {
            let this = wall(year, month, today);
            if this < wall_now - 60_000 {
                this + DAY_MS
            } else {
                this
            }
        }
    };
    utc_of_wall(wall, offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_is_the_next_such_time_in_its_zone() {
        let at = |iso: &str| crate::shared::formats::schema::iso_ms(iso).unwrap();
        // 2026-11-16 08:00 at UTC-8 (a fixed zone: a region's rules can change, as Vancouver's did).
        let now = at("2026-11-16T16:00:00.000Z");
        assert_eq!(
            resets_at("Nov 16 at 2:10pm (Etc/GMT+8)", now),
            Some(at("2026-11-16T22:10:00.000Z"))
        );
        assert_eq!(
            resets_at("6am (Etc/GMT+8)", now),
            Some(at("2026-11-17T14:00:00.000Z"))
        );
        assert_eq!(
            resets_at("12pm (UTC)", now),
            Some(at("2026-11-17T12:00:00.000Z"))
        );
        // January's reset read in late December is next year's.
        let december = at("2026-12-30T12:00:00.000Z");
        assert_eq!(
            resets_at("Jan 2 at 9am (UTC)", december),
            Some(at("2027-01-02T09:00:00.000Z"))
        );
        assert!(resets_at("soon", now).is_none());
        assert!(resets_at("Nov 16 at 2:10pm (../etc/passwd)", now).is_none());
    }
}
