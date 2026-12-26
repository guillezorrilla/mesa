//! A scan of a project's linked worktrees for the finished ones (worktrees/cleanup/finished.rs), each with
//! why, when it was last active and its size on disk.

use std::collections::HashMap;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::git::command::local_name;
use crate::shared::state::iso;
use crate::worktrees::cleanup::finished::{Found, Look};
use crate::worktrees::list::{Inventory, default_ref, inventory};
use crate::worktrees::sizes::sizes_of;

/// Worktrees looked at side by side, as sizes are measured.
const AT_ONCE: usize = 4;

/// Which worktrees a scan may list.
pub(crate) struct Rule<'a> {
    pub idle_days: u64,
    /// These checkouts only, every linked one when empty.
    pub only: &'a [&'a str],
    /// No one looks at the list first (worktrees/cleanup/sweep.rs): one opened in the last day stays too.
    pub unattended: bool,
}

/// A project's scan.
pub(crate) struct Scan {
    /// The default branch's name, when the project has one.
    pub base: Option<String>,
    /// The finished worktrees: `path`, `branch`, `reason`, `sizeBytes`, `lastActivity`.
    pub rows: Vec<Value>,
    /// The others, and why each is not finished.
    pub left_out: Vec<(String, String)>,
    /// How many of those could not be read.
    pub unknown: usize,
    /// The commit each of `rows` was found merged at, by path.
    pub heads: HashMap<String, Value>,
}

/// The finished worktrees of `project` under `rule`; `step` hears how many of the linked ones it
/// has looked at, of how many, and the rows so far.
pub(crate) fn scan(
    call: &Call,
    project: &str,
    rule: &Rule,
    step: impl Fn(usize, usize, &[Value]),
) -> Result<Scan, ExitCode> {
    let json = call.json;
    let Inventory { root, rows, .. } = inventory(call, project)?;
    let base = default_ref(call, project, &root).map_err(|failed| failed.print(json))?;
    let marks = crate::worktrees::marks::read(call).map_err(|f| f.answer(json))?;
    let registry = crate::receipts::record_scope::registry(call).map_err(|f| f.answer(json))?;
    let linked: Vec<&Value> = rows
        .iter()
        .filter(|r| r["main"] != true)
        .filter(|r| rule.only.is_empty() || rule.only.iter().any(|p| r["path"] == *p))
        .collect();
    let look = Look::new(
        &root,
        base.as_deref(),
        &marks,
        &registry,
        rule.idle_days,
        rule.unattended,
    );
    let mut found = Scan {
        base: base.as_deref().map(|b| local_name(&root, b)),
        rows: Vec::new(),
        left_out: Vec::new(),
        unknown: 0,
        heads: HashMap::new(),
    };
    step(0, linked.len(), &[]);
    for (i, some) in linked.chunks(AT_ONCE).enumerate() {
        let looks: Vec<Found> = std::thread::scope(|s| {
            let runs: Vec<_> = some.iter().map(|row| s.spawn(|| look.at(row))).collect();
            runs.into_iter()
                .map(|r| {
                    r.join()
                        .unwrap_or_else(|_| Found::Unknown("it could not be read".into()))
                })
                .collect()
        });
        let mut finished = Vec::new();
        for (row, look) in some.iter().zip(looks) {
            let path = row["path"].as_str().unwrap_or_default().to_owned();
            match look {
                Found::Finished { reason, last_ms } => finished.push((path, row, reason, last_ms)),
                Found::Not(why) => found.left_out.push((path, why)),
                Found::Unknown(why) => {
                    found.unknown += 1;
                    found.left_out.push((path, why));
                }
            }
        }
        let paths: Vec<String> = finished.iter().map(|(path, ..)| path.clone()).collect();
        let sizes = sizes_of(call, &paths, false).map_err(|f| f.answer(json))?;
        for ((path, row, reason, last_ms), (bytes, _)) in finished.into_iter().zip(sizes) {
            found.heads.insert(path.clone(), row["head"].clone());
            found.rows.push(json!({
                "path": path,
                "branch": row["branch"],
                "reason": reason,
                "sizeBytes": bytes,
                "lastActivity": iso(last_ms),
            }));
        }
        let done = (i * AT_ONCE + some.len()).min(linked.len());
        step(done, linked.len(), &found.rows);
    }
    Ok(found)
}
