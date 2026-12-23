//! `mesa backup create` (profile/backup.ts `backupService.create`): the portable settings, the
//! registry and the saved prompts as one JSON archive under `backups/`, then only the newest five
//! kept. A registry or prompts file this port does not judge, a backup name outside ASCII (JS sorts
//! UTF-16), or an old entry `rmSync` would refuse (a folder) goes to the original, before any write.
//! `mesa backup restore` (`restore`): an archive read back into a new profile with a new vault.

use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// `RETAIN`: how many archives stay.
const RETAIN: usize = 5;

pub fn create(call: &Call) -> Option<ExitCode> {
    let mut settings =
        match crate::profile::config::opened_own(call).map_err(|f| f.answer(call.json)) {
            Ok(config) => config,
            Err(code) => return Some(code),
        };
    // portableSettings: everything but the vault and the keys, in the schema's order.
    if let Some(fields) = settings.as_object_mut() {
        // shift_remove: `remove` would swap the last field into the gap.
        fields.shift_remove("vault");
        fields.shift_remove("keys");
    }
    let projects = match crate::receipts::record_scope::registry(call) {
        Ok(projects) => projects,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let prompts = crate::profile::prompts::list(Path::new(&crate::profile::context::path_of(
        call, "prompts",
    )))?;
    let ms = crate::shared::state::now_ms();
    let created_at = crate::shared::state::iso(ms);
    let archive = json!({
        "version": 1,
        "createdAt": created_at,
        "settings": settings,
        "projects": projects,
        "prompts": prompts,
    });
    let dir = crate::profile::context::path_of(call, "backups");
    // INFALLIBLE: a ULID only needs /dev/urandom.
    let id = crate::receipts::write::ulid(ms).expect("a ULID");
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
        .map_err(|e| {
            Failure::internal(crate::shared::state::node_error(&e, "mkdir", &shown(dir)))
        })?;
    crate::shared::state::written(path, text.as_bytes(), 0o600)?;
    let mut archives = backups(dir).map_err(|e| {
        Failure::internal(crate::shared::state::node_error(&e, "scandir", &shown(dir)))
    })?;
    // `.sort()`: UTF-16 code unit order.
    archives.sort_by(|a, b| crate::shared::text::collate::js_cmp(a, b));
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
        std::fs::remove_file(&old).map_err(|e| {
            Failure::internal(crate::shared::state::node_error(&e, "rm", &shown(&old)))
        })?;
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

/// `MAX_BYTES`: the largest archive a restore reads.
const MAX_BYTES: u64 = 10_000_000;

/// `backup restore <file> --vault`: the archive checked, then config.yaml, registry.yaml and
/// prompts.json written in a staging folder that becomes the new profile's root.
pub fn restore(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let fail = |code: &str, message: &str| Some(crate::cli::output::fail(json, code, message));
    let archive_file = crate::sessions::record::opened::absolute(call.one("file")?)?;
    let vault = crate::sessions::record::opened::absolute(call.values.value("vault")?)?;
    let profile = crate::profile::context::name(call)?;
    let simple = (1..=64).contains(&profile.len())
        && profile
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !simple {
        return fail("usage", "restore needs a simple new profile name");
    }
    let root = crate::profile::context::path(call, "root")?;
    if Path::new(&root).exists() {
        return fail(
            "usage",
            &format!("profile {profile} already exists; choose a new profile"),
        );
    }
    if Path::new(&vault).exists() {
        return fail(
            "usage",
            "restore needs a new vault path that does not exist",
        );
    }
    let source = std::fs::metadata(&archive_file)
        .ok()
        .filter(|m| m.is_file());
    let Some(source) = source else {
        return fail("not_found", &format!("{archive_file}: backup not found"));
    };
    if source.len() > MAX_BYTES {
        return fail(
            "invalid_config",
            &format!("{archive_file}: backup exceeds 10 MB"),
        );
    }
    let text = std::fs::read(&archive_file)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    let Some(Some(raw)) = text
        .as_deref()
        .and_then(crate::shared::formats::js_json::parse)
    else {
        return fail("invalid_config", &format!("{archive_file}: not valid JSON"));
    };
    if let Some(issue) = archive_issue(&raw) {
        return fail("invalid_config", &format!("{archive_file}: {issue}"));
    }
    // buildBackupSettings, then buildConfig with the new vault and no keys.
    let mut input = raw["settings"].clone();
    let Some(fields) = input.as_object_mut() else {
        let message = format!("{archive_file}: (root): Invalid input: expected object");
        return fail("invalid_config", &message);
    };
    fields.insert("vault".into(), json!(vault));
    fields.insert("keys".into(), json!({}));
    let config = match crate::profile::config::built(&archive_file, &input)? {
        Ok(config) => config,
        Err(failure) => return Some(failure.answer(json)),
    };
    let file = Path::new(&archive_file);
    let projects = match crate::projects::registry::parse_registry(
        file,
        &json!({"projects": raw["projects"]}),
    ) {
        Ok(projects) => projects,
        Err(failure) => return Some(failure.answer(json)),
    };
    let Some(prompts) = crate::profile::prompts::saved(&raw["prompts"]) else {
        return fail(
            "invalid_config",
            &format!("{archive_file}: prompts: Invalid input"),
        );
    };
    let parent = Path::new(&root).parent()?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)
        .ok()?;
    let stage = parent.join(format!(
        ".restore-{}",
        crate::receipts::write::ulid(crate::shared::state::now_ms())?
    ));
    std::fs::DirBuilder::new().mode(0o700).create(&stage).ok()?;
    let written = (|| {
        let config =
            crate::shared::formats::yaml::write(&config, Some(crate::profile::init::HEADER));
        crate::shared::state::write_atomic(&stage.join("config.yaml"), config.as_bytes(), 0o600)?;
        let registry = crate::shared::formats::yaml::write(&json!({"projects": projects}), None);
        crate::shared::state::write_atomic(
            &stage.join("registry.yaml"),
            registry.as_bytes(),
            0o600,
        )?;
        let saved = serde_json::to_string(&prompts).ok()?;
        crate::shared::state::write_atomic(&stage.join("prompts.json"), saved.as_bytes(), 0o600)?;
        std::fs::rename(&stage, &root).ok()
    })();
    if written.is_none() {
        let _ = std::fs::remove_dir_all(&stage);
        return fail("internal", &format!("could not restore profile {profile}"));
    }
    let data = json!({
        "profile": profile,
        "path": root,
        "vault": vault,
        "projects": projects.len(),
        "prompts": prompts.len(),
    });
    let text = format!(
        "Restored {profile} at {root}. Run mesa --profile {profile} vault init for an empty vault."
    );
    Some(say_data(json, &data, &text))
}

/// `ArchiveSchema`'s first issue, as parseWith words it: an object of version 1, its
/// `createdAt` an ISO time, and no other keys than settings, projects and prompts.
fn archive_issue(raw: &serde_json::Value) -> Option<String> {
    let Some(fields) = raw.as_object() else {
        return Some("(root): Invalid input: expected object".to_owned());
    };
    if fields.get("version") != Some(&json!(1)) {
        return Some("version: Invalid input: expected 1".to_owned());
    }
    if !fields
        .get("createdAt")
        .and_then(|v| v.as_str())
        .is_some_and(crate::shared::formats::schema::iso_datetime)
    {
        return Some("createdAt: Invalid ISO datetime".to_owned());
    }
    let known = ["version", "createdAt", "settings", "projects", "prompts"];
    let extra = fields.keys().find(|k| !known.contains(&k.as_str()))?;
    Some(format!("(root): Unrecognized key: \"{extra}\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backups_lists_only_archives() {
        let dir = std::env::temp_dir().join(format!(
            "mesa-backups-{}",
            crate::shared::state::uuid().unwrap_or_default()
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
