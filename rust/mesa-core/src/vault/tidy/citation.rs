//! A citation points into one immutable import. Never follow a path supplied by a note across
//! a project boundary, even when resolving provenance for the reader.
use super::hash;
use crate::cli::output::Failure;
use crate::sources::imports::snapshots::item_path;
use crate::vault::save::{existing, refuse_foreign, scope, write_note};
use serde_json::{Map, Value, json};
use std::path::Path;

fn plain(vault: &str, path: &str) -> bool {
    scope(vault, path) == Some(Ok(true)) && crate::vault::reading::list::exact_path(vault, path)
}

pub(super) fn belongs(path: &str, project: Option<&str>) -> bool {
    project.is_some_and(|p| {
        !p.is_empty()
            && crate::vault::save::item_project(path.strip_prefix("archive/").unwrap_or(path))
                .is_none_or(|folder| folder == p)
    })
}

/// A capture can use a fresh path. An explicit note save must choose another one.
pub(crate) fn preserve(
    previous: Option<&crate::vault::save::Note>,
    fields: &Map<String, Value>,
    body: &str,
) -> Result<(), Failure> {
    if let Some((was, original)) = previous
        && was
            .get("citations")
            .and_then(Value::as_array)
            .is_some_and(|c| !c.is_empty())
        && (original.trim() != body.trim()
            || was.get("type") != fields.get("type")
            || was.get("project") != fields.get("project"))
    {
        return Err(Failure::usage(
            "Keep the cited decision intact. Save a new note or supersede the decision.",
        ));
    }
    Ok(())
}

pub(super) fn decision(vault: &str, path: &str) -> Result<crate::vault::save::Note, Failure> {
    let refused = || Failure::usage("Choose a current project decision written by Mesa");
    if !(path.starts_with("wiki/") || path.starts_with("projects/"))
        || !path.ends_with(".md")
        || !plain(vault, path)
    {
        return Err(refused());
    }
    let (fields, body) = existing(Path::new(vault), path)
        .flatten()
        .ok_or_else(refused)?;
    refuse_foreign(&Path::new(vault).join(path), &fields)?;
    if fields.get("type") != Some(&json!("decision"))
        || !belongs(path, fields.get("project").and_then(Value::as_str))
        || super::supersede::replaced_by(vault, &Value::Object(fields.clone())).is_some()
    {
        return Err(refused());
    }
    Ok((fields, body))
}

/// The generated heading isn't part of the imported text.
fn paragraphs(body: &str) -> Vec<&str> {
    body.split_once('\n')
        .map_or("", |(_, rest)| rest)
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect()
}

pub(super) struct Snapshot {
    pub fields: Value,
    body: String,
    path: String,
}

impl Snapshot {
    pub fn load(vault: &str, project: &str, path: &str) -> Option<Self> {
        if !path.starts_with("raw/") || !path.ends_with(".md") || !plain(vault, path) {
            return None;
        }
        let (fields, body) = existing(Path::new(vault), path).flatten()?;
        let fields = Value::Object(fields);
        let key = item_path(&fields)?;
        if fields["project"] != project
            || !path.starts_with(&format!("raw/{key}/"))
            || !body.starts_with("# ")
            || !fields["url"].is_string()
            || !fields["fetched"].is_string()
        {
            return None;
        }
        Some(Self {
            fields,
            body: body.replace("\r\n", "\n"),
            path: path.to_owned(),
        })
    }

    pub fn passages(&self) -> Vec<&str> {
        paragraphs(&self.body)
    }

    fn passage(&self, n: usize) -> Option<&str> {
        self.passages().get(n.checked_sub(1)?).copied()
    }

    pub fn evidence(&self, n: Option<usize>) -> Value {
        let f = &self.fields;
        json!({
            "snapshot": self.path, "title": f["title"].as_str(), "source": f["source"], "item": f["id"],
            "url": f["url"], "revision": f["revision"].as_str(), "fetched": f["fetched"],
            "paragraph": n, "passage": n.and_then(|n| self.passage(n))
        })
    }

    fn fingerprint(&self) -> String {
        hash(json!([self.fields, self.body]).to_string().as_bytes())
    }

    pub fn cited(vault: &str, project: &str, citation: &Value) -> Option<(Self, usize)> {
        let snap = Self::load(vault, project, citation["snapshot"].as_str()?)?;
        let n = usize::try_from(citation["paragraph"].as_u64()?).ok()?;
        snap.passage(n)?;
        (citation["fingerprint"] == snap.fingerprint()).then_some((snap, n))
    }
}

/// A broken reference still identifies which citation needs attention. Only the stored
/// coordinates can be shown, never text fetched from an unverified path.
pub(super) fn unavailable(cite: &Value) -> Value {
    json!({"snapshot":cite["snapshot"].as_str().unwrap_or_default(), "paragraph":cite["paragraph"].as_u64(),"unavailable":true})
}

pub(crate) fn enrich(vault: &str, path: &str, read: &mut Map<String, Value>) {
    let Some(project) = read.get("project").and_then(Value::as_str) else {
        return;
    };
    if read.get("preview").and_then(Value::as_str) != Some("markdown") {
        return;
    }
    if path.starts_with("raw/") {
        if let Some(snap) = Snapshot::load(vault, project, path) {
            read.insert("fingerprint".into(), json!(snap.fingerprint()));
            read.insert("passages".into(), json!(snap.passages()));
        }
        return;
    }
    let f = &read["frontmatter"];
    if f["type"] != "decision" || f["source"] != "mesa" || !belongs(path, f["project"].as_str()) {
        return;
    }
    let sources: Vec<_> = f["citations"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            Snapshot::cited(vault, project, c)
                .map_or_else(|| unavailable(c), |(s, n)| s.evidence(Some(n)))
        })
        .collect();
    let can_cite = !read.contains_key("supersededBy")
        && (path.starts_with("wiki/") || path.starts_with("projects/"))
        && plain(vault, path)
        && f["locked"] != true
        && f["project"] == project;
    let version = hash(read["body"].as_str().unwrap_or_default().as_bytes());
    read.insert(
        "evidence".into(),
        json!({"sources":sources,"canCite":can_cite,"version":version}),
    );
}

pub(super) fn attach(
    vault: &str,
    path: &str,
    snapshot: &str,
    number: &str,
    expected: Option<&str>,
    decision_version: Option<&str>,
) -> Result<(String, Value), Failure> {
    let (mut fields, body) = decision(vault, path)?;
    let project = fields["project"].as_str().unwrap_or_default().to_owned();
    let snap = Snapshot::load(vault, &project, snapshot)
        .ok_or_else(|| Failure::usage("Choose an imported snapshot from this project"))?;
    let n = number
        .parse::<usize>()
        .ok()
        .filter(|n| snap.passage(*n).is_some())
        .ok_or_else(|| Failure::usage("Choose a passage number from vault read, starting at 1"))?;
    let fingerprint = snap.fingerprint();
    if decision_version.is_some_and(|v| v != hash(body.as_bytes())) {
        return Err(Failure::new(
            "conflict",
            "The decision changed. Check the latest version before citing.",
        ));
    }
    if expected.is_some_and(|preview| preview != fingerprint) {
        return Err(Failure::new(
            "conflict",
            "The snapshot changed. Select the passage again.",
        ));
    }
    let cite = json!({"snapshot":snapshot,"paragraph":n,"fingerprint":fingerprint});
    let previous = fields.clone();
    let citations = fields
        .entry("citations")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| Failure::usage("The decision's citations are not a list"))?;
    if citations.contains(&cite) {
        return Err(Failure::new("conflict", "This passage is already cited"));
    }
    citations.push(cite.clone());
    write_note(
        Path::new(vault),
        path,
        Some(&previous),
        fields,
        &body,
        crate::shared::state::now_ms(),
    )
    .ok_or_else(|| Failure::internal("Could not write the citation"))?;
    Ok((project, json!({"target":path,"citation":cite})))
}
