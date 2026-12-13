//! lib/text-file.ts `readTextFile`: a text file a person names, UTF-8 with its BOM dropped. No
//! file is not_found; one that does not read, or is not UTF-8, a usage error, `what` naming it.

use std::path::Path;

pub fn read(path: &Path, what: &str) -> Result<String, (&'static str, String)> {
    let shown = path.to_string_lossy().into_owned();
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return Err(("not_found", format!("no {what} at {shown}")));
    }
    let bytes = std::fs::read(path).map_err(|e| {
        let code = match e.kind() {
            std::io::ErrorKind::PermissionDenied => "EACCES",
            _ => "EIO",
        };
        ("usage", format!("cannot read the {what} {shown}: {code}"))
    })?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    String::from_utf8(bytes.to_vec())
        .map_err(|_| ("usage", format!("the {what} {shown} is not UTF-8 text")))
}
