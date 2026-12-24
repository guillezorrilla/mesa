//! `vault health` (vault/health.ts `vaultHealth`): the knowledge notes and index.md of the
//! inventory, each read for its frontmatter and its links (vault/reading/links.rs), with what is broken,
//! ambiguous, orphaned or missing its project. A note that does not read is core's error.

use std::collections::HashSet;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::vault::reading::links::{Resolution, resolve_links};

const LIMITATIONS: [&str; 3] = [
    "Checks Markdown knowledge notes and index.md; raw inputs, receipts, daily notes, archived notes and layout instructions are excluded.",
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
    Some(health(call).unwrap_or_else(|code| code))
}

fn health(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let broken = |what: String| Failure::internal(format!("{what} does not read")).answer(json);
    let config = crate::profile::config::loaded(call)?;
    let vault = config["vault"].as_str().unwrap_or_default();
    crate::vault::scope::require_folder(json, vault)?;
    let items = crate::vault::reading::list::inventory(vault)
        .ok_or_else(|| broken(format!("the inventory of {vault}")))?;
    let text_of =
        |i: &Map<String, Value>, k: &str| i.get(k).and_then(Value::as_str).map(str::to_owned);
    let paths: Vec<String> = items.iter().filter_map(|i| text_of(i, "path")).collect();
    let index =
        crate::vault::reading::links::index(&paths.iter().map(String::as_str).collect::<Vec<_>>());
    let mut findings = Vec::new();
    let mut incoming = HashSet::new();
    let mut notes = Vec::new();
    let mut checked = 0;
    for item in &items {
        let (path, category) = (
            text_of(item, "path").unwrap_or_default(),
            text_of(item, "category").unwrap_or_default(),
        );
        let project = text_of(item, "project");
        let knowledge = item["kind"] == "markdown"
            && ["wiki", "projects", "user", "index"].contains(&category.as_str())
            && !crate::vault::tidy::archived(&path);
        if !knowledge {
            continue;
        }
        let file = std::path::Path::new(vault).join(&path);
        let text = crate::shared::state::read_text(&file).map_err(|f| f.answer(json))?;
        checked += 1;
        let Some((body, offset)) = note(&text) else {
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
                .is_none_or(|p| crate::shared::formats::schema::js_trim(p).is_empty())
        {
            findings.push(Finding::new(
                "missing-project",
                &path,
                "No project association; project context omits this note. This may be intentional for shared knowledge.",
            ));
        }
        let links = resolve_links(&index, &path, body)
            .ok_or_else(|| broken(format!("the links of {path}")))?;
        for link in links {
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
    findings.sort_by(|a, b| {
        crate::shared::text::collate::locale_cmp(&a.path, &b.path)
            .then(a.line.unwrap_or(0).cmp(&b.line.unwrap_or(0)))
            .then(crate::shared::text::collate::locale_cmp(a.kind, b.kind))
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
    Ok(say_data(json, &data, &lines.join("\n")))
}

/// `parseNote` and the mapping check: `Some((body, lines before it))` for a note whose
/// frontmatter is a mapping or none, `None` for invalid frontmatter (an opening fence with no
/// closing one too, or YAML that does not parse).
fn note(text: &str) -> Option<(&str, usize)> {
    let Some((yaml, body)) = crate::vault::reading::note::fences(text) else {
        let open = text.starts_with("---\n") || text.starts_with("---\r\n");
        return (!open).then_some((text, 0));
    };
    let mapping = yaml.chars().all(|c| matches!(c, ' ' | '\n' | '\r'))
        || matches!(
            crate::shared::formats::yaml::caught(yaml),
            Ok(Value::Object(_) | Value::Null)
        );
    let offset = text[..text.len() - body.len()].matches('\n').count();
    mapping.then_some((body, offset))
}
