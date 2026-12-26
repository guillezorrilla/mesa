//! `mesa worktrees sweep`: the finished worktrees (worktrees/cleanup/scan.rs) of every project whose
//! `worktrees.cleanupAfterDays` is on, each removed through the guarded remove, at most once an
//! hour. A pinned one and one opened in the last day stay, and one that fails leaves the others
//! their turn. Each project cleaned keeps a receipt and raises an Inbox notice. `--preview` shows
//! what a sweep would remove and removes nothing.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::impact::report::counted;
use crate::shared::formats::js_json::number;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::{Change, change_json, iso, now_ms};
use crate::worktrees::cleanup::removal::{Item, attempt, items, remove_still, still};
use crate::worktrees::cleanup::scan::{Rule, Scan, scan};
use crate::worktrees::marks;
use crate::worktrees::sizes::{format_bytes, total_bytes};

const HOUR_MS: i64 = 3_600_000;

/// A project to clean, and its `cleanupAfterDays`.
type On = (String, u64);

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(sweep(call).unwrap_or_else(|code| code))
}

fn sweep(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let preview = call.values.given("preview");
    if let Some(code) = crate::sessions::record::lookups::whole_flag(call, "after") {
        return Err(code);
    }
    let config = crate::profile::config::loaded(call)?;
    let after = match call.values.value("after") {
        Some(days) => crate::shared::formats::schema::js_trim(days)
            .parse()
            .unwrap_or(0),
        None => days_of(&config["worktrees"]).unwrap_or(0),
    };
    let (on, mut errors) = switched_on(call, after)?;
    if !preview {
        let next = if on.is_empty() {
            None
        } else {
            Some(claim(call).map_err(|f| f.answer(json))?)
        };
        // Off everywhere, or swept less than an hour ago.
        if !matches!(next, Some(Ok(()))) {
            let mut data = json!({"swept": false, "projects": [], "errors": errors});
            let text = match next {
                Some(Err(next)) => {
                    data["nextAt"] = json!(iso(next));
                    format!(
                        "swept within the hour; the next sweep is due at {}",
                        iso(next)
                    )
                }
                _ => "cleanup is off; mesa config set worktrees.cleanupAfterDays 7 turns it on"
                    .to_owned(),
            };
            return Ok(say_data(json, &data, &text));
        }
    }
    let mut projects = Vec::new();
    for (project, days) in on {
        let done = selected(call, &project, days).map(|(scan, items)| {
            if preview {
                shown(&project, days, &scan)
            } else {
                clean(call, &project, days, &items)
            }
        });
        match done {
            Ok(done) => projects.push(done),
            Err(message) => errors.push(json!({"project": project, "message": message})),
        }
    }
    let mut lines: Vec<String> = projects.iter().map(|p| line(p, preview)).collect();
    lines.extend(errors.iter().map(|e| {
        let s = |key: &str| e[key].as_str().unwrap_or_default();
        format!("{}: {}", s("project"), s("message"))
    }));
    let mut data = json!({"projects": projects, "errors": errors});
    if !preview {
        data["swept"] = json!(true);
    }
    Ok(say_data(json, &data, &lines.join("\n")))
}

/// `cleanupAfterDays` of a `worktrees` block, none when it is left out.
fn days_of(worktrees: &Value) -> Option<u64> {
    worktrees["cleanupAfterDays"]
        .as_f64()
        .map(|days| days as u64)
}

/// The projects whose setting, their own or else `after`, is above 0, with its days; and those
/// whose mesa.yaml does not read. A project whose folder is gone or holds no repository is neither.
fn switched_on(call: &Call, after: u64) -> Result<(Vec<On>, Vec<Value>), ExitCode> {
    let registry =
        crate::receipts::record_scope::registry(call).map_err(|f| f.answer(call.json))?;
    let (mut on, mut errors) = (Vec::new(), Vec::new());
    for entry in &registry {
        let s = |key: &str| entry[key].as_str().unwrap_or_default();
        let dir = Path::new(s("path"));
        if !dir.join("mesa.yaml").exists() || !dir.join(".git").exists() {
            continue;
        }
        match crate::projects::registry::project_full(s("path")) {
            Ok(own) => {
                let days = days_of(&own["worktrees"]).unwrap_or(after);
                if days > 0 {
                    on.push((s("name").to_owned(), days));
                }
            }
            Err(f) => errors.push(json!({"project": s("name"), "message": f.message})),
        }
    }
    Ok((on, errors))
}

/// Whether a sweep is due at `now`, the last one at `last`; one in the future (a clock set back)
/// does not hold the next up.
fn due(last: Option<i64>, now: i64) -> bool {
    last.is_none_or(|last| last > now || now - last >= HOUR_MS)
}

/// This hour's sweep taken, so the app and a command never both run it; or when the next is due.
fn claim(call: &Call) -> Result<Result<(), i64>, crate::cli::output::Failure> {
    let root = crate::profile::context::path_of(call, "root");
    let file = Path::new(&root).join("worktree-sweep.json");
    change_json(&file, |current| {
        let now = now_ms();
        let last = current.and_then(|c| iso_ms(c["at"].as_str()?));
        match last {
            Some(last) if !due(Some(last), now) => Change::Fail(last + HOUR_MS),
            _ => Change::Next(json!({"at": iso(now)}), ()),
        }
    })
    .ok_or_else(|| crate::profile::fresh::unchanged(&file))
}

/// What a sweep of `project` removes now, and the tokens it removes them under.
fn selected(call: &Call, project: &str, days: u64) -> Result<(Scan, Vec<Item>), String> {
    let rule = Rule {
        idle_days: days,
        only: &[],
        unattended: true,
    };
    let mut scan = attempt(|| scan(call, project, &rule, |_, _, _| {}))?;
    let items = items(call, project, &mut scan);
    Ok((scan, items))
}

fn shown(project: &str, days: u64, scan: &Scan) -> Value {
    json!({
        "project": project,
        "afterDays": days,
        "rows": scan.rows,
        "totalBytes": number(total_bytes(&scan.rows)),
        "unknown": scan.unknown,
    })
}

/// `items` removed; its receipt and its notice when any went, or failed half way.
fn clean(call: &Call, project: &str, days: u64, items: &[Item]) -> Value {
    let (mut rows, mut failed) = (Vec::new(), Vec::new());
    for item in items {
        // Opened, pinned or changed since the scan: the next sweep looks at it again.
        if marks::resting(call, &item.path).is_some() {
            continue;
        }
        let Ok((preview, root)) = still(call, project, item) else {
            continue;
        };
        match remove_still(call, project, &item.path, &preview, &root) {
            Ok(row) => rows.push(row),
            Err(message) => {
                marks::failed(call, &item.path);
                failed.push(
                    json!({"path": item.path, "branch": preview["branch"], "message": message}),
                );
            }
        }
    }
    let freed = total_bytes(&rows);
    let mut data = json!({
        "project": project,
        "afterDays": days,
        "rows": rows,
        "freedBytes": number(freed),
        "failed": failed,
        "receipt": null,
    });
    if rows.is_empty() && failed.is_empty() {
        return data;
    }
    let title = format!(
        "Cleaned {} in {project}, freed {}",
        counted(rows.len(), "worktree"),
        format_bytes(freed)
    );
    let recorded = crate::receipts::write::record(
        call,
        crate::receipts::write::Action {
            kind_type: "action",
            kind: "worktree-cleanup",
            summary: title.clone(),
            project: Some(project.to_owned()),
            status: if failed.is_empty() { "" } else { "failed" },
            inputs: json!({"afterDays": days}),
            outputs: json!({"removed": rows, "freedBytes": number(freed), "failed": failed}),
            ..Default::default()
        },
    );
    let (receipt, mut warning) = recorded.unwrap_or((
        Value::Null,
        Some("no receipt: the vault could not be read".into()),
    ));
    data["receipt"] = receipt;
    if !rows.is_empty() {
        let names: Vec<&str> = rows.iter().filter_map(|r| r["branch"].as_str()).collect();
        if crate::notifications::inbox::cleanup_notice(call, project, &title, &names.join(", "))
            .is_none()
        {
            warning.get_or_insert("the Inbox notice could not be written".into());
        }
    }
    if let Some(warning) = warning {
        data["warning"] = json!(warning);
    }
    data
}

/// A project's line of the answer.
fn line(done: &Value, preview: bool) -> String {
    let rows = done["rows"].as_array().map_or(0, Vec::len);
    let bytes = done[if preview { "totalBytes" } else { "freedBytes" }]
        .as_f64()
        .map_or(String::new(), format_bytes);
    let mut line = format!(
        "{}: {} {}, {} {bytes}",
        done["project"].as_str().unwrap_or_default(),
        if preview { "would remove" } else { "removed" },
        counted(rows, "worktree"),
        if preview { "frees" } else { "freed" },
    );
    for failed in done["failed"].as_array().into_iter().flatten() {
        let s = |key: &str| failed[key].as_str().unwrap_or_default();
        line.push_str(&format!("\nnot removed: {}: {}", s("path"), s("message")));
    }
    if let Some(warning) = done["warning"].as_str() {
        line.push_str(&format!("\nwarning: {warning}"));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::{HOUR_MS, due};

    #[test]
    fn a_sweep_is_due_an_hour_after_the_last() {
        let now = 1_800_000_000_000;
        assert!(due(None, now));
        assert!(!due(Some(now), now));
        assert!(!due(Some(now - HOUR_MS + 1), now));
        assert!(due(Some(now - HOUR_MS), now));
        assert!(due(Some(now + 1), now));
    }
}
