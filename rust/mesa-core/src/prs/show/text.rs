//! A pull request as `mesa prs show` and `prs drafts` print it.

use serde_json::Value;

use crate::prs::drafts::place::place;
use crate::prs::show::my_threads;

/// The CLI's text: where it stands, the facts, my threads, my drafts, its files.
pub(crate) fn text(d: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let n = |v: &Value| {
        v.as_f64()
            .map(crate::shared::formats::js_json::number_text)
            .unwrap_or_default()
    };
    // A count the provider did not give is no zero.
    let counts = |v: &Value| {
        [("+", "additions"), ("-", "deletions")].map(|(sign, key)| match &v[key] {
            Value::Null => String::new(),
            count => format!("{sign}{}", n(count)),
        })
    };
    let size = match counts(d).join(" ") {
        none if none.trim().is_empty() => String::new(),
        size => format!(" \u{b7} {size}"),
    };
    let drafts = d["drafts"].as_array().cloned().unwrap_or_default();
    let status = if !drafts.is_empty() {
        let count = crate::impact::report::counted(drafts.len(), "pending draft");
        format!("{count}: mesa prs finish sends yours")
    } else {
        match d["bucket"].as_str().unwrap_or_default() {
            _ if d["reviewed"]["moved"] == true => "Updated since your review",
            "done" => "Done",
            "need" => "Needs your review",
            "updated" => "Updated since your review",
            "waiting" => "Waiting on the author",
            _ => "Not for you",
        }
        .to_owned()
    };
    let checks = d["checks"].as_str().unwrap_or("none");
    let mut lines = vec![
        format!("#{} {}", n(&d["number"]), s(&d["title"])),
        status,
        format!(
            "{} \u{b7} {} -> {}{size} \u{b7} checks {checks}",
            s(&d["author"]),
            s(&d["branch"]),
            s(&d["base"])
        ),
        s(&d["url"]),
    ];
    let sessions = crate::prs::sessions::words(d);
    if !sessions.is_empty() {
        lines.push(format!("Session: {sessions}"));
    }
    lines.extend([String::new(), "Your threads:".into()]);
    let threads: Vec<&Value> = my_threads(d).collect();
    if threads.is_empty() {
        lines.push("  none".into());
    }
    for t in threads {
        let state = if t["resolved"] == true {
            "resolved"
        } else {
            "open"
        };
        let mut line = format!("  {state}  {}  {}", place(t), first(&t["body"]));
        if t["lastReply"].is_object() {
            let r = &t["lastReply"];
            line.push_str(&format!("\n    {}: {}", s(&r["author"]), first(&r["body"])));
        }
        lines.push(line);
    }
    lines.extend([String::new(), "Pending drafts:".into()]);
    lines.extend(draft_lines(&d["drafts"]).iter().map(|l| format!("  {l}")));
    if d["heldBack"]
        .as_array()
        .is_some_and(|held| !held.is_empty())
    {
        lines.extend([String::new(), "Findings held back, only in Mesa:".into()]);
        lines.extend(draft_lines(&d["heldBack"]).iter().map(|l| format!("  {l}")));
    }
    lines.extend([String::new(), "Files:".into()]);
    let files: Vec<Vec<String>> = d["files"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let [added, deleted] = counts(f);
            vec![added, deleted, s(&f["path"])]
        })
        .collect();
    lines.extend(indented(&files));
    lines.join("\n")
}

/// `columns(rows, '  ')`.
fn indented(rows: &[Vec<String>]) -> Vec<String> {
    let cells: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    crate::cli::columns::columns(&cells)
        .into_iter()
        .map(|l| format!("  {l}").trim_end().to_owned())
        .collect()
}

/// A body's first line.
fn first(body: &Value) -> String {
    body.as_str()
        .unwrap_or_default()
        .split('\n')
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// `draftLines`: each draft's id, place and first line, or that there are none.
pub(crate) fn draft_lines(drafts: &Value) -> Vec<String> {
    let drafts = drafts.as_array().cloned().unwrap_or_default();
    if drafts.is_empty() {
        return vec!["No pending drafts.".into()];
    }
    let rows: Vec<Vec<String>> = drafts
        .iter()
        .map(|d| {
            vec![
                d["id"].as_str().unwrap_or_default().to_owned(),
                place(d),
                match d.get("finding") {
                    Some(f) => match f["score"].as_i64() {
                        Some(score) => format!("[finding, {score}] {}", first(&d["body"])),
                        None => format!("[finding] {}", first(&d["body"])),
                    },
                    None => first(&d["body"]),
                },
            ]
        })
        .collect();
    let cells: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    crate::cli::columns::columns(&cells)
}
