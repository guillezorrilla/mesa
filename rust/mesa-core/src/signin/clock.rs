//! The time a sign-in's grace is counted by: the Mac's clock, which a person can set, and one they
//! cannot that runs from the start of the Mac and through sleep.

/// Now, in milliseconds.
#[derive(Clone)]
pub struct Now {
    /// Since 1970.
    pub wall: i64,
    /// Since this Mac started.
    pub up: i64,
    /// Which start of the Mac `up` counts from; empty when the Mac does not say.
    pub boot: String,
}

/// How far two clocks may be apart.
pub const SKEW: i64 = 5 * 60 * 1000;

pub fn now() -> Now {
    Now {
        wall: crate::shared::state::now_ms(),
        up: up(),
        boot: boot().unwrap_or_default(),
    }
}

/// CLOCK_MONOTONIC_RAW counts the hours a Mac sleeps, which CLOCK_UPTIME_RAW leaves out.
#[cfg(target_os = "macos")]
const RUNNING: libc::clockid_t = libc::CLOCK_MONOTONIC_RAW;
#[cfg(not(target_os = "macos"))]
const RUNNING: libc::clockid_t = libc::CLOCK_BOOTTIME;

fn up() -> i64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a timespec this function owns.
    unsafe { libc::clock_gettime(RUNNING, &mut time) };
    time.tv_sec * 1000 + time.tv_nsec / 1_000_000
}

#[cfg(target_os = "macos")]
fn boot() -> Option<String> {
    let mut text = [0u8; 64];
    let mut length = text.len();
    // SAFETY: the name ends in NUL, and `length` is the room there is in `text`.
    let failed = unsafe {
        libc::sysctlbyname(
            c"kern.bootsessionuuid".as_ptr(),
            text.as_mut_ptr().cast(),
            &mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    let text = std::str::from_utf8(text.get(..length)?).ok()?;
    (failed == 0).then(|| text.trim_end_matches('\0').to_owned())
}

#[cfg(not(target_os = "macos"))]
fn boot() -> Option<String> {
    let text = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    Some(text.trim().to_owned())
}

/// The `Date` header of an answer, in milliseconds since 1970: `Tue, 22 Dec 2026 10:00:00 GMT`.
pub fn of_header(text: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let words: Vec<&str> = text.split(' ').collect();
    let [_, day, month, year, time, "GMT"] = words[..] else {
        return None;
    };
    let month = MONTHS.iter().position(|m| *m == month)? + 1;
    crate::shared::formats::schema::iso_ms(&format!("{year}-{month:02}-{day}T{time}.000Z"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_mac_says_which_start_it_is_and_counts_on() {
        let first = now();
        assert!(first.boot.len() >= 32, "{:?}", first.boot);
        std::thread::sleep(std::time::Duration::from_millis(20));
        let then = now();
        assert_eq!(then.boot, first.boot);
        assert!((20..5000).contains(&(then.up - first.up)));
    }

    #[test]
    fn a_date_header_is_read() {
        let read = |text: &str| of_header(text).map(crate::shared::state::iso);
        let good = read("Tue, 22 Dec 2026 10:00:05 GMT");
        assert_eq!(good.as_deref(), Some("2026-12-22T10:00:05.000Z"));
        for wrong in [
            "",
            "Tue, 22 Dec 2026 10:00:05",
            "Tue, 22 Dez 2026 10:00:05 GMT",
        ] {
            assert_eq!(read(wrong), None);
        }
    }
}
