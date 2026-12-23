//! `mesa worktrees preview --action remove --stale` and its apply: a project's finished worktrees
//! (worktrees/cleanup/scan.rs) removed under one token, each as worktrees/cleanup/removal.rs removes it, stopping at
//! the first that changed or failed.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};
use crate::impact::report::counted;
use crate::shared::formats::js_json::number;
use crate::worktrees::cleanup::progress::Progress;
use crate::worktrees::cleanup::removal::{Item, items, remove_still, still};
use crate::worktrees::cleanup::scan::{Rule, scan};
use crate::worktrees::cleanup::stale::{idle_days, text};
use crate::worktrees::sizes::{format_bytes, total_bytes};

/// The batch's token: every item, so the apply knows what was shown and which one changed since.
fn token_of(items: &[Item]) -> String {
    let items: Vec<[&str; 3]> = items
        .iter()
        .map(|item| [&*item.path, &*item.token, &*item.last_activity])
        .collect();
    crate::shared::formats::base64url::encode(json!(items).to_string().as_bytes())
}

fn items_of(token: &str) -> Option<Vec<Item>> {
    let text = String::from_utf8(crate::shared::formats::base64url::decode(token)?).ok()?;
    let items: Vec<[String; 3]> = serde_json::from_str(&text).ok()?;
    let item = |[path, token, last_activity]: [String; 3]| Item {
        path,
        token,
        last_activity,
    };
    Some(items.into_iter().map(item).collect())
}

pub(crate) fn preview(call: &Call) -> Result<ExitCode, ExitCode> {
    let project = call.arg("project");
    let rule = Rule {
        idle_days: idle_days(call)?,
        only: &call.values.values("only"),
        unattended: false,
    };
    let mut scan = scan(call, project, &rule, |_, _, _| {})?;
    let items = items(call, project, &mut scan);
    let left_out: Vec<Value> = scan
        .left_out
        .iter()
        .map(|(path, why)| json!({"path": path, "reason": why}))
        .collect();
    let data = json!({
        "action": "remove",
        "project": project,
        "token": token_of(&items),
        "rows": scan.rows,
        "totalBytes": number(total_bytes(&scan.rows)),
        "unknown": scan.unknown,
        "leftOut": left_out,
    });
    Ok(say_data(call.json, &data, &text(&scan)))
}

/// What a batch removed, and where it stopped.
pub(crate) struct Removed {
    /// Each gone worktree's `path`, `branch`, `sizeBytes`, and `branchKept` when its branch stayed.
    pub rows: Vec<Value>,
    /// The one that stopped it: `path`, `branch` and `message`.
    pub failed: Option<Value>,
    /// The ones after it, untouched.
    pub left: Vec<String>,
}

/// Every one of `items` removed in turn until one changed since its token or fails; `step` hears
/// the one being removed and the rows gone before it.
pub(crate) fn remove_all(
    call: &Call,
    project: &str,
    items: &[Item],
    step: impl Fn(&str, &[Value]),
) -> Removed {
    let mut done = Removed {
        rows: Vec::new(),
        failed: None,
        left: Vec::new(),
    };
    for (i, item) in items.iter().enumerate() {
        step(&item.path, &done.rows);
        match remove_one(call, project, item) {
            Ok(row) => done.rows.push(row),
            Err(message) => {
                done.failed = Some(json!({"path": item.path, "message": message}));
                done.left = items[i + 1..]
                    .iter()
                    .map(|item| item.path.clone())
                    .collect();
                break;
            }
        }
    }
    done
}

/// One finished worktree and its merged branch removed, its facts still those of its token.
fn remove_one(call: &Call, project: &str, item: &Item) -> Result<Value, String> {
    let (preview, root) = still(call, project, item)?;
    remove_still(call, project, &item.path, &preview, &root)
}

pub(crate) fn apply(call: &Call) -> Result<ExitCode, ExitCode> {
    let (json, project) = (call.json, call.arg("project"));
    crate::projects::registry::open_project(call, project)?;
    let Some(items) = items_of(call.flag("token")) else {
        return Err(usage_error(
            json,
            "not a token of worktrees preview --stale; preview again",
        ));
    };
    let progress = Progress::start(call, project, "remove");
    let done = remove_all(call, project, &items, |path, rows| {
        progress.step(json!({
            "done": rows.len(), "total": items.len(), "rows": rows, "current": path,
        }));
    });
    let freed = total_bytes(&done.rows);
    let mut text = format!(
        "removed {}, freed {}",
        counted(done.rows.len(), "worktree"),
        format_bytes(freed)
    );
    let mut data = json!({
        "action": "remove",
        "project": project,
        "rows": done.rows,
        "freedBytes": number(freed),
        "left": done.left,
    });
    let warning = done.failed.as_ref().map(|f| {
        let s = |key: &str| f[key].as_str().unwrap_or_default();
        format!("stopped at {}: {}", s("path"), s("message"))
    });
    for row in &done.rows {
        if let Some(why) = row["branchKept"].as_str() {
            text.push_str(&format!(
                "\nkept branch {}: {why}",
                row["branch"].as_str().unwrap_or_default()
            ));
        }
    }
    if let Some(failed) = done.failed {
        data["failed"] = failed;
    }
    Ok(crate::receipts::write::recorded(
        json,
        data,
        &text,
        (Value::Null, warning),
    ))
}

#[cfg(test)]
mod tests {
    use super::{Item, items_of, token_of};

    #[test]
    fn a_token_reads_back_as_the_worktrees_it_covers() {
        let items = vec![Item {
            path: "/code/tide pool".into(),
            token: "ab12".into(),
            last_activity: "2026-01-02T03:04:05.000Z".into(),
        }];
        assert_eq!(items_of(&token_of(&items)), Some(items));
        assert_eq!(items_of("not a token"), None);
        assert_eq!(items_of("abc123"), None);
    }
}
