//! The temp files of writes that were killed before their rename (state.rs `write_temp`), cleared away.

use std::path::Path;
use std::time::Duration;

/// A write takes seconds; one a Mac slept through is over within a day.
const OLD: Duration = Duration::from_secs(24 * 60 * 60);

/// Whether `name` is one `write_temp` gives: `.<name>.<uuid>.tmp`.
fn ours(name: &str) -> bool {
    let inner = name.strip_prefix('.').and_then(|n| n.strip_suffix(".tmp"));
    inner
        .and_then(|n| n.rsplit_once('.'))
        .is_some_and(|(of, id)| !of.is_empty() && crate::shared::state::is_uuid(id))
}

/// Removes Mesa's own temp files older than a day from `dir` itself, no folder in it.
pub(crate) fn clear(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let old = || {
            let meta = entry.metadata().ok().filter(|m| m.is_file())?;
            Some(meta.modified().ok()?.elapsed().ok()? > OLD)
        };
        if entry.file_name().to_str().is_some_and(ours) && old() == Some(true) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_mesas_own_old_temp_files_go() {
        let id = || crate::shared::state::uuid().unwrap();
        let dir = std::env::temp_dir().join(format!("mesa-temp-{}", id()));
        std::fs::create_dir_all(&dir).unwrap();
        let make = |name: String, hours: u64| {
            let file = std::fs::File::create(dir.join(&name)).unwrap();
            let at = std::time::SystemTime::now() - Duration::from_secs(hours * 60 * 60);
            file.set_modified(at).unwrap();
            name
        };
        make(format!(".usage.json.{}.tmp", id()), 25);
        make(format!(".usage.json.lock.{}.tmp", id()), 25);
        let mut kept = vec![
            make(format!(".usage.json.{}.tmp", id()), 1),
            make(".notes.tmp".into(), 25),
            make(format!("usage.json.{}.tmp", id()), 25),
            make(format!(".usage.json.{}", id()), 25),
            make("usage.json".into(), 25),
        ];
        clear(&dir);
        let entries = std::fs::read_dir(&dir).unwrap().flatten();
        let mut left: Vec<String> = entries
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        left.sort();
        kept.sort();
        assert_eq!(left, kept);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
