//! `vault health` (vault/health.ts `vaultHealth`): the knowledge notes and index.md of the
//! inventory, each read for its frontmatter and its links (vault_links.rs), with what is broken,
//! ambiguous, orphaned or missing its project. An item the inventory leaves to the original (a
//! link, frontmatter yaml.rs does not read, a carriage return), a note that is not UTF-8, or paths
//! the findings' order would compare outside printable ASCII go to the original.

use std::collections::HashSet;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::say_data;
use crate::vault_links::{Resolution, resolve_links};

const LIMITATIONS: [&str; 3] = [
    "Checks Markdown knowledge notes and index.md; raw inputs, receipts, daily notes and layout instructions are excluded.",
    "Link targets are checked at file level; heading and block fragments, Canvas and Bases contents are not checked.",
    "Semantic contradictions, evidence quality and factual freshness are not checked. Findings are advisory; no files are changed.",
];

struct Finding {
    kind: &'static str,
    path: String,
    line: Option<usize>,
    column: Option<usize>,
    target: Option<String>,
    candidates: Option<Vec<String>>,
    message: String,
}

impl Finding {
    fn new(kind: &'static str, path: &str, message: &str) -> Self {
        Finding {
            kind,
            path: path.to_owned(),
            line: None,
            column: None,
            target: None,
            candidates: None,
            message: message.to_owned(),
        }
    }

    fn json(&self) -> Value {
        let mut f = Map::new();
        f.insert("kind".into(), json!(self.kind));
        f.insert("path".into(), json!(self.path));
        if let Some(line) = self.line {
            f.insert("line".into(), json!(line));
        }
        if let Some(column) = self.column {
            f.insert("column".into(), json!(column));
        }
        if let Some(target) = &self.target {
            f.insert("target".into(), json!(target));
        }
        if let Some(candidates) = &self.candidates {
            f.insert("candidates".into(), json!(candidates));
        }
        f.insert("message".into(), json!(self.message));
        Value::Object(f)
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let vault = config["vault"].as_str()?;
    if let Err(code) = crate::vault_scope::require_folder(json, vault) {
        return Some(code);
    }
    let items = crate::vault_list::inventory(vault)?;
    let text_of =
        |i: &Map<String, Value>, k: &str| i.get(k).and_then(Value::as_str).map(str::to_owned);
    let paths: Vec<String> = items.iter().filter_map(|i| text_of(i, "path")).collect();
    let index = crate::vault_links::index(&paths.iter().map(String::as_str).collect::<Vec<_>>());
    let mut findings = Vec::new();
    let mut incoming = HashSet::new();
    let mut notes = Vec::new();
    let mut checked = 0;
    for item in &items {
        let (path, category) = (text_of(item, "path")?, text_of(item, "category")?);
        let project = text_of(item, "project");
        let knowledge = item["kind"] == "markdown"
            && ["wiki", "projects", "user", "index"].contains(&category.as_str());
        if !knowledge {
            continue;
        }
        let text = std::fs::read_to_string(std::path::Path::new(vault).join(&path)).ok()?;
        checked += 1;
        let Some((body, offset)) = note(&text)? else {
            let mut f = Finding::new(
                "invalid-frontmatter",
                &path,
                "Frontmatter must be a YAML mapping between complete --- fences.",
            );
            f.line = Some(1);
            findings.push(f);
            continue;
        };
        if category != "index" {
            notes.push((path.clone(), project.clone()));
        }
        if category == "wiki"
            && project
                .as_deref()
                .is_none_or(|p| crate::vault_links::js_trim(p).is_empty())
        {
            findings.push(Finding::new(
                "missing-project",
                &path,
                "No project association; project context omits this note. This may be intentional for shared knowledge.",
            ));
        }
        for link in resolve_links(&index, &path, body)? {
            let candidates = match link.resolution {
                Resolution::Resolved(to) => {
                    if to != path {
                        incoming.insert(to);
                    }
                    continue;
                }
                Resolution::Broken => None,
                Resolution::Ambiguous(c) => Some(c),
            };
            let before = &body[..link.start];
            let line_start = before.rfind('\n').map_or(0, |n| n + 1);
            let mut f = Finding::new(
                match (&candidates, category.as_str()) {
                    (Some(_), _) => "ambiguous-link",
                    (None, "index") => "stale-index",
                    (None, _) => "broken-link",
                },
                &path,
                &match &candidates {
                    Some(c) => {
                        format!("Link {} has multiple targets: {}.", link.text, c.join(", "))
                    }
                    None => format!("Link {} has no target in the vault inventory.", link.text),
                },
            );
            f.line = Some(offset + before.matches('\n').count() + 1);
            f.column = Some(before[line_start..].encode_utf16().count() + 1);
            f.target = Some(link.target);
            f.candidates = candidates;
            findings.push(f);
        }
    }
    for (path, project) in notes {
        let hub = project.map(|p| format!("projects/{p}.md"));
        if incoming.contains(&path) || hub.as_ref() == Some(&path) {
            continue;
        }
        findings.push(Finding::new(
            "orphan-note",
            &path,
            "No incoming link from another knowledge note or index. This may be intentional.",
        ));
    }
    // localeCompare on paths: printable ASCII only (collate.rs), checked before sorting.
    if findings.len() > 1 {
        for f in &findings {
            crate::collate::locale_cmp(&f.path, &f.path)?;
        }
    }
    findings.sort_by(|a, b| {
        crate::collate::locale_cmp(&a.path, &b.path)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.line.unwrap_or(0).cmp(&b.line.unwrap_or(0)))
            .then(crate::collate::locale_cmp(a.kind, b.kind).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut lines = vec![format!(
        "{} findings in {checked} checked Markdown files",
        findings.len()
    )];
    lines.extend(findings.iter().map(|f| {
        let at = f.line.map_or(String::new(), |l| format!(":{l}"));
        format!("{}{at} [{}] {}", f.path, f.kind, f.message)
    }));
    lines.extend(LIMITATIONS.iter().map(|l| l.to_string()));
    let data = json!({
        "vault": vault,
        "checked": checked,
        "findings": findings.iter().map(Finding::json).collect::<Vec<_>>(),
        "limitations": LIMITATIONS,
    });
    Some(say_data(json, &data, &lines.join("\n")))
}

/// `parseNote` and the mapping check: `Some(Some((body, lines before it)))` for a note whose
/// frontmatter is a mapping or none, `Some(None)` for invalid frontmatter, `None` for the
/// original (a carriage return, YAML yaml.rs leaves to it).
fn note(text: &str) -> Option<Option<(&str, usize)>> {
    if text.contains('\r') {
        return None;
    }
    if !text.starts_with("---\n") {
        return Some(Some((text, 0)));
    }
    let Some(at) = text[3..].find("\n---\n") else {
        // Opening fence, no closing one: the body is the whole text.
        return Some(None);
    };
    let yaml = &text[4..3 + at + 1];
    let mapping = yaml.chars().all(|c| c == ' ' || c == '\n')
        || matches!(crate::yaml::parse(yaml)?, Value::Object(_) | Value::Null);
    let body = &text[3 + at + 5..];
    let offset = text[..text.len() - body.len()].matches('\n').count();
    Some(mapping.then_some((body, offset)))
}
