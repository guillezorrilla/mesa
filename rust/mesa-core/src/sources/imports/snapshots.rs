//! sources/snapshots.ts and import-notes.ts' `importNotes`: a project's imported items, each from
//! its latest raw/<source>/<id>/<time>.md snapshot's frontmatter, with the wiki/ note an import
//! keeps for its URL; and a new snapshot written. A vault the inventory or the frontmatter reader
//! leaves to the original, or an order collation cannot vouch for, is `None`.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value, json};

/// `ITEM_SOURCES`.
pub const ITEM_SOURCES: [&str; 7] = [
    "jira",
    "confluence",
    "notion",
    "clickup",
    "linear",
    "github",
    "web",
];

/// `listVault(vault, {project, type})`'s markdown paths, in path order.
fn notes_in(vault: &str, project: &str, category: &str) -> Option<Vec<String>> {
    Some(
        crate::vault::reading::list::inventory(vault)?
            .into_iter()
            .filter(|i| {
                i.get("project").and_then(Value::as_str) == Some(project)
                    && (i["category"] == category || i["kind"] == category)
                    && i["kind"] == "markdown"
            })
            .filter_map(|i| i["path"].as_str().map(str::to_owned))
            .collect(),
    )
}

/// `readNote(vault, path).frontmatter`.
pub fn frontmatter(vault: &str, path: &str) -> Option<Value> {
    crate::vault::reading::note::frontmatter(
        &std::fs::read_to_string(Path::new(vault).join(path)).ok()?,
    )
}

/// `importNotes`: each imported note of `project` (`type: import`), by its item's URL.
pub fn import_notes(vault: &str, project: &str) -> Option<Vec<(String, String)>> {
    let mut notes: Vec<(String, String)> = Vec::new();
    for path in notes_in(vault, project, "wiki")? {
        let fields = frontmatter(vault, &path)?;
        if let (Some("import"), Some(url)) = (fields["type"].as_str(), fields["url"].as_str())
            && !notes.iter().any(|(u, _)| u == url)
        {
            notes.push((url.to_owned(), path));
        }
    }
    Some(notes)
}

/// A snapshot's order among its item's: its fetch time, then its same-minute number.
pub(crate) fn order(row: &Value) -> String {
    let path = row["snapshot"].as_str().unwrap_or_default();
    let stem = path.strip_suffix(".md").unwrap_or_default();
    let n = stem
        .rsplit_once('-')
        .map(|(_, n)| n)
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .unwrap_or("1");
    // UTC publication time orders new snapshots even when the local clock repeats an hour.
    // The first timestamped publication follows the legacy local-only revisions.
    if let Some(instant) = row["publishedAt"].as_str() {
        return format!("utc {instant} {n:0>4}");
    }
    format!("{} {n:0>4}", row["fetched"].as_str().unwrap_or_default())
}

/// `String(title ?? id)` for the values Rust prints as JS does.
fn title_text(title: &Value, id: &str) -> Option<String> {
    Some(match title {
        Value::Null => id.to_owned(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => match crate::shared::formats::js_json::number(n.as_f64()?) {
            Value::Null => return None,
            n => crate::shared::formats::js_json::compact(&n),
        },
        _ => return None,
    })
}

pub(super) fn reference(r: &crate::sources::items::links::ItemRef) -> Value {
    json!({"source":r.source,"id":r.id,"url":r.url})
}

// A draft may outlive a refresh. Identify the item rather than its latest revision.
fn selector(row: &Value) -> Option<String> {
    let hash = crate::shared::hash::sha256(identity(row)?.as_bytes());
    Some(format!("item:{}", &hash[..24]))
}

pub(super) fn selected(row: &Value, id: &str) -> bool {
    (row["selector"].is_null() && row["id"] == id)
        || row["snapshot"] == id
        || (id.starts_with("item:") && selector(row).as_deref() == Some(id))
}

pub(crate) fn item_path(fields: &Value) -> Option<String> {
    let source = fields["source"].as_str()?;
    let id = fields["id"].as_str()?;
    ITEM_SOURCES
        .contains(&source)
        .then(|| format!("{source}/{id}"))
}

/// Web slugs can collide. Tracker keys are scoped to their site or workspace even
/// when a document's title (and therefore its URL) changes.
pub(crate) fn identity(fields: &Value) -> Option<String> {
    let item = item_path(fields)?;
    let url = fields["url"].as_str()?;
    use crate::sources::items::links::{Clickup, clickup_link};
    let workspace;
    let site = match fields["source"].as_str()? {
        "web" => url,
        "clickup" => match clickup_link(url) {
            Some(Clickup::Task(_, Some(w)) | Clickup::Page(w, _, _)) => w,
            _ => "",
        },
        "jira" | "confluence" => url.split('/').nth(2)?,
        "linear" => {
            workspace = url.split('/').nth(3)?.to_lowercase();
            &workspace
        }
        _ => "",
    };
    Some(format!("{item}\n{site}"))
}

#[derive(Default)]
pub(crate) struct Latest(HashMap<String, Value>);

impl Latest {
    pub(crate) fn consider(&mut self, path: &str, fields: &Value) -> Option<()> {
        let (Some(key), Some(url), Some(fetched)) = (
            identity(fields),
            fields["url"].as_str(),
            fields["fetched"].as_str(),
        ) else {
            return Some(());
        };
        let title = title_text(&fields["title"], fields["id"].as_str()?)?;
        let mut row = json!({"source": fields["source"], "id":fields["id"], "url":url, "title":title, "fetched":fetched, "snapshot":path});
        if let Some(instant) = fields["publishedAt"].as_str() {
            row["publishedAt"] = json!(instant);
        }
        let seen = self.0.entry(key).or_default();
        if seen.is_null()
            || order(&row).encode_utf16().cmp(order(seen).encode_utf16()) == Ordering::Greater
        {
            *seen = row;
        }
        Some(())
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }
}

/// `snapshotRows`: every item `project` imported, each with its latest snapshot, newest first.
pub fn rows(vault: &str, project: &str) -> Option<Vec<Value>> {
    let mut latest = Latest::default();
    for path in notes_in(vault, project, "raw")? {
        latest.consider(&path, &frontmatter(vault, &path)?)?;
    }
    let mut rows: Vec<Value> = latest.0.into_values().collect();
    rows.sort_by(|a, b| {
        let path = |v: &Value| v["snapshot"].as_str().unwrap_or_default().to_owned();
        crate::shared::text::collate::locale_cmp(&order(b), &order(a))
            .then_with(|| crate::shared::text::collate::locale_cmp(&path(a), &path(b)))
    });
    Some(rows)
}

/// import-service.ts `list`: `rows`, each with its note when it has one.
pub fn list(vault: &str, project: &str) -> Option<Vec<Value>> {
    let notes = import_notes(vault, project)?;
    let mut rows = rows(vault, project)?;
    let mut counts = HashMap::new();
    for row in &rows {
        *counts
            .entry(row["id"].as_str()?.to_owned())
            .or_insert(0usize) += 1;
    }
    for row in &mut rows {
        if counts[row["id"].as_str()?] > 1 {
            row["selector"] = json!(selector(row)?);
        }
        if let Some((_, path)) = notes.iter().find(|(u, _)| row["url"] == u.as_str()) {
            row["note"] = json!(path);
        }
    }
    Some(rows)
}

/// `writeSnapshot`: a new raw/<source>/<id>/<YYYY-MM-DDTHHmm>.md (`-2` and on past one there),
/// its frontmatter `created`, `updated`, `source`, then project, url, id, title, fetched and
/// revision; its path. A folder on the way that is not a plain one is `None`.
pub fn write(
    vault: &str,
    project: &str,
    r: &crate::sources::items::links::ItemRef,
    item: &crate::sources::items::links::Item,
    ms: i64,
) -> Option<String> {
    let (source, id) = (r.source, r.id.as_str());
    let fetched = crate::receipts::write::note_time(ms)?;
    let name = format!("raw/{source}/{id}/{}", fetched.replacen(':', "", 1));
    let root = Path::new(vault);
    let mut path = format!("{name}.md");
    let mut n = 2;
    while std::fs::symlink_metadata(root.join(&path)).is_ok() {
        path = format!("{name}-{n}.md");
        n += 1;
    }
    let mut at = root.to_path_buf();
    let parts: Vec<&str> = path.split('/').collect();
    for part in &parts[..parts.len() - 1] {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return None,
            Err(_) => std::fs::create_dir(&at).ok()?,
        }
    }
    let title = crate::shared::text::one_line::one_line(&item.title);
    let mut fields = Map::new();
    fields.insert("created".into(), json!(fetched));
    fields.insert("updated".into(), json!(fetched));
    fields.insert("source".into(), json!(source));
    fields.insert("project".into(), json!(project));
    fields.insert("url".into(), json!(r.url));
    fields.insert("id".into(), json!(id));
    fields.insert("title".into(), json!(title));
    fields.insert("fetched".into(), json!(fetched));
    fields.insert("publishedAt".into(), json!(crate::shared::state::iso(ms)));
    if let Some(revision) = item.revision.as_deref().filter(|r| !r.is_empty()) {
        fields.insert("revision".into(), json!(revision));
    }
    let yaml = crate::shared::formats::yaml::write(&Value::Object(fields), None);
    let markdown = crate::shared::formats::schema::js_trim(&item.markdown);
    let body = format!("# {title}\n\n{markdown}\n");
    crate::shared::state::write_atomic(
        &root.join(&path),
        format!("---\n{yaml}---\n{body}").as_bytes(),
        0o666,
    )?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_snapshots_as_snapshots_ts_does() {
        assert_eq!(
            order(
                &json!({"fetched": "2026-01-01T10:00", "snapshot": "raw/x/1/2026-01-01T1000-12.md"})
            ),
            "2026-01-01T10:00 0012"
        );
        assert_eq!(
            order(&json!({"fetched": "f", "snapshot": "raw/x/a-b/t.md"})),
            "f 0001"
        );
    }
}
