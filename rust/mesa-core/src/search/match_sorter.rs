//! match-sorter 8.3's ranking as core's search/search.ts calls it (`ranked`): string keys, ties
//! kept in input order. Every text goes through removeAccents (search/remove_accents.rs), then
//! toLowerCase, counted in UTF-16 units as JavaScript strings are.

use crate::search::remove_accents::remove_accents;

/// `rankings.CONTAINS`.
pub const CONTAINS: f64 = 3.0;
/// `rankings.MATCHES`, matchSorter's default threshold.
pub const MATCHES: f64 = 1.0;

/// `matchSorter(items, query, {keys, threshold, baseSort: by index})`, each item given as its
/// keys' values in key order: the indexes of those whose best value
/// ranks at least `threshold`, best rank first, then the earlier key, then the earlier item.
pub fn sorted(items: &[Vec<&str>], query: &str, threshold: f64) -> Vec<usize> {
    let query = remove_accents(query);
    // getHighestRanking: the first value of the highest rank, and its place among the values.
    let mut ranked: Vec<(f64, usize, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(index, values)| {
            let (mut rank, mut key) = (0.0, usize::MAX);
            for (i, value) in values.iter().enumerate() {
                let r = ranking(&remove_accents(value), &query);
                if r > rank {
                    (rank, key) = (r, i);
                }
            }
            (rank >= threshold).then_some((rank, key, index))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    ranked.into_iter().map(|(_, _, index)| index).collect()
}

/// Where `query` occurs in `value` from `from` on, as `indexOf` finds it.
fn index_of(value: &[u16], query: &[u16], from: usize) -> Option<usize> {
    (from..=value.len().checked_sub(query.len())?).find(|&i| value[i..].starts_with(query))
}

/// `getMatchRanking`: how well `query` matches `value`, from 7 (the same) down to 0 (none).
fn ranking(value: &[u16], query: &[u16]) -> f64 {
    if query.len() > value.len() {
        return 0.0;
    }
    if value == query {
        return 7.0;
    }
    // toLowerCase; the units came from a &str through BMP-only replacements, so they decode.
    let lower = |s: &[u16]| -> Vec<u16> {
        String::from_utf16_lossy(s)
            .to_lowercase()
            .encode_utf16()
            .collect()
    };
    let (value, query) = (lower(value), lower(query));
    let first = index_of(&value, &query, 0);
    if first == Some(0) {
        return if value.len() == query.len() { 6.0 } else { 5.0 };
    }
    // Word starts with: any match, overlapping ones too, right after a space.
    let mut next = first;
    while let Some(at) = next {
        if at > 0 && value[at - 1] == u16::from(b' ') {
            return 4.0;
        }
        next = index_of(&value, &query, at + 1);
    }
    if first.is_some() {
        return CONTAINS;
    }
    if query.len() == 1 {
        return 0.0;
    }
    if index_of(&acronym(&value), &query, 0).is_some() {
        return 2.0;
    }
    closeness(&value, &query)
}

/// `getAcronym`: the first unit of each run after a space or a hyphen.
fn acronym(value: &[u16]) -> Vec<u16> {
    let delimiter = |c: u16| c == u16::from(b' ') || c == u16::from(b'-');
    let mut prev = u16::from(b' ');
    let mut out = Vec::new();
    for &c in value {
        if delimiter(prev) && !delimiter(c) {
            out.push(c);
        }
        prev = c;
    }
    out
}

/// `getClosenessRanking`: every unit of `query` in order in `value`, scored between 1 and 2
/// by how close together; 0 when one is missing.
fn closeness(value: &[u16], query: &[u16]) -> f64 {
    let find = |c: u16, from: usize| (from..value.len()).find(|&j| value[j] == c).map(|j| j + 1);
    let Some(first) = find(query[0], 0) else {
        return 0.0;
    };
    let mut at = first;
    for &c in &query[1..] {
        match find(c, at) {
            Some(next) => at = next,
            None => return 0.0,
        }
    }
    // Every unit matched in order, so its in-order share is 1.
    MATCHES + 1.0 / (at - first) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(value: &str, query: &str) -> f64 {
        ranking(&remove_accents(value), &remove_accents(query))
    }

    #[test]
    fn ranks_as_match_sorter() {
        assert_eq!(rank("Sessions", "Sessions"), 7.0);
        assert_eq!(rank("Sessions", "sessions"), 6.0);
        assert_eq!(rank("Sessions", "ses"), 5.0);
        assert_eq!(rank("Open Grid View", "grid"), 4.0);
        assert_eq!(rank("Doctor", "oct"), 3.0);
        assert_eq!(rank("Doctor", "x"), 0.0);
        assert_eq!(rank("open-grid view", "ogv"), 2.0);
        assert_eq!(rank("Doctor", "dtr"), 1.0 + 1.0 / 5.0);
        assert_eq!(rank("a·b", "·b"), 3.0);
        assert_eq!(
            sorted(&[vec!["b"], vec!["ab"], vec!["b"]], "b", MATCHES),
            [0, 2, 1]
        );
        assert_eq!(rank("Caf\u{e9}", "cafe"), 6.0);
        assert_eq!(rank("\u{130}stanbul", "i"), 5.0);
    }
}
