//! Git text recipes (git/recipes.ts): a recipe with each `{name}` filled (`fillRecipe`), a patch
//! cut fairly by file to PATCH_LIMIT_BYTES (`cutPatch`), each value fenced as data (`dataFence`),
//! and an answer split into a title and a body (message.ts `splitTitle`).

use crate::shared::formats::schema::{is_js_space, js_trim};

/// PATCH_LIMIT_BYTES: how much of a patch a recipe is given.
const LIMIT: usize = 60_000;

/// `fillRecipe`: each `{name}` (`\w+`) that `values` holds, filled; an unknown one stays.
pub fn fill(recipe: &str, values: &[(&str, String)]) -> String {
    let mut out = String::new();
    let mut rest = recipe;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let word = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = &after[..word];
        let known = values.iter().find(|(k, _)| *k == name);
        match known {
            Some((_, value)) if word > 0 && after[word..].starts_with('}') => {
                out.push_str(value);
                rest = &after[word + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `dataFence(kind, text)`: `text` in a fence longer than any backtick run inside it.
pub fn data_fence(kind: &str, text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat((longest + 1).max(3));
    let body = if text.is_empty() || text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    };
    format!("{fence}{kind}\n{body}{fence}")
}

/// Where a JS multiline `^` matches: the start, and after each line terminator.
fn line_starts(text: &str) -> impl Iterator<Item = usize> + '_ {
    std::iter::once(0).chain(
        text.char_indices()
            .filter(|(_, c)| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
            .map(|(i, c)| i + c.len_utf8()),
    )
}

/// `headLines`: up to `limit` bytes of `text`, ending at a line end.
fn head_lines(text: &str, limit: usize) -> &str {
    let b = &text.as_bytes()[..limit.min(text.len())];
    b.iter()
        .rposition(|c| *c == b'\n')
        .map_or("", |i| &text[..=i])
}

/// `fairShares`: each size a fair part of `budget` (max-min), never under its floor.
fn fair_shares(sizes: &[usize], floors: &[usize], budget: usize) -> Vec<i64> {
    let mut shares: Vec<i64> = floors.iter().map(|f| *f as i64).collect();
    let mut open: Vec<usize> = (0..sizes.len()).collect();
    loop {
        let closed: i64 = (0..shares.len())
            .filter(|i| !open.contains(i))
            .map(|i| shares[i])
            .sum();
        let mut left = budget as i64 - closed;
        let mut order = open.clone();
        order.sort_by_key(|i| sizes[*i]);
        for (n, i) in order.iter().enumerate() {
            let share = (left as f64 / (order.len() - n) as f64).floor() as i64;
            shares[*i] = (sizes[*i] as i64).min(share);
            left -= shares[*i];
        }
        let under: Vec<usize> = open
            .iter()
            .copied()
            .filter(|i| shares[*i] < floors[*i] as i64)
            .collect();
        if under.is_empty() {
            return shares;
        }
        for i in &under {
            shares[*i] = floors[*i] as i64;
        }
        open.retain(|i| !under.contains(i));
    }
}

/// `cutPatch`: `patch` within LIMIT bytes, split fairly by file (each `diff --git` block).
pub fn cut(patch: &str) -> String {
    if patch.len() <= LIMIT {
        return patch.to_owned();
    }
    let starts: Vec<usize> = line_starts(patch)
        .filter(|&i| i > 0 && i < patch.len() && patch[i..].starts_with("diff --git "))
        .collect();
    let bounds: Vec<usize> = std::iter::once(0)
        .chain(starts)
        .chain([patch.len()])
        .collect();
    let files: Vec<(&str, &str)> = bounds
        .windows(2)
        .map(|w| {
            let file = &patch[w[0]..w[1]];
            match line_starts(file).find(|&i| file[i..].starts_with("@@")) {
                Some(h) => (&file[..h], &file[h..]),
                None => (file, ""),
            }
        })
        .collect();
    let cut = |body: &str, kept: &str| {
        if kept == body {
            kept.to_owned()
        } else {
            format!(
                "{kept}[Mesa cut this file here: {} more bytes of it are not shown]\n",
                body.len() - kept.len()
            )
        }
    };
    let headers: usize = files.iter().map(|f| f.0.len()).sum();
    if headers > LIMIT {
        let mut used = 0;
        let kept: Vec<&(&str, &str)> = files
            .iter()
            .filter(|f| {
                used += f.0.len();
                used <= LIMIT
            })
            .collect();
        let out: String = kept
            .iter()
            .map(|f| format!("{}{}", f.0, cut(f.1, "")))
            .collect();
        return format!(
            "{out}[Mesa left out {} more files: the patch is over its {LIMIT}-byte limit]\n",
            files.len() - kept.len()
        );
    }
    let sizes: Vec<usize> = files.iter().map(|f| f.0.len() + f.1.len()).collect();
    let floors: Vec<usize> = files.iter().map(|f| f.0.len()).collect();
    let shares = fair_shares(&sizes, &floors, LIMIT);
    files
        .iter()
        .zip(shares)
        .map(|((header, body), share)| {
            let room = (share - header.len() as i64).max(0) as usize;
            format!("{header}{}", cut(body, head_lines(body, room)))
        })
        .collect()
}

/// An answer without the code fence an agent may open on its first line, around the title or the
/// whole text; a block inside that names its language keeps its own fences.
pub fn unfenced(text: &str) -> String {
    use crate::sessions::native::responses::{closes_fence, opens_fence};
    let text = js_trim(text).replace("\r\n", "\n");
    let mut lines: Vec<&str> = text.split('\n').collect();
    let Some((marker, _)) = opens_fence(lines[0]) else {
        return text;
    };
    let mut inner: Option<String> = None;
    let close = lines.iter().skip(1).position(|line| match &inner {
        Some(open) => {
            if closes_fence(line, open) {
                inner = None;
            }
            false
        }
        None if closes_fence(line, &marker) => true,
        None => {
            inner = opens_fence(line).map(|(open, _)| open);
            false
        }
    });
    if let Some(at) = close {
        lines.remove(at + 1);
    }
    js_trim(&lines[1..].join("\n")).to_owned()
}

/// `splitTitle`: the first line, without a heading's `# ` or a `Title:`, and the rest; a
/// `Title:` alone on its line takes the next line.
pub fn split_title(text: &str) -> (String, String) {
    let text = js_trim(text).replace("\r\n", "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let heading = |l: &str| -> Option<usize> {
        let hashes = l.len() - l.trim_start_matches('#').len();
        let spaced = l[hashes..].len() - l[hashes..].trim_start_matches(is_js_space).len();
        (hashes > 0 && spaced > 0).then_some(hashes + spaced)
    };
    let title_label = |l: &str| -> Option<usize> {
        let head = l.get(..6).filter(|h| h.eq_ignore_ascii_case("title:"))?;
        let rest = &l[head.len()..];
        Some(6 + rest.len() - rest.trim_start_matches(is_js_space).len())
    };
    let first = lines[0];
    let after = &first[heading(first).unwrap_or(0)..];
    let label = title_label(after).is_some_and(|n| n == after.len()) as usize;
    let first = lines.get(label).copied().unwrap_or("");
    let first = &first[heading(first).unwrap_or(0)..];
    let first = &first[title_label(first).unwrap_or(0)..];
    let body = lines.get(label + 1..).unwrap_or(&[]).join("\n");
    (js_trim(first).to_owned(), js_trim(&body).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipes_fill_fence_and_split() {
        let v = [("a", "X".to_owned())];
        assert_eq!(fill("{{a}} {b} {a", &v), "{X} {b} {a");
        assert_eq!(data_fence("text", "x ```` y"), "`````text\nx ```` y\n`````");
        assert_eq!(data_fence("diff", ""), "```diff\n```");
        let s = |t: &str| split_title(t);
        assert_eq!(
            s("# Title:\nFix it\n\nbody\n"),
            ("Fix it".into(), "body".into())
        );
        assert_eq!(s("## Add x\r\nmore"), ("Add x".into(), "more".into()));
        assert_eq!(s("title: Do y"), ("Do y".into(), String::new()));
    }

    #[test]
    fn a_fence_around_the_answer_comes_off() {
        for (answer, text) in [
            ("```text\nAdd x\n```\n\nbody", "Add x\n\nbody"),
            ("```\r\nAdd x\r\n\r\nbody\r\n```", "Add x\n\nbody"),
            (
                "```\nAdd x\n\n```ts\na()\n```\nend\n```",
                "Add x\n\n```ts\na()\n```\nend",
            ),
            ("```\nAdd x\n```\n\n```\na()\n```", "Add x\n\n```\na()\n```"),
            ("```text\nAdd x", "Add x"),
            ("Add x\n\n```\na()\n```", "Add x\n\n```\na()\n```"),
        ] {
            assert_eq!(unfenced(answer), text);
        }
    }

    #[test]
    fn patches_are_cut_fairly() {
        let big = format!("diff --git a/a b/a\n@@ -1 +1 @@\n{}", "+x\n".repeat(40_000));
        let small = "diff --git a/b b/b\n@@ -1 +1 @@\n+y\n";
        let out = cut(&format!("{big}{small}"));
        assert!(out.ends_with(small));
        assert!(out.contains("[Mesa cut this file here: "));
        assert!(out.len() < LIMIT + 200);
    }
}
