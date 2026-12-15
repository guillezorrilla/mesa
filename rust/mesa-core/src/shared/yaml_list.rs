//! A profile's YAML file that is one list (automations.yaml, bots.yaml): read and checked by its
//! schema, and changed under the file's lock, checked again before it is written.

use std::path::Path;

use serde_json::Value;

use crate::cli::output::Failure;
use crate::shared::schema::{S, check, invalid_config};

/// The list in `file`, none when there is no file; the error for one that does not read or parse.
pub fn read(file: &Path, schema: &S) -> Result<Vec<Value>, Failure> {
    if !file.exists() {
        return Ok(Vec::new());
    }
    let read = crate::shared::yaml::read(file, &crate::shared::state::read_text(file)?)?;
    let list = parsed(schema, &read, &file.display().to_string())?;
    Ok(list.as_array().cloned().unwrap_or_default())
}

/// `change` made to the list in `file` under its lock, then written under `header`.
pub fn update<T>(
    file: &Path,
    schema: &S,
    header: &str,
    change: impl FnOnce(&mut Vec<Value>) -> Result<T, Failure>,
) -> Result<T, Failure> {
    crate::shared::locked::with_file_lock(file, || {
        let mut list = read(file, schema)?;
        let out = change(&mut list)?;
        let next = parsed(schema, &Value::Array(list), &file.display().to_string())?;
        let text = crate::shared::yaml::write(&next, Some(header));
        crate::shared::state::written(file, text.as_bytes(), 0o600)?;
        Ok(out)
    })?
}

/// `parseWith(schema, value, file)`: the parsed value or its invalid_config.
pub fn parsed(s: &S, value: &Value, file: &str) -> Result<Value, Failure> {
    check(s, Some(value))
        .map(Option::unwrap_or_default)
        .map_err(|issues| invalid_config(file, &issues))
}
