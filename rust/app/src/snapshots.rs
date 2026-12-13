//! sources/snapshots.ts and import-notes.ts' `importNotes`: a project's imported items, each from
//! its latest raw/<source>/<id>/<time>.md snapshot's frontmatter, with the wiki/ note an import
//! keeps for its URL; and a new snapshot written. A vault the inventory or the frontmatter reader
//! leaves to the original, or an order collation cannot vouch for, is `None`.

use std::cmp::Ordering;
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
        crate::vault_list::inventory(vault)?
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
    crate::vault_list::frontmatter(&std::fs::read_to_string(Path::new(vault).join(path)).ok()?)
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
fn order(row: &Value) -> String {
    let path = row["snapshot"].as_str().unwrap_or_default();
    let stem = path.strip_suffix(".md").unwrap_or_default();
    let n = stem
        .rsplit_once('-')
        .map(|(_, n)| n)
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .unwrap_or("1");
    format!("{} {n:0>4}", row["fetched"].as_str().unwrap_or_default())
}

/// `String(title ?? id)` for the values Rust prints as JS does.
fn title_text(title: &Value, id: &str) -> Option<String> {
    Some(match title {
        Value::Null => id.to_owned(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => match crate::js_json::number(n.as_f64()?) {
            Value::Null => return None,
            n => crate::js_json::compact(&n),
        },
        _ => return None,
    })
}

/// `snapshotRows`: every item `project` imported, each with its latest snapshot, newest first.
pub fn rows(vault: &str, project: &str) -> Option<Vec<Value>> {
    let mut latest: Vec<(String, Value)> = Vec::new();
    for path in notes_in(vault, project, "raw")? {
        let fields = frontmatter(vault, &path)?;
        let Some(source) = ITEM_SOURCES.iter().find(|s| fields["source"] == **s) else {
            continue;
        };
        let (Some(id), Some(url), Some(fetched)) = (
            fields["id"].as_str(),
            fields["url"].as_str(),
            fields["fetched"].as_str(),
        ) else {
            continue;
        };
        let title = title_text(fields.get("title").unwrap_or(&Value::Null), id)?;
        let row = json!({"source": source, "id": id, "url": url, "title": title, "fetched": fetched, "snapshot": path});
        let key = format!("{source}/{id}");
        match latest.iter_mut().find(|(k, _)| *k == key) {
            // `order(row) > order(seen)`, UTF-16 units as JS compares them.
            Some((_, seen)) => {
                if order(&row).encode_utf16().cmp(order(seen).encode_utf16()) == Ordering::Greater {
                    *seen = row;
                }
            }
            None => latest.push((key, row)),
        }
    }
    let mut rows: Vec<Value> = latest.into_iter().map(|(_, r)| r).collect();
    let mut unsure = false;
    rows.sort_by(|a, b| {
        let by = |x: &Value, y: &Value| crate::collate::locale_cmp(&order(y), &order(x));
        let path = |v: &Value| v["snapshot"].as_str().unwrap_or_default().to_owned();
        match by(a, b) {
            Some(Ordering::Equal) => crate::collate::locale_cmp(&path(a), &path(b)),
            other => other,
        }
        .unwrap_or_else(|| {
            unsure = true;
            Ordering::Equal
        })
    });
    (!unsure).then_some(rows)
}

/// import-service.ts `list`: `rows`, each with its note when it has one.
pub fn list(vault: &str, project: &str) -> Option<Vec<Value>> {
    let notes = import_notes(vault, project)?;
    let mut rows = rows(vault, project)?;
    for row in &mut rows {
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
    r: &crate::item_links::ItemRef,
    item: &crate::item_links::Item,
    ms: i64,
) -> Option<String> {
    let (source, id) = (r.source, r.id.as_str());
    let fetched = crate::receipt_write::note_time(ms)?;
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
    let title = crate::daily::one_line(&item.title);
    let mut fields = Map::new();
    fields.insert("created".into(), json!(fetched));
    fields.insert("updated".into(), json!(fetched));
    fields.insert("source".into(), json!(source));
    fields.insert("project".into(), json!(project));
    fields.insert("url".into(), json!(r.url));
    fields.insert("id".into(), json!(id));
    fields.insert("title".into(), json!(title));
    fields.insert("fetched".into(), json!(fetched));
    if let Some(revision) = item.revision.as_deref().filter(|r| !r.is_empty()) {
        fields.insert("revision".into(), json!(revision));
    }
    let yaml = crate::yaml_out::document(&Value::Object(fields), None)?;
    let markdown = crate::schema::js_trim(&item.markdown);
    let body = format!("# {title}\n\n{markdown}\n");
    crate::state::write_atomic(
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
