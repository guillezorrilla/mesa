//! Match a cited paragraph across revisions of one imported item.
use std::collections::{HashMap, HashSet};

// A pair of sections can exchange values without introducing any new words.
fn swapped(was: &[&str], at: usize, now: &[&str]) -> bool {
    was.len() == now.len()
        && at > 0
        && was[at - 1] == now[at - 1]
        && was[at] != now[at]
        && was
            .iter()
            .enumerate()
            .any(|(i, p)| i > 0 && was[i - 1] == now[i - 1] && *p == now[at] && now[i] == was[at])
}

/// A unique paragraph may move. If identical text occurs twice, check the selected
/// occurrence against its neighbours instead of accepting the other occurrence.
pub(super) fn unchanged(was: &[&str], at: usize, now: &[&str]) -> bool {
    let text = was[at];
    if swapped(was, at, now) {
        return false;
    }
    if was == now {
        return true;
    }
    if was.iter().filter(|p| **p == text).count() == 1 {
        if !now.contains(&text) {
            return false;
        }
        // A matching phrase elsewhere cannot hide a replacement between surviving headings.
        let range = section(was, at, now, &remaining(was, now));
        return now[range.clone()].contains(&text)
            || !now[range]
                .iter()
                .any(|p| similarity(text, p) >= super::BODY);
    }
    let old = remaining(was, now);
    let range = section(was, at, now, &old);
    // A surviving copy with its own heading cannot cover a vanished section.
    if old[text] > 0
        && at > 0
        && !now.contains(&was[at - 1])
        && was[at - 1] != text
        && now[range.clone()].iter().enumerate().all(|(i, p)| {
            let index = range.start + i;
            *p != text || (index > 0 && was.windows(2).any(|pair| pair == &now[index - 1..=index]))
        })
    {
        return false;
    }
    if range.start != 0 || range.end != now.len() || range.len() == 1 {
        return now[range].contains(&text);
    }
    old[text] <= 0
}

/// Negative values identify text that now appears more often.
fn remaining<'a>(was: &[&'a str], now: &[&'a str]) -> HashMap<&'a str, isize> {
    let mut old = HashMap::new();
    for p in was {
        *old.entry(*p).or_insert(0isize) += 1;
    }
    for p in now {
        *old.entry(*p).or_default() -= 1;
    }
    old
}

fn section(
    was: &[&str],
    at: usize,
    now: &[&str],
    old: &HashMap<&str, isize>,
) -> std::ops::Range<usize> {
    let text = was[at];
    let mut start = 0;
    let mut end = now.len();
    let left = was[..at].iter().rev().take_while(|p| **p == text).count();
    let right = was[at + 1..].iter().take_while(|p| **p == text).count();
    for (before, anchor) in [
        (true, at.checked_sub(left + 1).and_then(|i| was.get(i))),
        (false, was.get(at + right + 1)),
    ] {
        let Some(anchor) = anchor else {
            continue;
        };
        if was.iter().filter(|p| *p == anchor).count() != 1 {
            continue;
        }
        let mut hits = now.iter().enumerate().filter(|(_, p)| *p == anchor);
        if let Some((i, _)) = hits.next()
            && hits.next().is_none()
        {
            if before {
                start = i + 1;
            } else if i >= start {
                end = i;
            }
        }
    }
    if start > 0
        && let Some(n) = now[start..end]
            .iter()
            .position(|p| *p != text && old[p] >= 0 && similarity(text, p) < super::BODY)
    {
        end = start + n;
    }
    // When the next heading changed too, a later section's copy is not the cited one.
    if left + right == 0
        && old[text] > 0
        && was[at + 1..].contains(&text)
        && let Some(i) = now[start..end]
            .iter()
            .position(|p| *p == text || (old[*p] < 0 && similarity(text, p) >= super::BODY))
    {
        return start + i..start + i + 1;
    }
    // Adjacent copies have no anchor between them. Align by position within the run.
    if left + right > 0 {
        let copies = now[start..end].iter().filter(|p| **p == text).count();
        if copies > left + right {
            return start..end;
        }
        let i = (start + left).min(end);
        return i..(i + 1).min(end);
    }
    start..end
}

// Short requirements can consist entirely of tokens omitted from normal search.
fn words(s: &str) -> HashSet<String> {
    let content = crate::vault::reading::search::content_words(s);
    if content.is_empty() {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect()
    } else {
        content.into_iter().collect()
    }
}

fn similarity(a: &str, b: &str) -> f64 {
    super::alike(&words(a), &words(b))
}

/// Never present a surviving neighbour as the replacement for a deleted paragraph.
pub(super) fn replacement(was: &[&str], at: usize, now: &[&str]) -> Option<usize> {
    let old = remaining(was, now);
    if swapped(was, at, now) {
        return Some(at + 1);
    }
    // A replacement can repeat wording that another section already used.
    let range = section(was, at, now, &old);
    if range.len() == 1 && old[was[at]] == 0 && similarity(was[at], now[range.start]) >= super::BODY
    {
        return Some(range.start + 1);
    }
    let candidates: Vec<_> = now
        .iter()
        .enumerate()
        .filter(|(i, p)| range.contains(i) && old[**p] < 0)
        .collect();
    if range.len() == 1 && candidates.len() == 1 && (range.start > 0 || range.end < now.len()) {
        return Some(range.start + 1);
    }
    let fallback = (was.len() == now.len()
        && candidates.iter().any(|(i, _)| *i == at)
        && (candidates.len() == 1 || was.contains(&now[at])))
    .then_some(at + 1);
    let old = words(was[at]);
    candidates
        .into_iter()
        .map(|(i, p)| (i + 1, super::alike(&old, &words(p))))
        .filter(|(_, score)| *score >= super::BODY)
        .max_by(|a, b| {
            a.1.total_cmp(&b.1)
                .then_with(|| b.0.abs_diff(at + 1).cmp(&a.0.abs_diff(at + 1)))
        })
        .map(|(n, _)| n)
        .or(fallback)
}
