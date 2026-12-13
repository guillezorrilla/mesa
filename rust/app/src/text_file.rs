//! lib/text-file.ts `readTextFile`: a text file a person names (a goal file, a note's file),
//! UTF-8 with its BOM dropped, otherwise unchanged.

/// `readTextFile(path, what)` of an absolute `path`: its text, or core's `(code, message)`: no
/// file is not_found; one that does not read, or is not UTF-8, a usage error.
pub fn read(path: &str, what: &str) -> Result<String, (&'static str, String)> {
    use std::io::ErrorKind;
    let code = |e: std::io::Error| match (e.kind(), e.raw_os_error()) {
        (ErrorKind::PermissionDenied, _) => "EACCES",
        (ErrorKind::InvalidFilename, _) => "ENAMETOOLONG",
        (_, Some(62)) if cfg!(target_os = "macos") => "ELOOP",
        (_, Some(40)) if cfg!(target_os = "linux") => "ELOOP",
        _ => "EIO",
    };
    let unreadable = |e| {
        (
            "usage",
            format!("cannot read the {what} {path}: {}", code(e)),
        )
    };
    // statSync with throwIfNoEntry false: ENOENT and ENOTDIR are no file.
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => {}
        Err(e) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Err(unreadable(e));
        }
        _ => return Err(("not_found", format!("no {what} at {path}"))),
    }
    let bytes = std::fs::read(path).map_err(unreadable)?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    String::from_utf8(bytes.to_vec())
        .map_err(|_| ("usage", format!("the {what} {path} is not UTF-8 text")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_as_read_text_file_does() {
        let dir = std::env::temp_dir().join(format!("mesa-text-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.md");
        std::fs::write(&file, b"\xEF\xBB\xBFhi").unwrap();
        assert_eq!(
            super::read(file.to_str().unwrap(), "note file").unwrap(),
            "hi"
        );
        std::fs::write(&file, b"\xFF").unwrap();
        let bad = super::read(file.to_str().unwrap(), "note file").unwrap_err();
        assert_eq!(bad.0, "usage");
        let gone = format!("{}/x", file.display());
        assert_eq!(
            super::read(&gone, "note file").unwrap_err(),
            ("not_found", format!("no note file at {gone}"))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
