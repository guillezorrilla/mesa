//! The folder an Antigravity conversation works in, changed in the copy that goes to a machine: its
//! commands start where the conversation's own record says, which is a folder of this Mac
//! (docs/spikes/move-sessions-to-a-machine.md). The format is not documented, so a record that is not
//! exactly as it is known goes as it is, and the person is told before the copy.

use std::path::{Path, PathBuf};

use crate::cli::output::Failure;

/// A folder of this user's alone for the changed copies, removed when the move ends.
pub(in crate::profile::moves::machine) struct Stage(PathBuf);

impl Stage {
    pub fn new() -> Result<Stage, Failure> {
        let id = crate::shared::state::new_uuid()?;
        let dir = std::env::temp_dir().join(format!("mesa-move-{id}"));
        crate::profile::moves::shelves::files::make_folder(&dir, 0o700)?;
        Ok(Stage(dir))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const SQLITE: &str = "/usr/bin/sqlite3";

fn sql(file: &Path, text: &str) -> Option<String> {
    let args = ["-batch", "-bail", "-init", "/dev/null", file.to_str()?];
    let ran = crate::shared::process::run_input(SQLITE, &args, 30, Some(text.as_bytes()))?;
    ran.ok.then_some(ran.stdout)
}

/// A whole copy of the conversation `file` that works in `to` in place of `from`; none when its record is
/// not as it is known. The original is only read.
pub(super) fn changed(stage: &Stage, file: &Path, from: &str, to: &str) -> Option<PathBuf> {
    let name = file.file_name()?.to_str()?;
    let copy = stage.0.join(name);
    // What it wrote last may still be beside it.
    for end in ["", "-wal"] {
        let own = file.with_file_name(format!("{name}{end}"));
        if own.exists() || end.is_empty() {
            std::fs::copy(&own, stage.0.join(format!("{name}{end}"))).ok()?;
        }
    }
    let rows = sql(
        &copy,
        "select rowid || ' ' || hex(data) from trajectory_metadata_blob;",
    )?;
    let mut change = String::from("begin;\n");
    for row in rows.lines() {
        let (id, hex) = row.split_once(' ')?;
        let id: i64 = id.parse().ok()?;
        let next = record(&bytes(hex)?, from, to)?;
        let hex = crate::shared::hash::hex(&next);
        change +=
            &format!("update trajectory_metadata_blob set data = x'{hex}' where rowid = {id};\n");
    }
    if rows.trim().is_empty() {
        return None;
    }
    change += "commit;\npragma integrity_check;\n";
    let said = sql(&copy, &change)?;
    let whole = said.trim() == "ok" && !stage.0.join(format!("{name}-wal")).exists();
    whole.then_some(copy)
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let pairs = hex.as_bytes().chunks(2);
    pairs
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// `record` with its folder's addresses as `to`; none unless it has some and no other mention of `from`.
fn record(record: &[u8], from: &str, to: &str) -> Option<Vec<u8>> {
    let mut found = 0;
    let next = message(record, from, to, true, &mut found)?;
    let left = next.windows(from.len()).any(|part| part == from.as_bytes());
    (found > 0 && !left).then_some(next)
}

fn varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *bytes.get(*at)?;
        *at += 1;
        value |= u64::from(byte & 127) << shift;
        if byte < 128 {
            return Some(value);
        }
    }
    None
}

fn put(out: &mut Vec<u8>, mut value: u64) {
    while value > 127 {
        out.push(value as u8 & 127 | 128);
        value >>= 7;
    }
    out.push(value as u8);
}

/// A protobuf message, with the addresses in it and in its first field, which describes the workspace.
fn message(bytes: &[u8], from: &str, to: &str, outer: bool, found: &mut u32) -> Option<Vec<u8>> {
    let (mut at, mut out) = (0, Vec::with_capacity(bytes.len()));
    while at < bytes.len() {
        let start = at;
        let key = varint(bytes, &mut at)?;
        match key & 7 {
            0 => _ = varint(bytes, &mut at)?,
            1 => at += 8,
            5 => at += 4,
            2 => {
                let len = usize::try_from(varint(bytes, &mut at)?).ok()?;
                let value = bytes.get(at..at.checked_add(len)?)?;
                at += len;
                let next = match address(value, from, to) {
                    Some(next) => {
                        *found += 1;
                        next
                    }
                    None if outer && key >> 3 == 1 => message(value, from, to, false, found)?,
                    None => value.to_vec(),
                };
                put(&mut out, key);
                put(&mut out, next.len() as u64);
                out.extend(next);
                continue;
            }
            _ => return None,
        }
        out.extend(bytes.get(start..at)?);
    }
    Some(out)
}

/// The `file://` address of `from` or of something in it, as that of `to`.
fn address(value: &[u8], from: &str, to: &str) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(value).ok()?.strip_prefix("file://")?;
    for encode in [str::to_owned, encoded] {
        if let Some(rest) = text.strip_prefix(&*encode(from))
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return Some(format!("file://{}{rest}", encode(to)).into_bytes());
        }
    }
    None
}

/// `path` as an address has it.
fn encoded(path: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"/-._~".contains(&b);
    path.bytes()
        .map(|b| match plain(b) {
            true => char::from(b).to_string(),
            false => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: &str = "/Users/otter/two words";
    const THERE: &str = "/home/otter/two words";

    fn field(key: u8, value: &[u8]) -> Vec<u8> {
        let mut out = vec![key << 3 | 2];
        put(&mut out, value.len() as u64);
        out.extend(value);
        out
    }

    /// As Antigravity 1.6.3 writes it: the folder twice in the workspace, and once beside it.
    fn known(path: &str) -> Vec<u8> {
        let address = format!("file://{path}");
        let workspace = [
            field(1, address.as_bytes()),
            field(2, address.as_bytes()),
            field(4, b"session/kelp"),
        ];
        let mut out = field(1, &workspace.concat());
        out.extend([2 << 3, 0xaa, 0x01]);
        out.extend(field(7, address.as_bytes()));
        out.extend(field(15, &[0xc6, 0xd0, 0x68]));
        out
    }

    #[test]
    fn a_known_record_names_the_new_folder_and_an_unknown_one_is_left() {
        let next = |path: &str| record(&known(path), MAC, THERE);
        assert_eq!(next(MAC).unwrap(), known(THERE));
        assert_eq!(next(&encoded(MAC)).unwrap(), known(&encoded(THERE)));
        // Another folder, one that only starts the same, a mention elsewhere, and what is no message.
        assert_eq!(next("/Users/otter/other"), None);
        assert_eq!(next("/Users/otter/two words2"), None);
        let more = [known(MAC), field(9, format!("at {MAC}").as_bytes())].concat();
        assert_eq!(record(&more, MAC, THERE), None);
        assert_eq!(record(&known(MAC)[..20], MAC, THERE), None);
        assert_eq!(record(b"{\"folder\":1}", MAC, THERE), None);
    }
}
