//! `mesa vault tidy`: the notes a person may want to put away, each with why: a decision a newer one
//! replaced, or a note that says much the same as a newer one of its project and type. It reads
//! only, and asks no model.

pub mod archive;
pub(crate) mod citation;
mod compare;
mod passage;
pub mod review;
pub(crate) mod supersede;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::vault::reading::links::{Resolution, resolve_links};

/// The least share of content words that two titles, and two bodies, both hold for the older note to
/// repeat the newer. Two notes on one point are seldom worded alike, so neither is enough alone: on
/// a vault of 2,400 notes the two together were right for 6 pairs of 7, bodies alone for about half.
const TITLE: f64 = 0.5;
const BODY: f64 = 1.0 / 3.0;

/// Whether `path` was put away.
pub(crate) fn archived(path: &str) -> bool {
    path.starts_with("archive/")
}

/// A note proposed for the archive.
pub(crate) struct Candidate {
    pub path: String,
    project: Option<String>,
    /// `superseded` or `duplicate`.
    pub reason: &'static str,
    /// The note that stays: the decision that replaced it, or the newer note it repeats.
    pub keep: String,
    pub hash: String,
}

impl Candidate {
    fn json(&self) -> Value {
        let mut item = Map::new();
        item.insert("path".into(), json!(self.path));
        if let Some(project) = &self.project {
            item.insert("project".into(), json!(project));
        }
        item.insert("reason".into(), json!(self.reason));
        item.insert("keep".into(), json!(self.keep));
        item.insert("hash".into(), json!(self.hash));
        Value::Object(item)
    }
}

/// What a note says now, for a change since it was listed to show.
pub(crate) fn hash(bytes: &[u8]) -> String {
    crate::shared::hash::sha256(bytes)[..12].to_owned()
}

/// A note that may repeat another.
struct Note {
    path: String,
    /// Its project and type: only notes of the same ones are compared.
    group: (Option<String>, String),
    modified: String,
    hash: String,
    /// Mesa's own, unlocked, and tied to no other file by a link the move would break.
    free: bool,
    title: HashSet<String>,
    /// Its title's names, numbers and negations: two notes that differ in one say different things.
    exact: HashSet<String>,
    body: HashSet<String>,
}

fn exact(title: &str) -> HashSet<String> {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| {
            ["no", "not", "never"].contains(w) || w.contains(|c: char| c == '_' || c.is_numeric())
        })
        .map(str::to_owned)
        .collect()
}

/// The words both hold over the words either does.
fn alike(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    let both = a.intersection(b).count();
    both as f64 / (a.len() + b.len() - both).max(1) as f64
}

pub(crate) fn cited(fields: &Value) -> bool {
    fields["type"] == "decision"
        && fields["source"] == "mesa"
        && fields["citations"]
            .as_array()
            .is_some_and(|c| !c.is_empty())
}

pub(crate) fn reviews(vault: &str, project: Option<&str>) -> Result<Vec<Value>, Failure> {
    Ok(scan(vault, project, true)?.1)
}

/// Every candidate in `vault`, by path.
fn scan(
    vault: &str,
    project_filter: Option<&str>,
    reviews_only: bool,
) -> Result<(Vec<Candidate>, Vec<Value>), Failure> {
    let mut scan = compare::Scan::default();
    crate::vault::scope::folder_failure(vault)?;
    let inventory = |roots: &[&str]| {
        crate::vault::reading::list::inventory_under(vault, roots)
            .ok_or_else(|| Failure::internal(crate::vault::reading::list::unlisted(vault)))
    };
    let mut items = if reviews_only {
        inventory(&["wiki", "projects"])?
    } else {
        inventory(&[])?
    };
    if reviews_only
        && !items.iter().any(|item| {
            item.contains_key("hasCitations")
                && project_filter.is_none_or(|p| item.get("project") == Some(&json!(p)))
        })
    {
        return Ok((vec![], vec![]));
    }
    if reviews_only {
        items.extend(inventory(&["raw", "receipts"])?);
    }
    let paths: Vec<&str> = items.iter().filter_map(|i| i["path"].as_str()).collect();
    let index = (!reviews_only).then(|| crate::vault::reading::links::index(&paths));
    let mut tied = HashSet::new();
    let mut found = Vec::new();
    let mut notes = Vec::new();
    for item in &items {
        let path = item["path"].as_str().unwrap_or_default();
        let category = item["category"].as_str().unwrap_or_default();
        if reviews_only
            && !item.contains_key("hasCitations")
            && !matches!(category, "raw" | "receipts")
        {
            continue;
        }
        if item["kind"] == "canvas" && !item.contains_key("unavailable") {
            // A canvas names a note by its exact path.
            let text = std::fs::read(Path::new(vault).join(path)).unwrap_or_default();
            let canvas: Value = serde_json::from_slice(&text).unwrap_or_default();
            let nodes = canvas["nodes"].as_array().into_iter().flatten();
            tied.extend(nodes.filter_map(|n| n["file"].as_str().map(str::to_owned)));
        }
        if item["kind"] != "markdown"
            || item.contains_key("unavailable")
            || ["log", "index"].contains(&category)
        {
            continue;
        }
        if category == "receipts" {
            if crate::receipts::store::key(path.rsplit('/').next().unwrap_or_default()).is_some()
                && let Some(receipt) = crate::receipts::store::read(Path::new(vault), path)
                && receipt.fields["type"] == "action"
                && matches!(receipt.kind.as_deref(), Some("refresh" | "vault-change"))
                && (receipt.status == "ok"
                    || (receipt.status == "failed" && receipt.kind.as_deref() == Some("refresh")))
            {
                scan.receipt(&Value::Object(receipt.fields));
            }
            continue;
        }
        let file = Path::new(vault).join(path);
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let Some((fields, body)) = crate::vault::reading::note::parse_note(&text) else {
            continue;
        };
        if category == "raw" {
            scan.raw(path, &fields);
        }
        for link in index
            .as_ref()
            .and_then(|i| resolve_links(i, path, body))
            .unwrap_or_default()
        {
            let Resolution::Resolved(to) = link.resolution else {
                continue;
            };
            // Any other link still finds a moved note by the end of its path, as Obsidian does.
            if link.target.starts_with("./") || link.target.starts_with("../") {
                tied.insert(path.to_owned());
                tied.insert(to);
            }
        }
        let kind = fields["type"].as_str().unwrap_or_default();
        if !["wiki", "projects"].contains(&category) || !["decision", "note"].contains(&kind) {
            continue;
        }
        let free = fields
            .as_object()
            .is_some_and(|f| crate::vault::save::refuse_foreign(&file, f).is_ok());
        let project = item
            .get("project")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if project_filter.is_some() && project.as_deref() != project_filter {
            continue;
        }
        if let Some(by) = item.get("supersededBy").and_then(Value::as_str) {
            if free {
                found.push(Candidate {
                    path: path.to_owned(),
                    project,
                    reason: "superseded",
                    keep: by.to_owned(),
                    hash: hash(&bytes),
                });
            }
            continue;
        }
        if cited(&fields) {
            if free
                && citation::belongs(path, fields["project"].as_str())
                && crate::vault::save::scope(vault, path) == Some(Ok(true))
            {
                let title = crate::vault::reading::project_context::full_title(path, &fields, body)
                    .unwrap_or_default();
                scan.decision(path, &fields, body, &title);
            }
            continue;
        }
        if reviews_only {
            continue;
        }
        let title = crate::vault::reading::project_context::title_of(path, &fields, body)
            .unwrap_or_default();
        let words = |text| {
            crate::vault::reading::search::content_words(text)
                .into_iter()
                .collect()
        };
        notes.push(Note {
            path: path.to_owned(),
            group: (project, kind.to_owned()),
            modified: item["modified"].as_str().unwrap_or_default().to_owned(),
            hash: hash(&bytes),
            free,
            title: words(&title),
            exact: exact(&title),
            body: words(body),
        });
    }
    found.retain(|c| !tied.contains(&c.path));
    for note in &mut notes {
        note.free = note.free && !tied.contains(&note.path);
    }
    notes.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.path.cmp(&b.path)));
    let mut kept: HashMap<(Option<String>, String), Vec<Note>> = HashMap::new();
    for note in notes {
        let group = kept.entry(note.group.clone()).or_default();
        // Only against notes that stay, so what a candidate repeats is never proposed itself.
        let newer = group.iter().find(|k| {
            note.free
                && note.exact == k.exact
                && alike(&note.title, &k.title) >= TITLE
                && alike(&note.body, &k.body) >= BODY
        });
        match newer {
            Some(newer) => found.push(Candidate {
                reason: "duplicate",
                keep: newer.path.clone(),
                path: note.path,
                project: note.group.0,
                hash: note.hash,
            }),
            None => group.push(note),
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((found, scan.pending(vault)))
}

/// `mesa vault tidy [--project <p>]`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(listed(call).unwrap_or_else(|code| code))
}

fn listed(call: &Call) -> Result<ExitCode, ExitCode> {
    let config = crate::profile::config::loaded(call)?;
    let vault = config["vault"].as_str().unwrap_or_default();
    let (found, reviews) = scan(
        vault,
        call.values.value("project"),
        call.values.given("reviews-only"),
    )
    .map_err(|f| f.answer(call.json))?;
    let mut lines: Vec<String> = found
        .iter()
        .map(|c| {
            let why = match c.reason {
                "superseded" => "replaced by",
                _ => "says much the same as the newer",
            };
            format!("{}@{}  {why} {}", c.path, c.hash, c.keep)
        })
        .collect();
    for review in &reviews {
        lines.push(format!(
            "{}  {}  {}",
            review["id"].as_str().unwrap_or_default(),
            review["reason"].as_str().unwrap_or_default(),
            review["path"].as_str().unwrap_or_default()
        ));
    }
    lines.push(match found.len() {
        0 if !reviews.is_empty() => format!(
            "{} to review",
            crate::impact::report::counted(reviews.len(), "source")
        ),
        0 => "nothing to tidy up".into(),
        n => format!(
            "{} to look at; put the ones you pick away with mesa vault archive <note>@<hash>",
            crate::impact::report::counted(n, "note")
        ),
    });
    let items: Vec<Value> = found.iter().map(Candidate::json).collect();
    let data = json!({"vault": vault, "total": items.len(), "items": items,"reviews":reviews});
    Ok(say_data(call.json, &data, &lines.join("\n")))
}
