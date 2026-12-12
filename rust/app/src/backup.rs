//! `mesa backup create` (profile/backup.ts `backupService.create`): the portable settings, the
//! registry and the saved prompts as one JSON archive under `backups/`, then only the newest five
//! kept. A registry or prompts file this port does not judge, a backup name outside ASCII (JS sorts
//! UTF-16), or an old entry `rmSync` would refuse (a folder) goes to the original, before any write.

use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::say_data;

/// `RETAIN`: how many archives stay.
const RETAIN: usize = 5;

pub fn create(call: &Call) -> Option<ExitCode> {
    let mut settings = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // portableSettings: everything but the vault and the keys, in the schema's order.
    let fields = settings.as_object_mut()?;
    // shift_remove: `remove` would swap the last field into the gap.
    fields.shift_remove("vault");
    fields.shift_remove("keys");
    let projects = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let prompts = crate::prompts::list(Path::new(&crate::profile::path(call, "prompts")?))?;
    let ms = crate::state::now_ms();
    let created_at = crate::state::iso(ms);
    let archive = json!({
        "version": 1,
        "createdAt": created_at,
        "settings": settings,
        "projects": projects,
        "prompts": prompts,
    });
    let dir = crate::profile::path(call, "backups")?;
    let dir = Path::new(&dir);
    let name = format!(
        "backup-{}-{}.json",
        created_at.replace(':', "-"),
        crate::receipt_write::ulid(ms)?
    );
    let mut archives = backups(dir)?;
    archives.push(name.clone());
    archives.sort();
    let old = &archives[..archives.len().saturating_sub(RETAIN)];
    // rmSync refuses a folder: the original says so.
    if old
        .iter()
        .any(|o| !dir.join(o).symlink_metadata().is_ok_and(|m| !m.is_dir()))
    {
        return None;
    }
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .ok()?;
    let path = dir.join(&name);
    crate::state::write_atomic(&path, archive.to_string().as_bytes(), 0o600)?;
    for old in old {
        std::fs::remove_file(dir.join(old)).ok()?;
    }
    let path = path.to_str()?;
    let data = json!({"path": path, "createdAt": created_at, "retained": RETAIN});
    Some(say_data(call.json, &data, path))
}

/// The archives already in `dir` (`/^backup-.*\.json$/`); `None` for a name this does not sort as JS.
fn backups(dir: &Path) -> Option<Vec<String>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (!dir.exists()).then(Vec::new);
    };
    let mut names = Vec::new();
    for entry in entries {
        let name = entry.ok()?.file_name().into_string().ok()?;
        // `.` stops at a line break.
        let line = !name.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
        if name.starts_with("backup-") && name.ends_with(".json") && line {
            if !name.is_ascii() {
                return None;
            }
            names.push(name);
        }
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_lists_only_archives_and_refuses_what_it_cannot_sort() {
        let dir = std::env::temp_dir().join(format!(
            "mesa-backups-{}",
            crate::state::uuid().unwrap_or_default()
        ));
        assert_eq!(backups(&dir), Some(vec![]));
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
        assert_eq!(backups(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
