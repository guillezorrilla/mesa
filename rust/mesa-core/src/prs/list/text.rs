//! The list as `mesa prs` prints it.

use serde_json::Value;

use crate::impact::report::counted;

/// The most of them that one line names.
const NAMED: usize = 10;

/// What is said of the pull requests of a project that did not read, by their numbers.
pub(crate) fn could_not_read(missing: &[Option<String>]) -> String {
    let mut numbers: Vec<&String> = missing.iter().flatten().collect();
    numbers.sort_by_key(|n| n.parse::<u64>().ok());
    let mut names: Vec<String> = numbers
        .iter()
        .take(NAMED)
        .map(|n| format!("#{n}"))
        .collect();
    match missing.len() - names.len() {
        0 => {}
        rest if names.is_empty() => names.push(counted(rest, "pull request")),
        rest => names.push(format!("{rest} more")),
    }
    let names = names.join(", ");
    format!("Could not read {names}. Mesa tries again at the next read.")
}

/// A row for each pull request, or `none`, then what each project that did not read needs.
pub(super) fn text(prs: &[Value], blocked: &[Value], problems: &[Value], none: &str) -> String {
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let cells: Vec<Vec<String>> = prs
        .iter()
        .map(|p| {
            let since = &p["since"];
            let n = |k: &str| since[k].as_u64().unwrap_or_default();
            let mut evidence = if p["bucket"] == "updated" {
                let commits = counted(n("commits") as usize, "commit");
                let replies = if n("replies") == 1 {
                    "reply"
                } else {
                    "replies"
                };
                format!(
                    "{commits}, {} {replies}, {}/{} resolved",
                    n("replies"),
                    n("resolved"),
                    n("threads")
                )
            } else {
                String::new()
            };
            let sessions = crate::prs::sessions::words(p);
            if !sessions.is_empty() {
                let gap = if evidence.is_empty() { "" } else { "; " };
                evidence.push_str(&format!("{gap}session {sessions}"));
            }
            vec![
                s(p, "project"),
                format!("#{}", p["number"]),
                crate::prs::queue::words(p),
                s(p, "author"),
                evidence,
                s(p, "title"),
            ]
        })
        .collect();
    let refs: Vec<Vec<&str>> = cells
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let mut lines = crate::cli::columns::columns(&refs);
    if lines.is_empty() {
        lines.push(none.to_owned());
    }
    for b in blocked {
        let next = b["next"]
            .as_str()
            .map(|n| format!("; run {n}"))
            .unwrap_or_default();
        lines.push(format!(
            "{}: {} {}{next}",
            s(b, "project"),
            s(b, "cli"),
            s(b, "state")
        ));
    }
    for p in problems {
        lines.push(format!("{}: {}", s(p, "project"), s(p, "reason")));
    }
    lines.join("\n")
}
