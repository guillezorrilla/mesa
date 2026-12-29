//! Scoped context (decisions/context.ts over packet.ts `relevancePacket`): the relevance site over a
//! session's own project. Its sources come from the vault's owners: vault search for the query
//! (vault/reading/search.rs), then the project's decisions and notes (vault/reading/project_context.rs), capped and read
//! through the vault's scope; the model may rank them, and never adds to them.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::decisions::evaluate::flat;
use crate::shared::hash::sha256;
use crate::vault::map::clip;
use crate::vault::reading::{list, project_context, search};

type Record = Map<String, Value>;

/// packet.ts MAX_SOURCES.
const MAX_SOURCES: usize = 10;
/// Where sources may come from: knowledge, never receipts, Daily notes or the layout notes.
const SOURCE_CATEGORIES: [&str; 4] = ["wiki", "projects", "raw", "user"];
/// A vault note's source id is this and its path.
const NOTE: &str = "note:";
/// The most characters of the saved goal a result repeats.
const GOAL_CHARS: usize = 300;
const PACKET_CHARS: usize = 4096;

/// Only the ID, title and excerpt go in the model packet.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    #[serde(skip)]
    digest: String,
    pub id: String,
    title: String,
    excerpt: String,
    line: usize,
    body_line: usize,
    modified: String,
    pub shared: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    related: Option<String>,
}

impl Source {
    // The ranker may have been in flight while a note was edited or moved.
    pub(super) fn current_for(
        &self,
        call: &crate::cli::dispatch::Call,
        session: &Record,
        vault: &str,
    ) -> Option<bool> {
        let file = crate::profile::context::path_of(call, "config");
        let config = crate::profile::config::load(Path::new(&file))??;
        // Background windows retain their original ID after a resume.
        let live = super::scope::binding(call, None)?.ok()?;
        if config["vault"] != vault
            || live.get("id") != session.get("id")
            || live.get("project") != session.get("project")
            || live.get("agentSessionId") != session.get("agentSessionId")
        {
            return Some(false);
        }
        let path = self.id.strip_prefix(NOTE)?;
        if crate::vault::scope::out_of_scope(vault, path)?.0.is_some()
            || !list::exact_path(vault, path)
        {
            return Some(false);
        }
        let file = Path::new(vault).join(path);
        let meta = std::fs::metadata(&file).ok()?;
        if !meta.is_file() {
            return Some(false);
        }
        let ms = crate::usage::service::mtime_ms(&meta)?;
        if self.modified != crate::shared::state::iso(ms.round() as i64) {
            return Some(false);
        }
        let text = std::fs::read_to_string(&file).ok()?;
        let (fields, _) = crate::vault::reading::note::parse_note(&text)?;
        Some(
            self.digest == sha256(text.as_bytes())
                && crate::vault::tidy::supersede::replaced_by(vault, &fields).is_none(),
        )
    }
}

/// `sourcesOf` on demand: the sources, the project hub (its path and headings), and the revision
/// that changes when a kept source does. `None` where this port cannot read what core reads.
pub struct Sources {
    pub sources: Vec<Source>,
    pub hub: Option<Value>,
    pub revision: String,
}

/// context.ts `sourcesOf` for an on-demand ask: vault search for `query`, then the project's
/// decisions and notes, each once, the hub left out; a note out of the session's project, out of
/// the vault's scope or that does not read is left out.
pub fn sources_of(
    call: &crate::cli::dispatch::Call,
    vault: &str,
    session: &Record,
    query: &str,
    require_overlap: bool,
    deadline: Option<std::time::Instant>,
) -> Option<Result<Sources, Failure>> {
    let project = session.get("project").and_then(Value::as_str)?;
    let scope = (project != crate::sessions::start::launch::GENERAL).then_some(project);
    let id = session.get("id").and_then(Value::as_str);
    let dir = crate::profile::context::path_of(call, "sessions");
    let mut items = if Path::new(vault).exists() {
        if let Err(failure) = crate::vault::scope::folder_failure(vault) {
            return Some(Err(failure));
        }
        list::inventory_all(vault)?
    } else {
        Vec::new()
    };
    items.retain(|i| {
        !i.contains_key("unavailable")
            && i.get("project").and_then(Value::as_str) == scope
            && i["kind"] == "markdown"
            && SOURCE_CATEGORIES.contains(&i["category"].as_str().unwrap_or_default())
    });
    let overview =
        match project_context::from_items(Path::new(&dir), vault, project, id, None, &items)? {
            Ok(o) => o,
            Err(failed) => return Some(Err(failed)),
        };
    let hub_path = overview["hub"]["path"].as_str();
    let hub = hub_path.map(|p| json!({"path": p, "headings": overview["hub"]["headings"]}));
    let words = search::content_words(query);
    if require_overlap && words.len() < 2 {
        return Some(Ok(Sources {
            sources: Vec::new(),
            hub,
            revision: String::new(),
        }));
    }
    items.retain(|i| i["path"].as_str() != hub_path);
    let pairs = if call.name == "decisions context" && call.values.given("local") {
        super::related::neighbors(&words)
    } else {
        Vec::new()
    };
    #[cfg(debug_assertions)]
    let pairs = match call.values.value("recall-trial") {
        Some(provider) if provider != "current" => super::related::trial(&words, provider),
        _ => pairs,
    };
    // Use the ordinary scoped search for candidates. Validate against the original
    // query below so two neighbors alone can never admit a note.
    let mut candidates = query.to_owned();
    for (_, term) in &pairs {
        candidates.push(' ');
        candidates.push_str(term);
    }
    let hits = search::paths(vault, &items, &candidates);
    let listed = overview["decisions"]
        .as_array()?
        .iter()
        .chain(overview["notes"].as_array()?)
        .filter_map(|item| item["path"].as_str());
    // The trial keeps even exact hits found only through the project overview ahead of new hits.
    #[cfg(debug_assertions)]
    let hits = if call.name == "hook" && !pairs.is_empty() {
        let mut original = search::paths(vault, &items, query);
        original.extend(listed.clone());
        original.extend(hits);
        original
    } else {
        hits
    };
    let mut related = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut sources = Vec::new();
    let mut revision = Vec::new();
    for path in hits.into_iter().chain(listed) {
        if deadline.is_some_and(|end| std::time::Instant::now() >= end) {
            return None;
        }
        if sources.len() == MAX_SOURCES {
            break;
        }
        if !seen.insert(path) || !path.ends_with(".md") {
            continue;
        }
        // vaultFile: a path out of scope throws, and so is left out.
        if let (Some(_), _) = crate::vault::scope::out_of_scope(vault, path)? {
            continue;
        }
        let file = Path::new(vault).join(path);
        let (Ok(text), Ok(meta)) = (std::fs::read_to_string(&file), std::fs::metadata(&file))
        else {
            continue;
        };
        let Some(ms) = crate::usage::service::mtime_ms(&meta) else {
            continue;
        };
        let (frontmatter, body) = crate::vault::reading::note::parse_note(&text)?;
        // itemProject: the frontmatter's project, else the path's.
        let own = match frontmatter.get("project").and_then(Value::as_str) {
            Some(p) if !p.is_empty() => Some(p.to_owned()),
            _ => crate::vault::save::item_project(path),
        };
        // Only the approved scope in Impact can recall a lesson.
        if frontmatter
            .get(crate::vault::reading::decision::LESSON_SOURCE)
            .is_some()
            || own.as_deref() != scope
            || crate::vault::tidy::supersede::replaced_by(vault, &frontmatter).is_some()
        {
            continue;
        }
        let Some(title) = project_context::full_title(path, &frontmatter, body) else {
            continue;
        };
        let title = flat(&title);
        let (title, whole_title, _) = search::snippet(&title, 0, project_context::CHARS_TITLE);
        let Some(passage) = search::passage(body, whole_title, &words) else {
            continue;
        };
        let (passage, explanation) = if require_overlap && passage.shared.len() < 2 {
            if pairs.is_empty() || related.len() >= MAX_SOURCES {
                continue;
            }
            let Some((hit, why)) = super::related::passage(body, &words, &pairs) else {
                continue;
            };
            (hit, Some(why))
        } else {
            (passage, None)
        };
        let header = &text[..text.len() - body.len()];
        let target = if explanation.is_some() {
            &mut related
        } else {
            &mut sources
        };
        target.push(Source {
            digest: if call.name == "hook" {
                sha256(text.as_bytes())
            } else {
                String::new()
            },
            related: explanation,
            id: format!("{NOTE}{path}"),
            title,
            excerpt: flat(&passage.text),
            line: header.lines().count() + passage.line,
            body_line: passage.line,
            modified: crate::shared::state::iso(ms.round() as i64),
            shared: passage.shared,
        });
        revision.push(format!("{path}@{ms}:{}", meta.len()));
    }
    sources.extend(related.into_iter().take(MAX_SOURCES - sources.len()));
    Some(Ok(Sources {
        sources,
        hub,
        revision: revision.join("\n"),
    }))
}

/// `relevancePacket`: the state (the query, then each source that fits as `[id] title: excerpt`),
/// the Choice between them and `none`, and the sources as sent.
pub fn packet(query: &str, sources: &[Source]) -> (String, Value, Vec<Source>) {
    let head = format!("Query: {}\nCandidates:\n", clip(&flat(query), 300));
    let lines: Vec<String> = sources
        .iter()
        .map(|s| format!("[{}] {}: {}", s.id, s.title, s.excerpt))
        .collect();
    let n = crate::decisions::evaluate::fitted(
        head.encode_utf16().count(),
        &lines,
        PACKET_CHARS as f64,
    );
    let sent = sources[..n].to_vec();
    let mut options: Vec<Value> = sent.iter().map(|s| json!(s.id)).collect();
    options.push(json!("none"));
    let question = json!({"kind": "Choice", "id": "source", "options": options});
    (format!("{head}{}", lines[..n].join("\n")), question, sent)
}

/// `ranked`: by the model's probabilities, highest first, ties in their order; as sent otherwise.
fn ranked(sent: &[Source], e: &Value) -> Vec<Source> {
    let ps = match &e["probabilities"] {
        Value::Object(m) if e["status"] == "accepted" && e["answer"] != "none" => m,
        _ => return sent.to_vec(),
    };
    let mut out: Vec<(usize, f64, &Source)> = sent
        .iter()
        .enumerate()
        .map(|(i, s)| (i, ps.get(&s.id).and_then(Value::as_f64).unwrap_or(0.0), s))
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out.into_iter().map(|(_, _, s)| s.clone()).collect()
}

/// `scopedContext`'s result before its advice: session, project, query, required (the saved goal
/// and the hub), the sources ranked; and its text's source lines.
pub fn context(
    session: &Record,
    query: &str,
    hub: Option<Value>,
    sent: &[Source],
    evaluation: &Value,
) -> (Map<String, Value>, Vec<String>) {
    let project = session
        .get("project")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut required = Map::new();
    if let Some(goal) = session
        .get("goal")
        .and_then(Value::as_str)
        .filter(|g| !g.is_empty())
    {
        let goal = crate::sessions::start::open::without_brief(goal);
        required.insert("goal".into(), json!(clip(goal, GOAL_CHARS)));
    }
    if let Some(hub) = hub {
        required.insert("hub".into(), hub);
    }
    let sources = ranked(sent, evaluation);
    let lines = sources
        .iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                "{}. {}:{}  {}  {}{}\n   {}",
                i + 1,
                s.id,
                s.line,
                s.title,
                s.modified,
                s.related
                    .as_ref()
                    .map(|p| format!("  Related: {p}"))
                    .unwrap_or_default(),
                s.excerpt
            )
        })
        .collect();
    let mut data = Map::new();
    data.insert(
        "session".into(),
        session.get("id").cloned().unwrap_or(Value::Null),
    );
    data.insert(
        "project".into(),
        json!(crate::sessions::record::store::project_label(project)),
    );
    data.insert("query".into(), json!(query));
    data.insert("required".into(), Value::Object(required));
    data.insert("sources".into(), json!(sources));
    (data, lines)
}
