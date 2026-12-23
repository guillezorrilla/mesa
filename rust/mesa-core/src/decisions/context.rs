//! Scoped context (decisions/context.ts over packet.ts `relevancePacket`): the relevance site over a
//! session's own project. Its sources come from the vault's owners: vault search for the query
//! (vault/reading/search.rs), then the project's decisions and notes (vault/reading/project_context.rs), capped and read
//! through the vault's scope; the model may rank them, and never adds to them.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::vault::map::clip;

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

/// packet.ts `Source`: `note:<path>`, its title and the start of its text.
#[derive(Clone)]
pub struct Source {
    pub id: String,
    pub title: String,
    pub excerpt: String,
}

/// `sourcesOf` on demand: the sources, the project hub (its path and headings), and the revision
/// that changes when a kept source does. `None` where this port cannot read what core reads.
pub struct Sources {
    pub sources: Vec<Source>,
    pub hub: Option<Value>,
    pub revision: String,
}

/// itemCategory.
fn category(path: &str) -> &'static str {
    match path.split_once('/') {
        None => match path {
            "index.md" => "index",
            "log.md" => "log",
            "AGENTS.md" => "agents",
            _ => "user",
        },
        Some((top, _)) => ["wiki", "projects", "raw", "receipts", "daily"]
            .into_iter()
            .find(|c| *c == top)
            .unwrap_or("user"),
    }
}

/// context.ts `sourcesOf` for an on-demand ask: vault search for `query`, then the project's
/// decisions and notes, each once, the hub left out; a note out of the session's project, out of
/// the vault's scope or that does not read is left out.
pub fn sources_of(
    call: &crate::cli::dispatch::Call,
    vault: &str,
    session: &Record,
    query: &str,
) -> Option<Result<Sources, Failure>> {
    let project = session.get("project").and_then(Value::as_str)?;
    let scope = (project != crate::sessions::start::launch::GENERAL).then_some(project);
    let id = session.get("id").and_then(Value::as_str);
    let dir = crate::profile::context::path_of(call, "sessions");
    let overview = match crate::vault::reading::project_context::project_context(
        Path::new(&dir),
        vault,
        project,
        id,
        // The company's notes are no source of the model's advice.
        None,
    )? {
        Ok(o) => o,
        Err(failed) => return Some(Err(failed)),
    };
    let hits: Vec<Value> = if Path::new(vault).exists() {
        let mut items = crate::vault::reading::list::inventory_all(vault)?;
        items.retain(|i| {
            !i.contains_key("unavailable")
                && scope.is_none_or(|p| i.get("project").and_then(Value::as_str) == Some(p))
        });
        let found = crate::vault::reading::search::search(vault, &items, query, MAX_SOURCES)?;
        found["items"].as_array()?.clone()
    } else {
        Vec::new()
    };
    let listed: Vec<&Value> = overview["decisions"]
        .as_array()?
        .iter()
        .chain(overview["notes"].as_array()?)
        .collect();
    // The overview's titles (frontmatter, heading, then file name) over search's file names.
    let title_of = |path: &str| {
        listed
            .iter()
            .find(|c| c["path"] == path)
            .and_then(|c| c["title"].as_str())
    };
    let hub_path = overview["hub"]["path"].as_str();
    let mut seen: Vec<String> = hub_path.map(String::from).into_iter().collect();
    let mut sources = Vec::new();
    let mut revision = Vec::new();
    for c in hits.iter().chain(listed.iter().copied()) {
        if sources.len() == MAX_SOURCES {
            break;
        }
        let path = c["path"].as_str()?;
        if seen.iter().any(|s| s == path)
            || !path.ends_with(".md")
            || !SOURCE_CATEGORIES.contains(&category(path))
        {
            continue;
        }
        seen.push(path.to_owned());
        // vaultFile: a path out of scope throws, and so is left out.
        if let (Some(_), _) = crate::vault::scope::out_of_scope(vault, path)? {
            continue;
        }
        let file = Path::new(vault).join(path);
        let (Ok(text), Ok(meta)) = (std::fs::read_to_string(&file), std::fs::metadata(&file))
        else {
            continue;
        };
        let changed = format!(
            "{}:{}",
            crate::shared::formats::js_json::number_text(crate::usage::service::mtime_ms(&meta)?),
            meta.len()
        );
        let (frontmatter, body) = crate::vault::reading::list::parse_note(&text)?;
        // itemProject: the frontmatter's project, else the path's.
        let own = match frontmatter.get("project").and_then(Value::as_str) {
            Some(p) if !p.is_empty() => Some(p.to_owned()),
            _ => crate::vault::save::item_project(path),
        };
        if own.as_deref() != scope {
            continue;
        }
        // Heading lines (/^\s*#/) left out, the rest on one line.
        let excerpt = body
            .split('\n')
            .filter(|l| {
                !l.trim_start_matches(crate::shared::formats::schema::is_js_space)
                    .starts_with('#')
            })
            .collect::<Vec<_>>()
            .join(" ");
        let title = title_of(path).or(c["title"].as_str()).unwrap_or_default();
        sources.push(Source {
            id: format!("{NOTE}{path}"),
            title: title.to_owned(),
            excerpt,
        });
        revision.push(format!("{path}@{changed}"));
    }
    let hub = hub_path.map(|p| json!({"path": p, "headings": overview["hub"]["headings"]}));
    Some(Ok(Sources {
        sources,
        hub,
        revision: revision.join("\n"),
    }))
}

/// packet.ts `sentSource`: its title and excerpt on one line, capped.
fn sent_source(s: &Source) -> Source {
    Source {
        id: s.id.clone(),
        title: clip(&crate::decisions::evaluate::flat(&s.title), 100),
        excerpt: clip(&crate::decisions::evaluate::flat(&s.excerpt), 200),
    }
}

/// `relevancePacket`: the state (the query, then each source that fits as `[id] title: excerpt`),
/// the Choice between them and `none`, and the sources as sent.
pub fn packet(query: &str, sources: &[Source]) -> (String, Value, Vec<Source>) {
    let flat = crate::decisions::evaluate::flat;
    let head = format!("Query: {}\nCandidates:\n", clip(&flat(query), 300));
    let capped: Vec<Source> = sources.iter().take(MAX_SOURCES).map(sent_source).collect();
    let lines: Vec<String> = capped
        .iter()
        .map(|s| format!("[{}] {}: {}", s.id, s.title, s.excerpt))
        .collect();
    let n = crate::decisions::evaluate::fitted(
        head.encode_utf16().count(),
        &lines,
        PACKET_CHARS as f64,
    );
    let sent = capped[..n].to_vec();
    let mut options: Vec<Value> = sent.iter().map(|s| json!(s.id)).collect();
    options.push(json!("none"));
    let question = json!({"kind": "Choice", "id": "source", "options": options});
    (format!("{head}{}", lines[..n].join("\n")), question, sent)
}

/// `sharedWith`: the content words `source`, as sent, shares with `query`, in the query's order.
pub fn shared_with(query: &str, source: &Source) -> Vec<String> {
    let sent = sent_source(source);
    let held =
        crate::vault::reading::search::content_words(&format!("{} {}", sent.title, sent.excerpt));
    crate::vault::reading::search::content_words(query)
        .into_iter()
        .filter(|w| held.contains(w))
        .collect()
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
        .map(|(i, s)| format!("{}. {}  {}", i + 1, s.id, s.title))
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
    data.insert(
        "sources".into(),
        Value::Array(
            sources
                .iter()
                .map(|s| json!({"id": s.id, "title": s.title, "excerpt": s.excerpt}))
                .collect(),
        ),
    );
    (data, lines)
}
