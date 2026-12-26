//! The process's local time as Node's `Date` reads it: the zone TZ names, else /etc/localtime,
//! read from its TZif file. `None` where this cannot be sure (a TZ that is no zone name, leap
//! seconds, a time past the file's last transition in a zone that still changes its clocks): the
//! original decides then.

use std::cell::RefCell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::shared::system::linux;

/// The local wall-clock date and time of one instant, to the minute.
pub struct Local {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
}

impl Local {
    /// lib/time.ts `localDay`: YYYY-MM-DD.
    pub fn day(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// lib/time.ts `obsidianDateTime`: YYYY-MM-DDTHH:mm.
    pub fn minute(&self) -> String {
        format!("{}T{:02}:{:02}", self.day(), self.hour, self.minute)
    }
}

/// `utc_ms` (milliseconds since 1970) in local time.
pub fn at(utc_ms: i64) -> Option<Local> {
    let offset = offset_secs(utc_ms.div_euclid(1000))?;
    let (year, month, day, rest) = crate::shared::state::civil(utc_ms + offset * 1000);
    Some(Local {
        year,
        month,
        day,
        hour: rest / 3_600_000,
        minute: rest / 60_000 % 60,
    })
}

/// `utc_ms` as a person reads it in a notice, 2026-12-16 09:10; in UTC, and saying so, where the
/// zone does not read.
pub(crate) fn said(utc_ms: i64) -> String {
    match at(utc_ms) {
        Some(local) => format!("{} {:02}:{:02}", local.day(), local.hour, local.minute),
        None => format!(
            "{} UTC",
            crate::shared::state::iso(utc_ms)[..16].replace('T', " ")
        ),
    }
}

/// The local day it is now; the UTC one where the zone does not read.
pub fn today() -> String {
    let now = crate::shared::state::now_ms();
    at(now).map_or_else(
        || crate::shared::state::iso(now)[..10].to_owned(),
        |local| local.day(),
    )
}

/// The zone's offset from UTC, in milliseconds, at `utc_ms`.
pub fn offset_ms(utc_ms: i64) -> Option<i64> {
    Some(offset_secs(utc_ms.div_euclid(1000))? * 1000)
}

/// The UTC instant of local wall-clock time `local_ms` (as if it were UTC), as V8 reads a time
/// with no zone: a time a clock change skips or repeats takes the offset in effect before it.
pub fn utc_of_local(local_ms: i64) -> Option<i64> {
    utc_of_wall(local_ms, offset_ms)
}

/// Zone `zone`'s offset from UTC (`America/Vancouver`), in milliseconds, at `utc_ms`; `None`
/// for a name that is not a plain zone name or has no zone file.
pub fn zone_offset_ms(zone: &str, utc_ms: i64) -> Option<i64> {
    let file = zone_file(zone)?;
    Some(tzif(&std::fs::read(file).ok()?, utc_ms.div_euclid(1000))? * 1000)
}

/// `utc_of_local` in the zone `offset` gives the offset of, in milliseconds, at a UTC instant.
pub fn utc_of_wall(local_ms: i64, offset: impl Fn(i64) -> Option<i64>) -> Option<i64> {
    const DAY: i64 = 86_400_000;
    let (before, after) = (offset(local_ms - DAY)?, offset(local_ms + DAY)?);
    let fits = |o: i64| Some(offset(local_ms - o)? == o);
    Some(if !fits(before)? && fits(after)? {
        local_ms - after
    } else {
        local_ms - before
    })
}

/// The local calendar day `utc_ms` falls on, as days since 1970-01-01.
pub fn day_number(utc_ms: i64) -> Option<i64> {
    Some((utc_ms + offset_ms(utc_ms)?).div_euclid(86_400_000))
}

/// lib/time.ts `localDay` of local day `n` (days since 1970-01-01).
pub fn day_of(n: i64) -> String {
    let (year, month, day, _) = crate::shared::state::civil(n * 86_400_000);
    format!("{year:04}-{month:02}-{day:02}")
}

/// When local day `n` starts, as `new Date(y, m, d)` gives it; `None` when its midnight is not on
/// the zone's clock (a change skips it), where V8 moves it.
pub fn midnight(n: i64) -> Option<i64> {
    let wall = n * 86_400_000;
    let first = wall - offset_ms(wall)?;
    [first, wall - offset_ms(first)?]
        .into_iter()
        .find(|t| offset_ms(*t).is_some_and(|o| t + o == wall))
}

/// Intl.DateTimeFormat().resolvedOptions().timeZone: the zone TZ names, else /etc/localtime's link
/// target. Only a region's zone that ICU names as it is given, or UTC by one of its names; any
/// other (a link ICU renames, a legacy name, a case it corrects) is `None`.
pub fn zone_name() -> Option<String> {
    let name = match std::env::var("TZ") {
        Ok(tz) => tz.strip_prefix(':').unwrap_or(&tz).to_owned(),
        Err(std::env::VarError::NotPresent) => {
            match std::fs::read_link("/etc/localtime") {
                // As `offset_in` reads it.
                Err(e) if linux() && e.kind() == std::io::ErrorKind::NotFound => "UTC".into(),
                target => {
                    let target = target.ok()?;
                    let target = target.to_str()?;
                    target.get(target.rfind("zoneinfo/")? + 9..)?.to_owned()
                }
            }
        }
        Err(_) => return None,
    };
    if ["UTC", "Etc/UTC"].contains(&name.as_str()) {
        return Some("UTC".into());
    }
    const REGIONS: [&str; 9] = [
        "Africa",
        "America",
        "Antarctica",
        "Asia",
        "Atlantic",
        "Australia",
        "Europe",
        "Indian",
        "Pacific",
    ];
    let mut parts = name.split('/');
    if !REGIONS.contains(&parts.next()?) || RENAMED.contains(&name.as_str()) {
        return None;
    }
    // Each part as the zone folder spells it, so a case-blind file system cannot pass a wrong case.
    let mut dir = PathBuf::from("/usr/share/zoneinfo");
    for part in name.split('/') {
        let named = std::fs::read_dir(&dir)
            .ok()?
            .flatten()
            .any(|e| e.file_name().to_str() == Some(part));
        if part.is_empty() || part.starts_with('.') || !named {
            return None;
        }
        dir.push(part);
    }
    dir.is_file().then_some(name)
}

/// Region zones ICU (Node 24) reports under another name: `Asia/Kolkata` as `Asia/Calcutta`.
const RENAMED: [&str; 71] = [
    "Africa/Asmara",
    "Africa/Timbuktu",
    "America/Argentina/Buenos_Aires",
    "America/Argentina/Catamarca",
    "America/Argentina/ComodRivadavia",
    "America/Argentina/Cordoba",
    "America/Argentina/Jujuy",
    "America/Argentina/Mendoza",
    "America/Atikokan",
    "America/Atka",
    "America/Ensenada",
    "America/Fort_Wayne",
    "America/Indiana/Indianapolis",
    "America/Kentucky/Louisville",
    "America/Knox_IN",
    "America/Montreal",
    "America/Nipigon",
    "America/Nuuk",
    "America/Pangnirtung",
    "America/Porto_Acre",
    "America/Rainy_River",
    "America/Rosario",
    "America/Santa_Isabel",
    "America/Shiprock",
    "America/Thunder_Bay",
    "America/Virgin",
    "America/Yellowknife",
    "Antarctica/South_Pole",
    "Asia/Ashkhabad",
    "Asia/Choibalsan",
    "Asia/Chongqing",
    "Asia/Chungking",
    "Asia/Dacca",
    "Asia/Harbin",
    "Asia/Ho_Chi_Minh",
    "Asia/Istanbul",
    "Asia/Kashgar",
    "Asia/Kathmandu",
    "Asia/Kolkata",
    "Asia/Macao",
    "Asia/Tel_Aviv",
    "Asia/Thimbu",
    "Asia/Ujung_Pandang",
    "Asia/Ulan_Bator",
    "Asia/Yangon",
    "Atlantic/Faroe",
    "Atlantic/Jan_Mayen",
    "Australia/ACT",
    "Australia/Canberra",
    "Australia/Currie",
    "Australia/LHI",
    "Australia/NSW",
    "Australia/North",
    "Australia/Queensland",
    "Australia/South",
    "Australia/Tasmania",
    "Australia/Victoria",
    "Australia/West",
    "Australia/Yancowinna",
    "Europe/Belfast",
    "Europe/Kyiv",
    "Europe/Nicosia",
    "Europe/Tiraspol",
    "Europe/Uzhgorod",
    "Europe/Zaporozhye",
    "Pacific/Chuuk",
    "Pacific/Johnston",
    "Pacific/Kanton",
    "Pacific/Pohnpei",
    "Pacific/Samoa",
    "Pacific/Yap",
];

/// The zone's offset from UTC, in seconds, at `t` seconds since 1970.
fn offset_secs(t: i64) -> Option<i64> {
    match std::env::var("TZ") {
        Err(std::env::VarError::NotPresent) => {
            offset_in("/etc/localtime".into(), linux().then_some(0), t)
        }
        Err(_) => None,
        Ok(tz) => offset_in(zone_file(tz.strip_prefix(':').unwrap_or(&tz))?, None, t),
    }
}

/// `offset_secs` by zone file `file`, and `missing` when there is none: a small Linux machine has no
/// /etc/localtime, which means UTC to every program on it.
fn offset_in(file: PathBuf, missing: Option<i64>, t: i64) -> Option<i64> {
    ZONE.with_borrow_mut(|kept| {
        let fresh = kept
            .as_ref()
            .is_some_and(|(name, read, _)| *name == file && read.elapsed() < ZONE_KEPT);
        if !fresh {
            let data = match std::fs::read(&file) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return missing,
                data => data.ok()?,
            };
            *kept = Some((file, Instant::now(), data));
        }
        tzif(&kept.as_ref()?.2, t)
    })
}

/// How long a zone file read is used again: a usage report asks for hundreds of thousands of
/// times at once, and a running server still follows a change of zone.
const ZONE_KEPT: Duration = Duration::from_secs(1);

thread_local! {
    static ZONE: RefCell<Option<(PathBuf, Instant, Vec<u8>)>> = const { RefCell::new(None) };
}

/// The zone file of zone `name`; none for a name that could leave the zone folder.
fn zone_file(name: &str) -> Option<PathBuf> {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_+-/".contains(c);
    if name.is_empty()
        || name.starts_with('/')
        || name.split('/').any(|part| part.is_empty() || part == "..")
        || !name.chars().all(plain)
    {
        return None;
    }
    Some(PathBuf::from("/usr/share/zoneinfo").join(name))
}

/// RFC 8536: the UTC offset a TZif file gives at `t`.
fn tzif(data: &[u8], t: i64) -> Option<i64> {
    // isutcnt, isstdcnt, leapcnt, timecnt, typecnt, charcnt
    let header = |at: usize| -> Option<[usize; 6]> {
        if data.get(at..at + 4)? != b"TZif" {
            return None;
        }
        let mut counts = [0usize; 6];
        for (i, count) in counts.iter_mut().enumerate() {
            let b = data.get(at + 20 + i * 4..at + 24 + i * 4)?;
            *count = u32::from_be_bytes(b.try_into().ok()?) as usize;
        }
        Some(counts)
    };
    let [isut, isstd, leap, times, types, chars] = header(0)?;
    let (at, width, [isut, isstd, leap, times, types, chars]) = if *data.get(4)? >= b'2' {
        let v2 = 44 + times * 5 + types * 6 + chars + leap * 8 + isstd + isut;
        (v2 + 44, 8, header(v2)?)
    } else {
        (44, 4, [isut, isstd, leap, times, types, chars])
    };
    if leap > 0 || types == 0 {
        return None;
    }
    let time = |i: usize| -> Option<i64> {
        let b = data.get(at + i * width..at + (i + 1) * width)?;
        Some(if width == 8 {
            i64::from_be_bytes(b.try_into().ok()?)
        } else {
            i64::from(i32::from_be_bytes(b.try_into().ok()?))
        })
    };
    let indexes = at + times * width;
    let infos = indexes + times;
    let offset = |kind: usize| -> Option<i64> {
        if kind >= types {
            return None;
        }
        let b = data.get(infos + kind * 6..infos + kind * 6 + 4)?;
        Some(i64::from(i32::from_be_bytes(b.try_into().ok()?)))
    };
    let mut last = None;
    for i in 0..times {
        if time(i)? > t {
            break;
        }
        last = Some(i);
    }
    let Some(i) = last else {
        return offset(0);
    };
    if i + 1 == times && width == 8 {
        // Past the table the footer's POSIX rule decides; one with daylight saving is not read here.
        let footer = infos + types * 6 + chars + leap * 12 + isstd + isut;
        if data.get(footer..)?.contains(&b',') {
            return None;
        }
    }
    offset(usize::from(*data.get(indexes + i)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_local_zone_file_is_utc() {
        assert_eq!(offset_in("/no/such/file".into(), Some(0), 1), Some(0));
        assert_eq!(offset_in("/no/such/file".into(), None, 1), None);
    }

    #[test]
    fn reads_the_zone_files() {
        let read = |zone: &str, t: i64| {
            tzif(
                &std::fs::read(format!("/usr/share/zoneinfo/{zone}")).unwrap(),
                t,
            )
        };
        // 2026-07-01 and 2026-01-01, 12:00 UTC.
        let (july, january) = (1_782_907_200, 1_767_268_800);
        assert_eq!(read("UTC", july), Some(0));
        assert_eq!(read("America/Los_Angeles", july), Some(-7 * 3600));
        assert_eq!(read("America/Los_Angeles", january), Some(-8 * 3600));
        assert_eq!(read("Asia/Kolkata", july), Some(19_800));
        assert_eq!(read("Australia/Sydney", january), Some(11 * 3600));
    }
}
