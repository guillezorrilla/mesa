//! How long a time is, in words.

/// `2h 10m`, `3d 4h`, `5m`: how long `secs` is, to the minute.
pub fn in_words(secs: i64) -> String {
    let (d, h, m) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m}m"),
        _ => format!("{d}d {h}h"),
    }
}

#[cfg(test)]
mod tests {
    use super::in_words;

    #[test]
    fn a_time_has_its_two_largest_units() {
        let said = [59, 7800, 3 * 86_400 + 4 * 3600 + 59].map(in_words);
        assert_eq!(said, ["0m", "2h 10m", "3d 4h"]);
    }
}
