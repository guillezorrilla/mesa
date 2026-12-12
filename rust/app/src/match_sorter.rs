//! match-sorter 8.3's ranking as core's search/search.ts calls it (`ranked`): string keys, ties
//! kept in input order. Only for text of ASCII and the middle dot of every hit's detail
//! (`comparable`), which its remove-accents and toLowerCase change only as ASCII is changed; it
//! counts in UTF-16 units, as JavaScript strings do. The caller sends any other text to the original.

/// `rankings.CONTAINS`.
pub const CONTAINS: f64 = 3.0;
/// `rankings.MATCHES`, matchSorter's default threshold.
pub const MATCHES: f64 = 1.0;

/// Whether `text` is ranked here: ASCII, and `·`, which removeAccents and toLowerCase keep.
pub fn comparable(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii() || c == '\u{b7}')
}

/// `matchSorter(items, query, {keys, threshold, baseSort: by index})`, each item given as its
/// keys' values in key order, every text `comparable`: the indexes of those whose best value
/// ranks at least `threshold`, best rank first, then the earlier key, then the earlier item.
pub fn sorted(items: &[Vec<&str>], query: &str, threshold: f64) -> Vec<usize> {
    let query: Vec<u16> = query.encode_utf16().collect();
    // getHighestRanking: the first value of the highest rank, and its place among the values.
    let mut ranked: Vec<(f64, usize, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(index, values)| {
            let (mut rank, mut key) = (0.0, usize::MAX);
            for (i, value) in values.iter().enumerate() {
                let r = ranking(&value.encode_utf16().collect::<Vec<u16>>(), &query);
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
    let lower = |s: &[u16]| -> Vec<u16> {
        s.iter()
            .map(|&u| if (65..=90).contains(&u) { u + 32 } else { u })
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
        let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        ranking(&units(value), &units(query))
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
        assert!(comparable("my-app · /code") && !comparable("Café"));
    }
}
