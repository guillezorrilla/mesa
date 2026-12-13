//! `writeReceipt` (receipts/store.ts) for an action a command keeps (receipts/recorder.ts
//! `succeeded`): the receipt created whole at `receipts/YYYY/MM/<start>-<type>-<id>.md`, then its
//! log.md line. A vault that does not take Mesa's writes (`acceptsMesaWrites`, whose warning the
//! original words) or a receipt file already there is `None`. Callers hold the vault lock.

use std::fs;
use std::io::Read;
use std::path::Path;

use serde_json::{Map, Value, json};

const CROCKFORD: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// What a kept action's receipt says, past the profile, command and times the writer adds.
pub struct Action {
    /// `session`, `skill`, `decision` or `action`.
    pub kind_type: &'static str,
    pub kind: &'static str,
    pub summary: String,
    pub project: Option<String>,
    pub inputs: Value,
    pub outputs: Value,
}

/// A new ULID at `ms` (ulidSource): 48 bits of time, then 80 random, in Crockford base32.
pub(crate) fn ulid(ms: i64) -> Option<String> {
    let mut random = [0u8; 10];
    fs::File::open("/dev/urandom")
        .ok()?
        .read_exact(&mut random)
        .ok()?;
    let mut time = u64::try_from(ms).ok()?;
    let mut head = [0u8; 10];
    for slot in head.iter_mut().rev() {
        *slot = CROCKFORD[(time % 32) as usize];
        time /= 32;
    }
    let mut bits = random
        .iter()
        .fold(0u128, |acc, b| (acc << 8) | u128::from(*b));
    let mut tail = [0u8; 16];
    for slot in tail.iter_mut().rev() {
        *slot = CROCKFORD[(bits & 31) as usize];
        bits >>= 5;
    }
    Some(format!(
        "{}{}",
        std::str::from_utf8(&head).ok()?,
        std::str::from_utf8(&tail).ok()?
    ))
}

/// `obsidianDateTime`: local `YYYY-MM-DDTHH:mm`.
pub fn note_time(ms: i64) -> Option<String> {
    Some(crate::local_time::at(ms)?.minute())
}

/// `redactCommand(argv)` with no key values: `mesa` and each word, quoted as JSON unless plain,
/// `***` after a `keys` path.
pub fn command(argv: &[String]) -> String {
    let plain = |w: &str| {
        !w.is_empty()
            && w.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_./:=@*-".contains(&b))
    };
    let mut words = vec!["mesa".to_string()];
    for (i, word) in argv.iter().enumerate() {
        let previous = if i > 0 { argv[i - 1].as_str() } else { "" };
        words.push(if previous == "keys" || previous.starts_with("keys.") {
            "***".into()
        } else if plain(word) {
            word.clone()
        } else {
            json!(word).to_string()
        });
    }
    words.join(" ")
}

/// `acceptsMesaWrites`: a vault folder Obsidian opened, or one `mesa vault init` made.
fn accepts_mesa_writes(vault: &Path) -> Option<bool> {
    let meta = fs::symlink_metadata(vault).ok()?;
    if !meta.is_dir() {
        return Some(false);
    }
    let entries: Vec<String> = fs::read_dir(vault)
        .ok()?
        .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<String>, _>>()
        .ok()?
        .into_iter()
        .filter(|n| n != ".DS_Store" && n != ".mesa")
        .collect();
    if entries.is_empty() || entries.iter().any(|n| n == ".obsidian") {
        return Some(true);
    }
    if !entries.iter().any(|n| n == "log.md") {
        // A folder of receipts only is the original's to judge.
        return (entries != ["receipts"]).then_some(false);
    }
    let log = fs::read_to_string(vault.join("log.md")).ok()?;
    let first = log.split('\n').next().unwrap_or_default();
    Some(first.starts_with("- ") && first.ends_with(" vault initialised by mesa"))
}

/// Whether `record` will answer for `call`: a profile with a vault whose writes it can judge.
pub fn ready(call: &crate::dispatch::Call) -> Option<()> {
    let config = crate::config::open(call)?.ok()?;
    accepts_mesa_writes(Path::new(config["vault"].as_str()?)).map(|_| ())
}

/// The recorder's `succeeded` for a kept action: its receipt (`{id, path}`), or null and core's
/// warning when the vault does not take Mesa's writes.
pub fn record(call: &crate::dispatch::Call, action: Action) -> Option<(Value, Option<String>)> {
    let config = crate::config::open(call)?.ok()?;
    let vault = config["vault"].as_str()?;
    if !accepts_mesa_writes(Path::new(vault))? {
        let warning = format!("no receipt: {vault} is not a vault; run mesa vault init");
        return Some((Value::Null, Some(warning)));
    }
    let profile = crate::profile::name(call)?;
    let argv = crate::dispatch::argv()?;
    let receipt = write(
        Path::new(vault),
        &profile,
        &argv,
        action,
        crate::state::now_ms(),
    )?;
    Some((receipt, None))
}

/// `recordedOutput`: `data` with its receipt, and the warning as a field and a last text line.
pub fn recorded(
    json: bool,
    mut data: Value,
    text: &str,
    recorded: (Value, Option<String>),
) -> std::process::ExitCode {
    let (receipt, warning) = recorded;
    data["receipt"] = receipt;
    let text = match &warning {
        Some(w) => {
            data["warning"] = json!(w);
            format!("{text}\nwarning: {w}")
        }
        None => text.to_owned(),
    };
    crate::output::say_data(json, &data, &text)
}

/// Writes the receipt of `action`, started at `ms`, and its log.md line: `{id, path}`.
pub fn write(
    vault: &Path,
    profile: &str,
    argv: &[String],
    action: Action,
    ms: i64,
) -> Option<Value> {
    if !accepts_mesa_writes(vault)? {
        return None;
    }
    let id = ulid(ms)?;
    let started = note_time(ms)?;
    let utc = crate::state::iso(ms);
    let stamp: String = utc[..19]
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect();
    let path = format!(
        "receipts/{}/{}/{stamp}Z-{}-{id}.md",
        &utc[..4],
        &utc[5..7],
        action.kind_type
    );
    // ReceiptSchema's order, its defaults filled in; NOTE_FIELDS first, as createNote stamps them.
    let mut fields = Map::new();
    fields.insert("created".into(), json!(started));
    fields.insert("updated".into(), json!(started));
    fields.insert("source".into(), json!("mesa"));
    fields.insert("type".into(), json!(action.kind_type));
    fields.insert("kind".into(), json!(action.kind));
    fields.insert("id".into(), json!(id));
    fields.insert("profile".into(), json!(profile));
    if let Some(project) = &action.project {
        fields.insert("project".into(), json!(project));
    }
    fields.insert("started".into(), json!(started));
    fields.insert("status".into(), json!("ok"));
    fields.insert("command".into(), json!(command(argv)));
    fields.insert("decisions".into(), json!([]));
    fields.insert("inputs".into(), action.inputs);
    fields.insert("outputs".into(), action.outputs);
    let frontmatter = crate::yaml_out::document(&Value::Object(fields), None)?;
    let text = format!(
        "---\n{frontmatter}---\n{}\n\n## Details\n\nNone.\n",
        action.summary
    );
    let file = vault.join(&path);
    // Every folder on the way a plain one: a link there is the original's to follow.
    let mut at = vault.to_path_buf();
    for part in path.split('/').take(3) {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return None,
            Err(_) => fs::create_dir(&at).ok()?,
        }
    }
    let temp = file.with_file_name(format!(".{id}.{}.tmp", crate::state::uuid()?));
    fs::write(&temp, &text).ok()?;
    let linked = fs::hard_link(&temp, &file);
    let _ = fs::remove_file(&temp);
    linked.ok()?;
    append_log(
        vault,
        &crate::receipts::log_line(&action.summary, &path),
        ms,
    )?;
    Some(json!({"id": id, "path": path}))
}

/// `appendLog`: `- <ISO> <line>` added to log.md in one write, after a newline if it lacks one.
pub fn append_log(vault: &Path, line: &str, ms: i64) -> Option<()> {
    use std::io::Write;
    let text = crate::daily::one_line(line);
    let log = vault.join("log.md");
    let previous = fs::read(&log).ok()?;
    let separator = if previous.last().is_some_and(|b| *b != b'\n') {
        "\n"
    } else {
        ""
    };
    let entry = format!("{separator}- {} {text}\n", crate::state::iso(ms));
    fs::OpenOptions::new()
        .append(true)
        .open(&log)
        .and_then(|mut f| f.write_all(entry.as_bytes()))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_command_as_redact_command_does() {
        let argv = [
            "vault",
            "save",
            "note",
            "--title",
            "Tide tables",
            "--json",
            "keys.x",
            "abc",
        ];
        let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            command(&argv),
            "mesa vault save note --title \"Tide tables\" --json keys.x ***"
        );
        let id = ulid(1_767_225_600_000).unwrap();
        assert!(id.starts_with("01KDVDNA00") && id.len() == 26, "{id}");
    }
}
