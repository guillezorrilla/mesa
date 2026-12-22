//! `mesa audit export --to <dir>`: what is new since the last export to that folder, appended to its
//! `audit-YYYY-MM-DD.jsonl`. It is the person's own, for any profile, and leaves the sink's place alone.

use std::path::Path;

use serde_json::{Value, json};

use crate::audit::chain::Chain;
use crate::audit::line::{Writer, sha256};
use crate::audit::records::{self, Scope};
use crate::audit::{deliver, event};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub fn run(call: &Call, config: &Value, to: &str) -> Result<Value, Failure> {
    let refused = |e: std::io::Error| Failure::usage(format!("{to}: {e}"));
    std::fs::create_dir_all(to).map_err(refused)?;
    let folder = std::fs::canonicalize(to).map_err(refused)?;
    let place = sha256(folder.as_os_str().as_encoded_bytes());
    let dir = event::folder(call).join(format!("export-{}", &place[..16]));
    event::private_folder(&dir)
        .ok_or_else(|| Failure::internal(format!("{}: could not be made", dir.display())))?;
    let lock = dir.join("lock");
    let done = crate::shared::state::waited(&lock, 400, 5, || {
        let mut chain = Chain::open(dir.clone(), &place, !holds(&folder).map_err(refused)?)?;
        let mut written = 0;
        let mut deliver = |chain: &mut Chain, mut batch| -> Result<(), Failure> {
            deliver::folder(chain, &mut batch, &folder).map_err(|m| Failure::internal(m.why))?;
            written += batch.last + 1 - batch.first;
            chain.done(&batch)
        };
        if let Some(batch) = chain.unfinished() {
            deliver(&mut chain, batch)?;
        }
        let writer = Writer::new(call, config);
        let scope = Scope {
            projects: None,
            known: &|id| chain.knows(id),
            fresh: true,
        };
        let mut entries = records::entries(call, config, &scope);
        while let Some(batch) = chain.batch(&writer, &mut entries) {
            deliver(&mut chain, batch)?;
        }
        Ok(json!({"written": written, "cursor": chain.cursor()}))
    });
    match done {
        Some(Ok(done)) => done,
        _ => Err(crate::shared::state::locked_by(
            "the export",
            &lock,
            "audit",
        )),
    }
}

/// Whether `folder` has an export in it; one that was emptied gets everything again, as a new log.
fn holds(folder: &Path) -> std::io::Result<bool> {
    for entry in std::fs::read_dir(folder)? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("audit-") && name.ends_with(".jsonl") {
            return Ok(true);
        }
    }
    Ok(false)
}
