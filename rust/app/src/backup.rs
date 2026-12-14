//! `mesa backup create` (profile/backup.ts `backupService.create`): the portable settings, the
//! registry and the saved prompts as one JSON archive under `backups/`, then only the newest five
//! kept. A prompts file this port does not judge goes to the original, before any write.

use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::{Failure, say_data};

/// `RETAIN`: how many archives stay.
const RETAIN: usize = 5;

pub fn create(call: &Call) -> Option<ExitCode> {
    let mut settings = match crate::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // portableSettings: everything but the vault and the keys, in the schema's order.
    if let Some(fields) = settings.as_object_mut() {
        // shift_remove: `remove` would swap the last field into the gap.
        fields.shift_remove("vault");
        fields.shift_remove("keys");
    }
    let projects = match crate::record_scope::registry(call) {
        Ok(projects) => projects,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let prompts = crate::prompts::list(Path::new(&crate::profile::path_of(call, "prompts")))?;
    let ms = crate::state::now_ms();
    let created_at = crate::state::iso(ms);
    let archive = json!({
        "version": 1,
        "createdAt": created_at,
        "settings": settings,
        "projects": projects,
        "prompts": prompts,
    });
    let dir = crate::profile::path_of(call, "backups");
    // INFALLIBLE: a ULID only needs /dev/urandom.
    let id = crate::receipt_write::ulid(ms).expect("a ULID");
    let name = format!("backup-{}-{id}.json", created_at.replace(':', "-"));
    let path = Path::new(&dir).join(&name);
    if let Err(failure) = write(Path::new(&dir), &path, &archive.to_string()) {
        return Some(failure.answer(call.json));
    }
    let path = path.to_string_lossy();
    let data = json!({"path": path, "createdAt": created_at, "retained": RETAIN});
    Some(say_data(call.json, &data, &path))
}

/// The archive written, then each one past the newest RETAIN removed; Node's error when a step
/// fails.
fn write(dir: &Path, path: &Path, text: &str) -> Result<(), Failure> {
    let shown = |p: &Path| p.display().to_string();
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(|e| Failure::internal(crate::state::node_error(&e, "mkdir", &shown(dir))))?;
    crate::state::written(path, text.as_bytes(), 0o600)?;
    let mut archives = backups(dir)
        .map_err(|e| Failure::internal(crate::state::node_error(&e, "scandir", &shown(dir))))?;
    // `.sort()`: UTF-16 code unit order.
    archives.sort_by(|a, b| crate::collate::js_cmp(a, b));
    for old in &archives[..archives.len().saturating_sub(RETAIN)] {
        let old = dir.join(old);
        // rmSync refuses a folder.
        if old.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            let message = format!(
                "Path is a directory: rm returned EISDIR (is a directory) {}",
                shown(&old)
            );
            return Err(Failure::internal(message));
        }
        std::fs::remove_file(&old)
            .map_err(|e| Failure::internal(crate::state::node_error(&e, "rm", &shown(&old))))?;
    }
    Ok(())
}

/// The archives in `dir` (`/^backup-.*\.json$/`).
fn backups(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        // `.` stops at a line break.
        let line = !name.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
        if name.starts_with("backup-") && name.ends_with(".json") && line {
            names.push(name);
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_lists_only_archives() {
        let dir = std::env::temp_dir().join(format!(
            "mesa-backups-{}",
            crate::state::uuid().unwrap_or_default()
        ));
        assert!(backups(&dir).is_err());
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "backup-a.json",
            "backup-b.txt",
            "other.json",
            "backup-\nx.json",
        ] {
            std::fs::write(dir.join(name), "").unwrap();
        }
        let mut found = backups(&dir).unwrap();
        found.sort();
        assert_eq!(found, ["backup-a.json"]);
        std::fs::write(dir.join("backup-\u{e9}.json"), "").unwrap();
        assert_eq!(backups(&dir).unwrap().len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
