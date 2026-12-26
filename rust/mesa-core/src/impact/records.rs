//! What Impact reads of a session (impact/service.ts, the records it builds): its name and project
//! from its record (sessions/record/store.rs), when a person spoke to it (`promptTimes`), the states its hooks
//! reported, the paths its tool calls named (vault-relative), and whether it has ended, from its
//! hook log (hooks/events.rs).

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

/// `pathsOf`: the paths and commands a tool input names, each as JSON, the vault's roots taken out.
fn paths_of(input: Option<&Value>, roots: &[String]) -> Option<String> {
    let Some(Value::Object(fields)) = input else {
        return Some(String::new());
    };
    let named = ["file_path", "path", "command"]
        .iter()
        .filter_map(|k| fields.get(*k))
        .map(|v| {
            crate::shared::formats::js_json::ordered(v)
                .then(|| crate::shared::formats::js_json::compact(v))
        })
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
    let records = crate::sessions::record::store::readable(sessions)?;
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let mut roots: Vec<String> = Vec::new();
    if let Some(vault) = vault {
        for root in [
            vault.to_owned(),
            crate::shared::text::redact::home(vault, &home),
        ] {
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
            impact_record(record, &crate::hooks::events::read(events, id)?, &roots)?,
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
    let mut prompts: Vec<String> = record
        .get("events")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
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
        if crate::hooks::events::parent(e)
            && let Some(state) = crate::hooks::events::state(agent, e)?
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
        name: crate::sessions::record::store::label(record),
        project: crate::sessions::record::store::project_label(record["project"].as_str()?)
            .to_owned(),
        prompts,
        ended: record.contains_key("endedAt"),
        hook_states,
        tool_inputs,
    })
}
