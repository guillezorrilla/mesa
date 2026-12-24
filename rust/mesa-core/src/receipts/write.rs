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
    Some(crate::shared::local_time::at(ms)?.minute())
}

/// `redactCommand(argv)` with no key values: `mesa` and each word, quoted as JSON unless plain,
/// `***` after a `keys` path and for a share link's key.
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
            crate::sessions::share::link::hidden(word)
        } else {
            json!(crate::sessions::share::link::hidden(word)).to_string()
        });
    }
    words.join(" ")
}

/// receipts/command.ts `receiptText`: `text` with key values redacted, cut to 80 characters,
/// and the command line with that word shortened to it, each word's key values redacted as
/// `redactCommand` does.
pub fn receipt_text(text: &str, secrets: &[String]) -> Option<(String, Vec<String>)> {
    let short: String = crate::shared::text::redact::text(text, secrets)
        .chars()
        .take(80)
        .collect();
    let argv = crate::cli::dispatch::argv()?
        .into_iter()
        .map(|word| {
            if !text.is_empty() && (word == text || word.ends_with(&format!("={text}"))) {
                format!("{}{short}", &word[..word.len() - text.len()])
            } else {
                word
            }
        })
        .map(|word| crate::shared::text::redact::text(&word, secrets))
        .collect();
    Some((short, argv))
}

/// `acceptsMesaWrites`: a vault folder Obsidian opened, or one `mesa vault init` made.
pub fn accepts_mesa_writes(vault: &Path) -> Option<bool> {
    let meta = fs::symlink_metadata(vault).ok()?;
    Some((meta.is_dir() && vault.join(".obsidian").exists()) || mesas_own(vault)?)
}

/// Whether the folder holds nobody's files: it is empty, or Mesa started it. That Obsidian opened it says
/// nothing about whose notes are in it.
pub fn mesas_own(vault: &Path) -> Option<bool> {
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
        .filter(|n| n != ".DS_Store" && n != ".mesa" && n != ".obsidian")
        .collect();
    if entries.is_empty() {
        return Some(true);
    }
    if !entries.iter().any(|n| n == "log.md") {
        // A vault Mesa started, holding nothing but receipts.
        return if entries == ["receipts"] {
            receipts_only(&vault.join("receipts"))
        } else {
            Some(false)
        };
    }
    let log = fs::read_to_string(vault.join("log.md")).ok()?;
    let first = log.split('\n').next().unwrap_or_default();
    Some(first.starts_with("- ") && first.ends_with(" vault initialised by mesa"))
}

/// `receiptsOnly`: every file at any depth named as a receipt is; `None` for a folder that does
/// not open.
fn receipts_only(dir: &Path) -> Option<bool> {
    for entry in fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let kind = entry.file_type().ok()?;
        let name = entry.file_name().into_string().ok()?;
        let fits = if kind.is_dir() {
            receipts_only(&entry.path())?
        } else {
            !kind.is_file() || crate::receipts::store::key(&name).is_some()
        };
        if !fits {
            return Some(false);
        }
    }
    Some(true)
}

/// Whether `record` will answer for `call`: a profile whose vault (or its want of one) this
/// port can judge.
pub fn ready(call: &crate::cli::dispatch::Call) -> Option<()> {
    vault_for(call).map(|_| ())
}

/// The recorder's `succeeded` for a kept action of `call`: `kept` in the vault `vault_for` finds.
pub fn record(
    call: &crate::cli::dispatch::Call,
    action: Action,
) -> Option<(Value, Option<String>)> {
    let vault = vault_for(call)?;
    let profile = crate::profile::context::current(call);
    Some(kept(
        vault,
        &profile,
        &crate::cli::dispatch::argv()?,
        action,
    ))
}

/// What `record` gave, with another warning beside its own.
pub fn also(
    (receipt, warning): (Value, Option<String>),
    more: Option<String>,
) -> (Value, Option<String>) {
    let all: Vec<String> = warning.into_iter().chain(more).collect();
    (receipt, (!all.is_empty()).then(|| all.join("; ")))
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
    crate::cli::output::say_data(json, &data, &text)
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
    let utc = crate::shared::state::iso(ms);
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
    if !action.kind.is_empty() {
        fields.insert("kind".into(), json!(action.kind));
    }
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
    crate::audit::who::now().stamp(&mut fields);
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
    let temp = file.with_file_name(format!(".{id}.{}.tmp", crate::shared::state::uuid()?));
    fs::write(&temp, &text).ok()?;
    let linked = fs::hard_link(&temp, &file);
    let _ = fs::remove_file(&temp);
    linked.ok()?;
    append_log(
        vault,
        &crate::receipts::store::log_line(&action.summary, &path),
        ms,
    )?;
    Some(json!({"id": id, "path": path}))
}

/// A receipt note's text (serializeNote): its frontmatter, its summary, no details.
fn note_text(fields: &Map<String, Value>, summary: &str) -> Option<String> {
    let frontmatter = crate::shared::formats::yaml::write(&Value::Object(fields.clone()), None);
    Some(format!(
        "---\n{frontmatter}---\n{summary}\n\n## Details\n\nNone.\n"
    ))
}

/// Where a kept action's receipt goes (recorder.ts `write`'s first checks), settled before the
/// action runs: the vault, or the warning that says none is written; `None` for the original.
pub fn vault_for(call: &crate::cli::dispatch::Call) -> Option<Result<std::path::PathBuf, String>> {
    let config = crate::profile::config::loaded(call).ok()?;
    vault_of(Some(&config))
}

/// `vault_for` over a config that may be missing (configIfAny): none, no vault.
pub fn vault_of(config: Option<&Value>) -> Option<Result<std::path::PathBuf, String>> {
    let vault = config
        .and_then(|c| c["vault"].as_str())
        .filter(|v| !v.is_empty());
    let Some(vault) = vault else {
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
        Ok(vault) => match write(
            &vault,
            profile,
            argv,
            action,
            crate::shared::state::now_ms(),
        ) {
            Some(receipt) => (receipt, None),
            None => (
                Value::Null,
                Some("no receipt: the receipt could not be written".into()),
            ),
        },
    }
}

/// `record`, an action that cannot be recorded at all warned of as one whose write failed.
pub(crate) fn record_or_warn(
    call: &crate::cli::dispatch::Call,
    action: Action,
) -> (Value, Option<String>) {
    record(call, action).unwrap_or_else(|| {
        let warning = "no receipt: the receipt could not be written";
        (Value::Null, Some(warning.to_owned()))
    })
}

/// schema.ts `decisionEntries` of a Decision with no key value in its labels.
pub fn decision_entries(decision: &Value) -> Vec<Value> {
    decision_entries_with(decision, &|t: &str| t.to_owned())
}

/// `redactedLabels`: each label redacted, kept distinct with ` (2)`, ` (3)`...
fn redacted_labels(labels: &[&str], redact: &dyn Fn(&str) -> String) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for label in labels {
        let clean = redact(label);
        let mut unique = clean.clone();
        let mut n = 2;
        while out.iter().any(|(_, u)| *u == unique) {
            unique = format!("{clean} ({n})");
            n += 1;
        }
        // A Map keeps a repeated label's first place and its last value.
        match out.iter_mut().find(|(l, _)| l == label) {
            Some(slot) => slot.1 = unique,
            None => out.push(((*label).to_owned(), unique)),
        }
    }
    out
}

/// schema.ts `decisionEntries(decision, redact)`: one entry per answer, its question's id as
/// `question`, its numbers to 6 decimals (`sixDecimals`), its labels redacted and kept distinct,
/// with the backend, in ReceiptSchema's order.
pub fn decision_entries_with(decision: &Value, redact: &dyn Fn(&str) -> String) -> Vec<Value> {
    fn six(v: &Value) -> Value {
        match v {
            Value::Number(n) => crate::shared::formats::js_json::number(
                (n.as_f64().unwrap_or(0.0) * 1e6 + 0.5).floor() / 1e6,
            ),
            Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), six(v))).collect()),
            other => other.clone(),
        }
    }
    let find = |labels: &[(String, String)], l: &str| {
        labels
            .iter()
            .find(|(k, _)| k == l)
            .map_or_else(|| redact(l), |(_, v)| v.clone())
    };
    let backend = &decision["backend"];
    let answers: Vec<&Value> = decision["answers"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let ids: Vec<&str> = answers
        .iter()
        .map(|a| a["id"].as_str().unwrap_or_default())
        .collect();
    let questions = redacted_labels(&ids, redact);
    answers
        .iter()
        .map(|a| {
            let names: Vec<&str> = a["probabilities"]
                .as_object()
                .map(|m| m.keys().map(String::as_str).collect())
                .unwrap_or_default();
            let labels = redacted_labels(&names, redact);
            let mut entry = Map::new();
            entry.insert(
                "question".into(),
                json!(find(&questions, a["id"].as_str().unwrap_or_default())),
            );
            for (k, v) in a
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| *k != "id")
            {
                let v = match (k.as_str(), v) {
                    ("probabilities", Value::Object(m)) => {
                        Value::Object(m.iter().map(|(l, p)| (find(&labels, l), six(p))).collect())
                    }
                    ("answer", Value::String(s)) if a["kind"] == "Choice" => {
                        json!(find(&labels, s))
                    }
                    _ => six(v),
                };
                entry.insert(k.clone(), v);
            }
            entry.insert("backend".into(), backend.clone());
            Value::Object(entry)
        })
        .collect()
}

/// `restoreLogLine`: the log.md line of the receipt at `path` saying `summary`, appended at `ms`
/// unless log.md has it already.
pub fn restore_log_line(vault: &Path, summary: &str, path: &str, ms: i64) -> Option<()> {
    let line =
        crate::shared::text::one_line::one_line(&crate::receipts::store::log_line(summary, path));
    if fs::read_to_string(vault.join("log.md"))
        .ok()?
        .contains(&line)
    {
        return Some(());
    }
    append_log(vault, &line, ms)
}

/// `appendLog`: `- <ISO> <line>` added to log.md in one write, after a newline if it lacks one.
pub fn append_log(vault: &Path, line: &str, ms: i64) -> Option<()> {
    use std::io::Write;
    let text = crate::shared::text::one_line::one_line(line);
    let log = vault.join("log.md");
    let previous = fs::read(&log).ok()?;
    let separator = if previous.last().is_some_and(|b| *b != b'\n') {
        "\n"
    } else {
        ""
    };
    let entry = format!("{separator}- {} {text}\n", crate::shared::state::iso(ms));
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
