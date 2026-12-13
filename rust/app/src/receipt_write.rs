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
#[derive(Default)]
pub struct Action {
    /// `session`, `skill`, `decision` or `action`.
    pub kind_type: &'static str,
    pub kind: &'static str,
    pub summary: String,
    pub project: Option<String>,
    pub session: Option<String>,
    pub agent: Option<String>,
    /// The session that acted (the window this runs in), when one did.
    pub actor: Option<String>,
    /// `blocked` or `failed` for a kept failure; `ok` when empty.
    pub status: &'static str,
    /// The receipt's `decisions`, each as `decision_entries` gives it.
    pub decisions: Vec<Value>,
    pub inputs: Value,
    pub outputs: Value,
    /// Its list price in US dollars.
    pub cost: Option<Value>,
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

/// receipts/command.ts `receiptText`: `text` with key values redacted, cut to 80 characters,
/// and the command line with that word shortened to it, each word's key values redacted as
/// `redactCommand` does.
pub fn receipt_text(text: &str, secrets: &[String]) -> Option<(String, Vec<String>)> {
    let short: String = crate::redact::text(text, secrets)
        .chars()
        .take(80)
        .collect();
    let argv = crate::dispatch::argv()?
        .into_iter()
        .map(|word| {
            if !text.is_empty() && (word == text || word.ends_with(&format!("={text}"))) {
                format!("{}{short}", &word[..word.len() - text.len()])
            } else {
                word
            }
        })
        .map(|word| crate::redact::text(&word, secrets))
        .collect();
    Some((short, argv))
}

/// `acceptsMesaWrites`: a vault folder Obsidian opened, or one `mesa vault init` made.
pub fn accepts_mesa_writes(vault: &Path) -> Option<bool> {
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

/// Whether `record` will answer for `call`: a profile whose vault (or its want of one) this
/// port can judge.
pub fn ready(call: &crate::dispatch::Call) -> Option<()> {
    vault_for(call).map(|_| ())
}

/// The recorder's `succeeded` for a kept action of `call`: `kept` in the vault `vault_for` finds.
pub fn record(call: &crate::dispatch::Call, action: Action) -> Option<(Value, Option<String>)> {
    let vault = vault_for(call)?;
    let profile = crate::profile::name(call)?;
    Some(kept(vault, &profile, &crate::dispatch::argv()?, action))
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
    Some(write_kept(vault, profile, argv, action, ms)?.0)
}

/// `write`, with the frontmatter and summary written, for a later `rewrite`.
pub fn write_kept(
    vault: &Path,
    profile: &str,
    argv: &[String],
    action: Action,
    ms: i64,
) -> Option<(Value, Map<String, Value>, String)> {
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
    if let Some(session) = &action.session {
        fields.insert("session".into(), json!(session));
    }
    if let Some(actor) = &action.actor {
        fields.insert("actor".into(), json!(actor));
    }
    if let Some(agent) = &action.agent {
        fields.insert("agent".into(), json!(agent));
    }
    fields.insert("started".into(), json!(started));
    let status = if action.status.is_empty() {
        "ok"
    } else {
        action.status
    };
    fields.insert("status".into(), json!(status));
    fields.insert("command".into(), json!(command(argv)));
    fields.insert("decisions".into(), Value::Array(action.decisions));
    fields.insert("inputs".into(), action.inputs);
    fields.insert("outputs".into(), action.outputs);
    if let Some(cost) = action.cost {
        fields.insert("cost".into(), cost);
    }
    let text = note_text(&fields, &action.summary)?;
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
    Some((json!({"id": id, "path": path}), fields, action.summary))
}

/// A receipt note's text (serializeNote): its frontmatter, its summary, no details.
fn note_text(fields: &Map<String, Value>, summary: &str) -> Option<String> {
    let frontmatter = crate::yaml_out::document(&Value::Object(fields.clone()), None)?;
    Some(format!(
        "---\n{frontmatter}---\n{summary}\n\n## Details\n\nNone.\n"
    ))
}

/// `updateNote` of a receipt this mesa wrote (receipts/store.ts `updateSessionReceipt`), under the
/// vault lock: `fields` rewritten in ReceiptSchema's order, `updated` stamped now.
pub fn rewrite(
    vault: &Path,
    path: &str,
    mut fields: Map<String, Value>,
    summary: &str,
) -> Option<()> {
    const ORDER: [&str; 19] = [
        "created",
        "updated",
        "source",
        "type",
        "kind",
        "id",
        "profile",
        "project",
        "session",
        "actor",
        "agent",
        "started",
        "ended",
        "status",
        "command",
        "decisions",
        "inputs",
        "outputs",
        "cost",
    ];
    fields.insert("updated".into(), json!(note_time(crate::state::now_ms())?));
    let ordered: Map<String, Value> = ORDER
        .iter()
        .filter_map(|k| Some(((*k).to_owned(), fields.get(*k)?.clone())))
        .collect();
    let text = note_text(&ordered, summary)?;
    crate::daily::under_lock(vault, || {
        crate::state::write_atomic(&vault.join(path), text.as_bytes(), 0o666)
    })
}

/// Where a kept action's receipt goes (recorder.ts `write`'s first checks), settled before the
/// action runs: the vault, or the warning that says none is written; `None` for the original.
pub fn vault_for(call: &crate::dispatch::Call) -> Option<Result<std::path::PathBuf, String>> {
    let config = crate::config::open(call)?.ok()?;
    let Some(vault) = config["vault"].as_str().filter(|v| !v.is_empty()) else {
        return Some(Err("no receipt: the profile has no vault yet".into()));
    };
    if !accepts_mesa_writes(Path::new(vault))? {
        return Some(Err(format!(
            "no receipt: {vault} is not a vault; run mesa vault init"
        )));
    }
    Some(Ok(std::path::PathBuf::from(vault)))
}

/// recorder.ts `succeeded`'s write once the action is done: the receipt's `{id, path}` (or
/// null) and the warning when there is none. It never fails the action.
pub fn kept(
    vault: Result<std::path::PathBuf, String>,
    profile: &str,
    argv: &[String],
    action: Action,
) -> (Value, Option<String>) {
    match vault {
        Err(warning) => (Value::Null, Some(warning)),
        Ok(vault) => match write(&vault, profile, argv, action, crate::state::now_ms()) {
            Some(receipt) => (receipt, None),
            None => (
                Value::Null,
                Some("no receipt: the receipt could not be written".into()),
            ),
        },
    }
}

/// schema.ts `decisionEntries` of a Decision with no key value in its labels: one entry per
/// answer, its question's id as `question`, its numbers to 6 decimals (`sixDecimals`), with the
/// backend, in ReceiptSchema's order.
pub fn decision_entries(decision: &Value) -> Vec<Value> {
    fn six(v: &Value) -> Value {
        match v {
            Value::Number(n) => {
                crate::js_json::number((n.as_f64().unwrap_or(0.0) * 1e6 + 0.5).floor() / 1e6)
            }
            Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), six(v))).collect()),
            other => other.clone(),
        }
    }
    let backend = &decision["backend"];
    decision["answers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| {
            let mut entry = Map::new();
            entry.insert("question".into(), a["id"].clone());
            for (k, v) in a
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| *k != "id")
            {
                entry.insert(k.clone(), six(v));
            }
            entry.insert("backend".into(), backend.clone());
            Value::Object(entry)
        })
        .collect()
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
