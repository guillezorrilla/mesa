//! Times as the logs' flags give them (logs/since.ts): an age or a date, read as JS reads it.

use crate::logs::cloud::gcloud::Error;
use crate::logs::cloud::query::usage;

/// `Date.parse(text)` for the ISO forms Logging and a person write; `None` for NaN. A shape
/// past these (a day past its month, a date in words), which no Logging time has, reads as NaN.
pub fn date_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    if !b.iter().any(u8::is_ascii_digit) {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let d = b.get(r)?;
        d.iter()
            .all(u8::is_ascii_digit)
            .then(|| std::str::from_utf8(d).ok()?.parse().ok())?
    };
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=days_in).contains(&day) {
        return None;
    }
    let days = crate::shared::calendar::days_from_civil(year, month, day);
    if b.len() == 10 {
        return Some(days * 86_400_000);
    }
    // V8 reads a space for the T, and a time with no zone as local time.
    if !matches!(b[10], b'T' | b' ') || b.get(13) != Some(&b':') {
        return None;
    }
    let (hour, minute) = (num(11..13)?, num(14..16)?);
    let (mut second, mut millis, mut at) = (0, 0, 16);
    if b.get(16) == Some(&b':') {
        second = num(17..19)?;
        at = 19;
        if b.get(19) == Some(&b'.') {
            let digits = b[20..].iter().take_while(|c| c.is_ascii_digit()).count();
            if digits == 0 {
                return None;
            }
            let first: String = text[20..20 + digits.min(3)].to_owned();
            millis = format!("{first:0<3}").parse().ok()?;
            at = 20 + digits;
        }
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let ms = ((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + millis;
    let offset = match &text[at..] {
        "Z" => 0,
        // A time with no zone is local; where the zone cannot be read, as UTC.
        "" => return Some(crate::shared::local_time::utc_of_local(ms).unwrap_or(ms)),
        zone if (zone.len() == 6 || zone.len() == 5)
            && (zone.starts_with('+') || zone.starts_with('-')) =>
        {
            let z = zone.as_bytes();
            let part = |r: std::ops::Range<usize>| {
                z[r.clone()]
                    .iter()
                    .all(u8::is_ascii_digit)
                    .then(|| zone[r].parse::<i64>().ok())?
            };
            let colon = usize::from(z.len() == 6);
            let (h, m) = (part(1..3)?, part(3 + colon..5 + colon)?);
            if (colon == 1 && z[3] != b':') || h > 23 || m > 59 {
                return None;
            }
            let sign = if z[0] == b'-' { -1 } else { 1 };
            sign * (h * 60 + m) * 60_000
        }
        _ => return None,
    };
    Some(ms - offset)
}

/// `new Date(ms).toISOString()` for years 0 to 9999; `None` past them.
pub fn iso(ms: i64) -> Option<String> {
    (-62_167_219_200_000..253_402_300_800_000)
        .contains(&ms)
        .then(|| crate::shared::state::iso(ms))
}

/// since.ts `sinceTime`: an age counted back from `now`, else an ISO time; usage when neither,
/// and toISOString's RangeError (internal) for a time past year 9999.
pub fn since_time(since: &str, now: i64) -> Result<String, Error> {
    let iso = |ms: Option<i64>| {
        ms.and_then(iso)
            .ok_or(("internal", "Invalid time value".to_owned(), None))
    };
    let unit = match since.as_bytes().last() {
        Some(b's') => Some(1),
        Some(b'm') => Some(60),
        Some(b'h') => Some(3600),
        Some(b'd') => Some(86_400),
        _ => None,
    };
    let digits = &since[..since.len().saturating_sub(1)];
    if let Some(unit) = unit
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
    {
        // Past 15 digits the product leaves i64 and JS's exact doubles: out of Date's range.
        let n: Option<i64> = (digits.len() <= 15).then(|| digits.parse().ok()).flatten();
        return iso(n.and_then(|n| now.checked_sub(n.checked_mul(unit * 1000)?)));
    }
    match date_parse(since) {
        Some(at) => iso(Some(at)),
        None => Err(usage(format!(
            "--since must be an ISO time or an age such as 10m, not {since}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_ages() {
        assert_eq!(date_parse("abc"), None);
        assert_eq!(
            date_parse("2026-12-12T10:00:00.123456789Z"),
            Some(1_797_069_600_123)
        );
        assert_eq!(
            date_parse("2026-12-12T10:00:00+01:00"),
            Some(1_797_066_000_000)
        );
        assert_eq!(date_parse("2026-12-12"), Some(1_797_033_600_000));
        assert_eq!(date_parse("2026-02-30"), None);
        assert_eq!(date_parse("2026-12-12T10:00:00,123"), None);
        assert_eq!(
            date_parse("2026-12-12 10:00:00+0100"),
            Some(1_797_066_000_000)
        );
        let now = 1_797_069_600_000;
        assert_eq!(since_time("1h", now).unwrap(), "2026-12-12T09:00:00.000Z");
        assert_eq!(since_time("x", now).unwrap_err().0, "usage");
        assert_eq!(
            since_time("99999999999999d", now).unwrap_err().0,
            "internal"
        );
    }
}
