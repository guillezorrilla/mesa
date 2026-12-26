//! A task's text from a file (`mesa tasks create --spec-file`, `mesa worker --task-file`), so long
//! text needs no quoting: a missing, unreadable or empty file is a usage error that writes nothing.

/// The file's text, or the usage error's words.
pub fn read(path: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    if crate::shared::formats::schema::js_trim(&text).is_empty() {
        return Err(format!("{path} is empty: write the task in it"));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_missing_or_empty_file_is_refused() {
        let dir = std::env::temp_dir().join(format!("mesa-spec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let empty = dir.join("empty.md");
        std::fs::write(&empty, " \n").unwrap_or_default();
        let full = dir.join("full.md");
        std::fs::write(&full, "Draw the tide chart\n").unwrap_or_default();
        let shown = |p: &std::path::Path| p.to_string_lossy().into_owned();
        assert!(super::read(&shown(&dir.join("none.md"))).is_err());
        assert!(
            super::read(&shown(&empty))
                .unwrap_err()
                .ends_with("is empty: write the task in it")
        );
        assert_eq!(
            super::read(&shown(&full)).ok().as_deref(),
            Some("Draw the tide chart\n")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
