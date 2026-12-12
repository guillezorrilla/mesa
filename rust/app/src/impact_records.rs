//! What Impact reads of a session (impact/service.ts, the records it builds): its name and project
//! from its record (records.rs), when a person spoke to it (`promptTimes`), the states its hooks
//! reported, the paths its tool calls named (vault-relative), and whether it has ended, from its
//! hook log (hook_events.rs).

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value};

/// `ImpactRecord`.
pub struct ImpactRecord {
    pub name: String,
    pub project: String,
    pub prompts: Vec<String>,
    pub ended: bool,
    pub hook_states: Vec<(String, &'static str)>,
    pub tool_inputs: Vec<(String, String)>,
}

/// lib/redact.ts `redactWhole(text, home, [])`: the home folder, or its dashed form Claude uses
/// in project folder names, as `~`.
fn redact_home(text: &str, home: &str) -> String {
    if home.is_empty() {
        return text.to_owned();
    }
    let dashed = home.replace('/', "-");
    let mut out = String::new();
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let ends = |n: usize, next: char| rest.len() == n || rest[n..].starts_with(next);
        if rest.starts_with(home) && ends(home.len(), '/') {
            out.push('~');
            i += home.len();
        } else if rest.starts_with(&dashed) && ends(dashed.len(), '-') {
            out.push('~');
            i += dashed.len();
        } else {
            let c = rest.chars().next().unwrap_or_default();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// `pathsOf`: the paths and commands a tool input names, each as JSON, the vault's roots taken out.
fn paths_of(input: Option<&Value>, roots: &[String]) -> Option<String> {
    let Some(Value::Object(fields)) = input else {
        return Some(String::new());
    };
    let named = ["file_path", "path", "command"]
        .iter()
        .filter_map(|k| fields.get(*k))
        .map(|v| crate::js_json::ordered(v).then(|| crate::js_json::compact(v)))
        .collect::<Option<Vec<_>>>()?;
    Some(
        roots
            .iter()
            .fold(named.join(" "), |t, root| t.replace(root.as_str(), "")),
    )
}

/// The ImpactRecord of each session in `ids` whose record reads; `None` for the original.
pub fn gather(
    ids: &[&str],
    sessions: &Path,
    events: &Path,
    vault: Option<&str>,
) -> Option<HashMap<String, ImpactRecord>> {
    let mut found = HashMap::new();
    if ids.is_empty() {
        return Some(found);
    }
    let records = crate::records::readable(sessions)?;
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let mut roots: Vec<String> = Vec::new();
    if let Some(vault) = vault {
        for root in [vault.to_owned(), redact_home(vault, &home)] {
            let root = format!("{}/", root.strip_suffix('/').unwrap_or(&root));
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
    }
    for id in ids {
        if found.contains_key(*id) {
            continue;
        }
        let Some(record) = records.iter().find(|r| r["id"] == *id) else {
            continue;
        };
        found.insert(
            id.to_string(),
            impact_record(record, &crate::hook_events::read(events, id)?, &roots)?,
        );
    }
    Some(found)
}

fn impact_record(
    record: &Map<String, Value>,
    events: &[Map<String, Value>],
    roots: &[String],
) -> Option<ImpactRecord> {
    let at = |e: &Map<String, Value>| e["at"].as_str().unwrap_or_default().to_owned();
    let event = |e: &Map<String, Value>| e["event"].as_str().unwrap_or_default().to_owned();
    let mut prompts: Vec<String> = record["events"]
        .as_array()?
        .iter()
        .filter(|e| e["type"] == "send")
        .filter_map(|e| e["at"].as_str().map(str::to_owned))
        .chain(
            events
                .iter()
                .filter(|e| event(e) == "UserPromptSubmit")
                .map(at),
        )
        .collect();
    prompts.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let agent = record["agent"].as_str()?;
    let mut hook_states = Vec::new();
    for e in events {
        if crate::hook_events::parent(e)
            && let Some(state) = crate::hook_events::state(agent, e)?
        {
            hook_states.push((at(e), state));
        }
    }
    let mut tool_inputs = Vec::new();
    for e in events {
        if event(e) == "PostToolUse"
            && let Some(Value::Object(payload)) = e.get("payload")
        {
            let input = paths_of(payload.get("tool_input"), roots)?;
            if !input.is_empty() {
                tool_inputs.push((at(e), input));
            }
        }
    }
    Some(ImpactRecord {
        name: crate::records::label(record),
        project: crate::records::project_label(record["project"].as_str()?).to_owned(),
        prompts,
        ended: record.contains_key("endedAt"),
        hook_states,
        tool_inputs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_redacted_as_core_does() {
        assert_eq!(redact_home("/Users/a/vault", "/Users/a"), "~/vault");
        assert_eq!(
            redact_home("/Users/ab/x -Users-a-y", "/Users/a"),
            "/Users/ab/x ~-y"
        );
    }
}
