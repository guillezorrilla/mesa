//! When a rule's five-field cron is due: the last time it was, the next time it is, and how often.

/// Whether a day matches `fields`: as cron reads them, either of two restricted day fields is enough.
fn on_day(expression: &str, fields: &[[bool; 60]], month: i64, day: i64, weekday: i64) -> bool {
    let words: Vec<&str> = words(expression);
    let has = |n: usize, v: i64| fields[n][v as usize];
    let (day, wday) = (has(2, day), has(4, weekday));
    let days = if words[2] == "*" || words[4] == "*" {
        day && wday
    } else {
        day || wday
    };
    has(3, month) && days
}

fn words(expression: &str) -> Vec<&str> {
    crate::shared::formats::schema::js_trim(expression)
        .split(crate::shared::formats::schema::is_js_space)
        .filter(|w| !w.is_empty())
        .collect()
}

/// The weekday of `day` days since 1970-01-01, a Sunday as 0.
fn weekday(day: i64) -> i64 {
    (day + 4).rem_euclid(7)
}

/// triggers.ts `due`: the latest minute in (after, until] that matches `expression`, in local
/// time; `None` when unsure. It walks back from `until` and skips a day that cannot match whole,
/// where the original walks every minute forward: the same minute, without a minute-by-minute
/// walk over a long gap.
pub(crate) fn due(expression: &str, after: i64, until: i64) -> Option<Option<i64>> {
    let fields = fields(expression)?;
    let first = after.div_euclid(60_000) * 60_000 + 60_000;
    let mut at = until.div_euclid(60_000) * 60_000;
    while at >= first {
        let local = crate::shared::local_time::at(at)?;
        let weekday = weekday(crate::shared::local_time::day_number(at)?);
        let has = |n: usize, v: i64| fields[n][v as usize];
        if !on_day(expression, &fields, local.month, local.day, weekday) {
            // Back to the day before: the wall clock's minutes since midnight, less an hour, so a
            // change of offset today never skips a minute of the day before.
            let since_midnight = local.hour * 60 + local.minute;
            at -= (since_midnight + 1 - 60).max(1) * 60_000;
            continue;
        }
        if has(0, local.minute) && has(1, local.hour) {
            return Some(Some(at));
        }
        at -= 60_000;
    }
    Some(None)
}

/// The first minute after `after` that matches `expression`, in local time, within a year;
/// none past it or when unsure.
pub(crate) fn next(expression: &str, after: i64) -> Option<i64> {
    let fields = fields(expression)?;
    let mut at = after.div_euclid(60_000) * 60_000 + 60_000;
    let end = after + 366 * 86_400_000;
    while at <= end {
        let local = crate::shared::local_time::at(at)?;
        let weekday = weekday(crate::shared::local_time::day_number(at)?);
        if !on_day(expression, &fields, local.month, local.day, weekday) {
            // As `due` walks back: an hour short of midnight, for a change of offset today.
            let left = 1_440 - local.hour * 60 - local.minute;
            at += (left - 60).max(1) * 60_000;
            continue;
        }
        if fields[0][local.minute as usize] && fields[1][local.hour as usize] {
            return Some(at);
        }
        at += 60_000;
    }
    None
}

/// How many times a week `expression` is due, as 28 years average it.
pub(crate) fn a_week(expression: &str) -> Option<f64> {
    // As many of each weekday, and seven leap days.
    const DAYS: i64 = 10_227;
    let fields = fields(expression)?;
    let days = (0..DAYS).filter(|n| {
        let (_, month, day, _) = crate::shared::state::civil(n * 86_400_000);
        on_day(expression, &fields, month, day, weekday(*n))
    });
    let count = |field: &[bool; 60]| field.iter().filter(|on| **on).count();
    let a_day = count(&fields[0]) * count(&fields[1]);
    Some((days.count() * a_day) as f64 * 7.0 / DAYS as f64)
}

/// automations/cron.ts `cronFields`: each field's values (a weekday of 7 read as 0), none when
/// it throws.
pub(crate) fn fields(expression: &str) -> Option<Vec<[bool; 60]>> {
    const LIMITS: [(u64, u64); 5] = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 7)];
    let fields = words(expression);
    if fields.len() != 5 {
        return None;
    }
    let mut out = Vec::new();
    for (at, (field, (min, max))) in fields.iter().zip(LIMITS).enumerate() {
        let mut values = [false; 60];
        for part in field.split(',') {
            let (range, step) = match part.split_once('/') {
                Some((r, s)) => (r, Some(s)),
                None => (part, None),
            };
            let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
            let num = |s: &str| s.parse::<f64>().ok();
            if step.is_some_and(|s| !digits(s)) {
                return None;
            }
            let step_n = step.and_then(num).unwrap_or(1.0);
            let (start, end) = if range == "*" {
                (Some(min as f64), Some(max as f64))
            } else {
                let (a, b) = match range.split_once('-') {
                    Some((a, b)) => (a, Some(b)),
                    None => (range, None),
                };
                if !digits(a) || b.is_some_and(|b| !digits(b)) {
                    return None;
                }
                (num(a), b.and_then(num))
            };
            let start = start?;
            let last = end.unwrap_or(if step.is_some() { max as f64 } else { start });
            if start < min as f64
                || last > max as f64
                || start > last
                || step_n < 1.0
                || step_n > (max - min + 1) as f64
            {
                return None;
            }
            let mut n = start;
            while n <= last {
                values[if at == 4 && n == 7.0 { 0 } else { n as usize }] = true;
                n += step_n;
            }
        }
        out.push(values);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's walk, every minute forward.
    fn walked(expression: &str, after: i64, until: i64) -> Option<Option<i64>> {
        let mut latest = None;
        let mut at = after.div_euclid(60_000) * 60_000 + 60_000;
        while at <= until {
            if due(expression, at - 60_000, at)?.is_some() {
                latest = Some(at);
            }
            at += 60_000;
        }
        Some(latest)
    }

    #[test]
    fn the_walk_back_finds_the_minute_the_walk_forward_does() {
        let start = 1_772_000_000_000; // 2026-02-25
        for expression in [
            "0 9 * * 1",
            "30 2 * 3 *",
            "*/7 * 1-3 * 0",
            "0 0 29 2 *",
            "5 23 * * *",
        ] {
            for (after, days) in [(0, 2), (17, 9), (33, 14)] {
                let after = start + after * 3_600_000;
                let until = after + days * 86_400_000;
                assert_eq!(
                    due(expression, after, until),
                    walked(expression, after, until),
                    "{expression}"
                );
            }
        }
    }

    #[test]
    fn a_minute_past_is_due_for_every_minute() {
        assert_eq!(due("* * * * *", 0, 120_000), Some(Some(120_000)));
        assert_eq!(due("* * * * *", 0, 59_999), Some(None));
    }

    #[test]
    fn crons_read_as_cron_fields_reads_them() {
        let ok = |expression: &str| fields(expression).is_some();
        assert!(ok("*/2 * * * *"));
        assert!(ok(" 0,30 9-17 1-31/2 12 7 "));
        assert!(!ok("* * * *"));
        assert!(!ok("60 * * * *"));
        assert!(!ok("5-1 * * * *"));
        assert!(!ok("*/0 * * * *"));
        assert!(!ok("*/61 * * * *"));
        assert!(!ok("a * * * *"));
        assert!(ok("5/10 * * * *"));
    }

    #[test]
    fn the_next_time_is_the_first_one_due() {
        let start = 1_772_000_000_000;
        for expression in ["*/30 * * * *", "0 9 * * *", "0 9 * * 1", "0 9 1 * *"] {
            let at = next(expression, start).unwrap();
            assert_eq!(due(expression, start, at), Some(Some(at)), "{expression}");
            assert_eq!(
                due(expression, start, at - 60_000),
                Some(None),
                "{expression}"
            );
        }
    }

    #[test]
    fn counts_the_times_a_week() {
        assert_eq!(a_week("*/30 * * * *"), Some(336.0));
        assert_eq!(a_week("0 9 * * *"), Some(7.0));
        let monthly = a_week("0 9 1 * *").unwrap();
        assert!((0.22..0.24).contains(&monthly), "{monthly}");
    }
}
