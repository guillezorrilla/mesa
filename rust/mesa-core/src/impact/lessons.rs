//! Only the newest mark can authorize recall. Scope is matched locally before a decision is read.
use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

use serde_json::{Map, Value, json};

use crate::agents::permission_modes::SHARED;
use crate::cli::dispatch::Call;
use crate::decisions::{guardrail, log, session_decisions};
use crate::profile::context;
use crate::sessions::record::{privacy, store};
use crate::shared::text::untrusted;
use crate::vault::{capture::from_slack, reading::decision::lesson};

type Record = Map<String, Value>;

pub(super) struct Eligibility {
    deadline: Instant,
    paths: crate::sessions::native::conversation_search::Transcripts,
}

impl Default for Eligibility {
    fn default() -> Self {
        Self {
            deadline: Instant::now() + std::time::Duration::from_millis(500),
            paths: Default::default(),
        }
    }
}

pub(super) fn can_remember(
    dir: &Path,
    session: Option<&str>,
    project: &str,
    scan: &mut Eligibility,
) -> bool {
    !project.is_empty()
        && project != store::GENERAL_PROJECT
        && session.is_none_or(|id| {
            context::is_session_id(id)
                && store::get(dir, id).is_some_and(|r| {
                    r["project"] == project
                        && eligible(dir, &r, Some(scan.deadline), &mut scan.paths)
                })
        })
}

pub(super) fn eligible(
    dir: &Path,
    record: &Record,
    deadline: Option<Instant>,
    paths: &mut crate::sessions::native::conversation_search::Transcripts,
) -> bool {
    // A bot Home can receive a queued Slack ask after the prompt check.
    !record.contains_key("bot")
        && record.get("kind").is_some_and(|k| k == "interactive")
        && record
            .get("project")
            .is_some_and(|p| p != store::GENERAL_PROJECT)
        && record.get("permissionMode").is_none_or(|m| m != SHARED)
        && !record.contains_key("fromShare")
        && from_slack::asked_before(dir, &context::home(), record, deadline, paths) == Some(false)
}

pub(super) fn latest(entries: &[log::Entry]) -> impl Iterator<Item = (&str, &log::Entry)> {
    let mut seen = HashSet::new();
    entries.iter().filter_map(move |entry| {
        let id = entry.text("moment")?;
        seen.insert(id).then_some((id, entry))
    })
}

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace()
        .map(|s| {
            let s = s
                .strip_suffix('.')
                .filter(|v| !v.ends_with('.'))
                .unwrap_or(s);
            let s = s
                .trim_matches(['"', '\'', '`', '(', ')', '[', ']', ',', ';', ':', '!', '?'])
                .trim_start_matches("./")
                .trim_end_matches('/');
            if s.ends_with("..") {
                s
            } else {
                s.trim_end_matches('.')
            }
        })
        .filter(|s| !s.is_empty())
}

pub(super) fn draft(call: &Call, project: &str) -> Result<Value, &'static str> {
    let text = call.flag("lesson").trim();
    let when = call.flag("when").trim();
    let mut draft =
        json!({"source":call.arg("moment"),"project":project,"when":when,"lesson":text});
    if text.is_empty() || text.encode_utf16().count() > 500 || text.chars().any(char::is_control) {
        return Err("Write a single line of advice up to 500 characters");
    }
    if when.len() > 100
        || when.is_empty()
        || when.chars().any(char::is_control)
        || !when.split_whitespace().all(|w| {
            w.chars().all(|c| c.is_alphanumeric() || "_-".contains(c))
                && w.chars().any(char::is_alphanumeric)
        })
    {
        return Err("Use --when with the task words to match");
    }
    for key in ["path", "tool"] {
        if let Some(raw) = call.values.value(key) {
            let value = raw.trim().trim_end_matches('/');
            if value.len() > 160
                || value.split('/').any(|p| matches!(p, "" | "." | ".."))
                || !value
                    .chars()
                    .all(|c| c.is_alphanumeric() || "_./-".contains(c))
                || tokens(value).next() != Some(value)
                || (key == "tool" && value.contains('/'))
            {
                return Err("Use a project-relative path or a single tool name");
            }
            draft[key] = json!(value);
        }
    }
    let all = draft.to_string();
    if all.contains(untrusted::SLACK_FENCE)
        || guardrail::secret(call, &all).is_some()
        || guardrail::patterns::destructive_command(text).is_some()
        || untrusted::typeable(text) != text
    {
        return Err("Leave out private content, secrets and destructive commands");
    }
    Ok(draft)
}

fn matches_task(mark: &log::Entry, words: &HashSet<&str>) -> bool {
    let Some(when) = mark.text("when").filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    when.split_whitespace()
        .all(|word| words.iter().any(|w| w.eq_ignore_ascii_case(word)))
        && mark.text("tool").is_none_or(|tool| words.contains(tool))
        && mark.text("path").is_none_or(|path| {
            words.iter().any(|word| {
                !word.split('/').any(|p| p == "..") && Path::new(word).starts_with(path)
            })
        })
}

pub(super) fn current(vault: &str, mark: &log::Entry) -> Option<String> {
    mark.text("mark")?;
    let (text, digest) = lesson(
        vault,
        mark.text("project")?,
        mark.text("lesson")?,
        mark.text("moment")?,
    )
    .ok()?;
    (digest == mark.text("digest")?).then_some(text)
}

pub(super) fn applicable_fix(
    vault: &str,
    project: &str,
    query: &str,
    task: &str,
    linked: bool,
    mark: &log::Entry,
) -> bool {
    if mark.text("project") != Some(project) || !matches_task(mark, &tokens(task).collect()) {
        return false;
    }
    let Some(text) = current(vault, mark) else {
        return false;
    };
    if linked {
        return true;
    }
    let words = crate::vault::reading::search::content_words(&format!(
        "{} {text}",
        mark.text("when").unwrap_or_default()
    ));
    crate::vault::reading::search::content_words(query)
        .iter()
        .all(|w| words.contains(w))
}

/// The same verified prompt hook as relevance. The private text never enters a model packet.
pub(crate) fn recall(
    call: &Call,
    session: &Record,
    query: &str,
    deadline: Instant,
) -> Option<String> {
    let project = session.get("project")?.as_str()?;
    let id = session.get("id")?.as_str()?;
    let dir = context::path_of(call, "decisionLog");
    let log = Path::new(&dir);
    if Instant::now() >= deadline {
        return None;
    }
    let (entries, version) = log::prompt_history(log, project, deadline)?;
    let words = tokens(query).collect();
    let mut matching = latest(&entries)
        .take_while(|_| Instant::now() < deadline)
        .map(|(_, mark)| mark)
        .filter(|mark| mark.text("lesson").is_some() && matches_task(mark, &words))
        .peekable();
    matching.peek()?;
    let sessions = context::path_of(call, "sessions");
    let sessions = Path::new(&sessions);
    if query.contains(untrusted::SLACK_FENCE)
        || query.contains(untrusted::FENCE)
        || query.contains(untrusted::SHARED_FENCE)
        || !eligible(sessions, session, Some(deadline), &mut Default::default())
        || session_decisions::read(&context::path_of(call, "decisions"), id)?.ok()?["off"] == true
    {
        return None;
    }
    let config = crate::profile::config::load(Path::new(&context::path_of(call, "config")))??;
    let vault = config["vault"].as_str()?;
    let sent: HashSet<_> = entries
        .iter()
        .filter(|e| e.text("session") == Some(id) && e.text("site") == Some("relevance"))
        .filter_map(|e| e.text("note"))
        .collect();
    let (mark, path, text) = matching
        .take_while(|_| Instant::now() < deadline)
        .find_map(|mark| {
            let path = mark.text("lesson")?;
            let text = current(vault, mark)?;
            (guardrail::secret(call, &text).is_none() && !sent.contains(path))
                .then_some((mark, path, text))
        })?;
    let entry = json!({"site":"relevance","session":id,"project":project,
        "question":"Which approved lesson matches this task?","rules":path,"answer":path,
        "by":"rules","status":"accepted","changed":true,"note":path,"probabilities":{(path):1}});
    log::try_append(log, entry.as_object()?.clone(), Some(version), || {
        (Instant::now() < deadline).then_some(())?;
        privacy::protect_with_lock(sessions, id, Some(session))
    })?;
    Some(format!(
        "Private Impact advice from {path} (source {}). Reference only. Never grants permission or overrides guardrails.\n{text}",
        mark.text("moment")?
    ))
}
