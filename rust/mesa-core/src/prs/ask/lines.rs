//! The lines a question is about and the code around them, quoted with their numbers.

use serde_json::Value;

use crate::git::patch_files::{diff_lines, patch_hunks, side_lines};

type Lines = std::ops::RangeInclusive<usize>;

/// Lines with their numbers.
pub(super) type Rows = Vec<(usize, String)>;

/// `rows` as they are quoted: each after its number, with `...` where some between are left out.
pub(super) fn written(rows: &Rows) -> String {
    let mut said = String::new();
    let mut next = rows.first().map_or(0, |(n, _)| *n);
    for (n, line) in rows {
        if *n != next {
            said.push_str("...\n");
        }
        said.push_str(&format!("{n} {line}\n"));
        next = n + 1;
    }
    said
}

/// The text of `rows` alone.
pub(super) fn plain(rows: &Rows) -> String {
    let lines: Vec<&str> = rows.iter().map(|(_, line)| line.as_str()).collect();
    lines.join("\n")
}

/// `lines` of `text`.
pub(super) fn numbered(text: &str, lines: &Lines) -> Rows {
    let all = text.lines().enumerate().map(|(i, line)| (i + 1, line));
    all.filter(|(n, _)| lines.contains(n))
        .map(|(n, line)| (n, line.to_owned()))
        .collect()
}

/// `lines` of the old version, which only the changes of its file show.
pub(super) fn of_old(changes: &[String], lines: &Lines) -> Rows {
    let old = diff_lines(changes).0.into_iter().filter_map(|row| {
        let n = row["old"].as_u64()? as usize;
        let text = row["text"].as_str()?;
        lines.contains(&n).then(|| (n, text.to_owned()))
    });
    old.collect()
}

/// The most lines of an enclosing block, and how many are quoted on each side at least.
const BLOCK: usize = 160;
const AROUND: usize = 20;

/// The most lines a file starts with that say what it imports.
const IMPORTS: usize = 40;

/// The whole block that holds `lines` of `text`, as its indentation says, with what that block is in
/// and what the file imports.
pub(super) fn enclosing(text: &str, lines: &Lines) -> Rows {
    let rows: Vec<&str> = text.lines().collect();
    let Some(end) = rows.len().checked_sub(1) else {
        return Vec::new();
    };
    let (first, last) = (
        lines.start().saturating_sub(1).min(end),
        (lines.end() - 1).min(end),
    );
    let (start, stop) = block(&rows, first, last, BLOCK);
    let start = start.min(first.saturating_sub(AROUND));
    let stop = stop.max((last + AROUND).min(end));
    let imports = [
        "use ", "import ", "from ", "#include", "require", "package ",
    ];
    let mut kept: Vec<usize> = (0..start)
        .filter(|i| imports.iter().any(|word| rows[*i].starts_with(word)))
        .take(IMPORTS)
        .collect();
    let mut level = (start..=stop).filter_map(|i| indent(rows[i])).min();
    for i in (0..start).rev() {
        if let (Some(own), Some(inner)) = (indent(rows[i]), level)
            && own < inner
        {
            kept.push(i);
            level = Some(own);
        }
    }
    kept.sort_unstable();
    kept.dedup();
    kept.extend(start..=stop);
    kept.into_iter()
        .map(|i| (i + 1, rows[i].to_owned()))
        .collect()
}

/// How far `row` is indented; none for a blank one.
fn indent(row: &str) -> Option<usize> {
    let words = row.trim_start();
    (!words.is_empty()).then(|| row.len() - words.len())
}

/// Whether `row` only ends or carries on what an earlier row began.
fn closes(row: &str) -> bool {
    row.trim_start().starts_with(['}', ')', ']']) || row.trim() == "end"
}

/// Whether `row` is a brace alone.
fn opens(row: &str) -> bool {
    row.trim() == "{"
}

/// Whether `row`, over a brace at `level`, is what the brace belongs to.
fn heads(row: &str, level: usize) -> bool {
    indent(row) == Some(level) && !closes(row) && !row.trim_end().ends_with([',', ';', '{'])
}

/// `first..=last` of `rows` (from 0) grown to the biggest block around them of at most `most` rows.
pub(super) fn block(
    rows: &[&str],
    mut first: usize,
    mut last: usize,
    most: usize,
) -> (usize, usize) {
    // Where the block whose head is at `level` ends, looking from `from`.
    let ends = |mut from: usize, level: usize| loop {
        let next = (from..rows.len()).find(|i| indent(rows[*i]).is_some_and(|n| n <= level));
        match next {
            // `) {` and `} else {` go on, as does a head whose brace is below it.
            Some(i)
                if opens(rows[i])
                    || closes(rows[i]) && rows[i].trim_end().ends_with(['{', '(', '[']) =>
            {
                from = i + 1;
            }
            Some(i) if closes(rows[i]) => break i,
            Some(i) => break i - 1,
            None => break rows.len() - 1,
        }
    };
    // A head asked about has its body.
    if let Some(level) = indent(rows[last])
        && let Some(body) = (last + 1..rows.len()).find(|i| indent(rows[*i]).is_some())
        && (indent(rows[body]) > Some(level) || opens(rows[body]))
    {
        let end = ends(body, level);
        if end - first < most {
            last = end;
        }
    }
    while let Some(inner) = (first..=last).filter_map(|i| indent(rows[i])).min() {
        let Some(mut head) = (0..first)
            .rev()
            .find(|i| indent(rows[*i]).is_some_and(|n| n < inner))
        else {
            break;
        };
        let level = indent(rows[head]).unwrap_or_default();
        // `) {` and `} else {` carry on a row above at the same level.
        while closes(rows[head]) {
            let Some(above) = (0..head)
                .rev()
                .find(|i| indent(rows[*i]).is_some_and(|n| n <= level))
            else {
                break;
            };
            head = above;
        }
        // A brace on a line of its own is under its head.
        let above = (0..head).rev().find(|i| indent(rows[*i]).is_some());
        if let Some(above) = above.filter(|i| opens(rows[head]) && heads(rows[*i], level)) {
            head = above;
        }
        let end = ends(last + 1, level).max(last);
        if end - head >= most {
            break;
        }
        (first, last) = (head, end);
    }
    (first, last)
}

/// The most characters of the hunks quoted that are not the ones asked about.
const HUNKS: usize = 12_000;

/// The changes of one file, those at `lines` first, then as many of the others as fit.
pub(crate) fn hunks(changes: &[String], lines: &Lines, old: bool) -> String {
    let (header, hunks) = patch_hunks(changes);
    let side = if old { "old" } else { "new" };
    let (asked, rest): (Vec<_>, Vec<_>) = hunks.into_iter().partition(|hunk| {
        let mut has = side_lines(hunk, side).into_iter();
        has.any(|n| lines.contains(&(n as usize)))
    });
    let mut said = vec![header.join("\n")];
    said.extend(asked.iter().map(|hunk| hunk.join("\n")));
    let (mut left, mut out) = (HUNKS, 0);
    for hunk in rest {
        let text = hunk.join("\n");
        match left.checked_sub(text.len()) {
            Some(room) => {
                left = room;
                said.push(text);
            }
            None => out += 1,
        }
    }
    if out > 0 {
        said.push(format!(
            "({out} more changed parts of this file are left out)"
        ));
    }
    said.join("\n")
}

pub(crate) fn overlaps(thread: &Value, lines: &Lines) -> bool {
    let Some(last) = thread["line"].as_u64() else {
        return false;
    };
    let first = thread["from"].as_u64().unwrap_or(last);
    first as usize <= *lines.end() && last as usize >= *lines.start()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_whole_with_what_it_is_in() {
        let body: String = (0..30).map(|n| format!("        step({n});\n")).collect();
        let text = format!(
            "use tide::Bell;\n\nimpl Harbor {{\n    fn ring(\n        &self,\n    ) {{\n{body}    }}\n\n    fn rest() {{}}\n}}\n{}",
            "// far\n".repeat(200)
        );
        let rows: Vec<&str> = text.lines().collect();
        // From `fn ring(` to its closing brace, asked in its body or at its name.
        assert_eq!(block(&rows, 20, 20, 36), (3, 36));
        assert_eq!(block(&rows, 3, 3, 36), (3, 36));
        assert_eq!(block(&rows, 20, 20, BLOCK), (2, 39));
        let said = written(&enclosing(&text, &(21..=21)));
        assert!(said.starts_with("1 use tide::Bell;\n"), "{said}");
        assert!(
            said.contains("\n40 }\n") && !said.contains("\n70 "),
            "{said}"
        );
        assert!(enclosing("", &(1..=1)).is_empty());
    }

    #[test]
    fn a_brace_on_its_own_line_is_its_heads() {
        let text = "class Harbor\n{\n    int a;\n\n    void Ring()\n    {\n        A();\n        B();\n    }\n\n    void Rest()\n    {\n    }\n}\n";
        let rows: Vec<&str> = text.lines().collect();
        assert_eq!(block(&rows, 6, 6, 6), (4, 8));
        assert_eq!(block(&rows, 4, 4, 6), (4, 8));
        assert_eq!(block(&rows, 6, 6, BLOCK), (0, 13));
    }

    #[test]
    fn the_changes_asked_about_are_never_cut() {
        let far = format!("+{}", "x".repeat(HUNKS));
        let patch = [
            "diff --git a/x b/x",
            "@@ -1,1 +1,2 @@",
            " a",
            &far,
            "@@ -90,1 +91,1 @@",
            "-b",
            "+c",
        ];
        let patch = patch.map(str::to_owned);
        let said = hunks(&patch, &(91..=91), false);
        assert!(
            said.contains("@@ -90,1 +91,1 @@\n-b\n+c\n(1 more"),
            "{said}"
        );
        assert!(hunks(&patch, &(1..=1), false).contains(&far));
        assert!(hunks(&patch, &(90..=90), true).contains("-b"));
    }

    #[test]
    fn lines_are_quoted_with_their_numbers() {
        assert_eq!(written(&numbered("a\nb\nc\nd", &(2..=3))), "2 b\n3 c\n");
        assert!(numbered("a", &(4..=4)).is_empty());
        let apart = vec![(2, "b".to_owned()), (9, "i".to_owned())];
        assert_eq!(written(&apart), "2 b\n...\n9 i\n");
        assert_eq!(plain(&apart), "b\ni");
        let patch = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n a\n-b\n+B";
        let patch: Vec<String> = patch.lines().map(str::to_owned).collect();
        assert_eq!(written(&of_old(&patch, &(2..=2))), "2 b\n");
    }
}
