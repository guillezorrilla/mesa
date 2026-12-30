//! Local Postman workspace listings and dump indexes. Never follow a link or echo its label.
use super::{Import, Value, postman};
use crate::api::ImportReference;

pub(super) fn read(doc: &Value, preview: &mut Import) -> Result<(), String> {
    let listing = doc
        .get("workspace")
        .filter(|v| v.is_object())
        .unwrap_or(doc);
    preview.source_kind = Some("Workspace".into());
    preview.workspace_id = postman::identity(&listing["id"]);
    let mut recognized = false;
    for (field, kind, hosted) in [
        ("collections", "Collection", false),
        ("environments", "Environment", false),
        ("globals", "Globals", false),
        ("monitors", "Monitor", true),
        ("mocks", "Mock", true),
        ("apis", "Hosted API", true),
        ("workspaces", "Workspace", false),
    ] {
        let Some(entries) = listing.get(field) else {
            continue;
        };
        recognized = true;
        let mut add = |id: Option<String>, entry: &Value| -> Result<(), String> {
            if preview.references.len() >= super::REQUEST_LIMIT {
                return Err("Split the Postman index into at most 10000 references.".into());
            }
            let status = if entry["access"] == false || entry["status"] == 403 {
                "Requires access"
            } else if hosted {
                "Unsupported"
            } else {
                "Missing"
            };
            preview.references.push(ImportReference {
                file: None,
                kind: kind.into(),
                status: status.into(),
                postman_id: id,
            });
            Ok(())
        };
        match entries {
            Value::Array(items) => {
                for item in items {
                    let id = item.get("id").or_else(|| item.get("uid")).unwrap_or(item);
                    add(postman::identity(id), item)?;
                }
            }
            Value::Object(items) => {
                for (key, item) in items {
                    add(postman::identity(&Value::String(key.clone())), item)?;
                }
            }
            _ => return Err(super::UNSUPPORTED.into()),
        }
    }
    if !recognized && (preview.workspace_id.is_none() || !doc["workspace"].is_object()) {
        return Err(super::UNSUPPORTED.into());
    }
    preview.warnings.push(if preview.references.is_empty() {
        "This Postman index lists no resources."
    } else {
        "Index only. Include authorized local exports for missing definitions. Mesa never fetches linked resources."
    }.into());
    Ok(())
}

// This is the entire loose-file input. No paths, request contents or variable values.
#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::api) struct Source {
    source_kind: Option<String>,
    postman_id: Option<String>,
    #[serde(default)]
    references: Vec<ImportReference>,
}

impl From<&Import> for Source {
    fn from(data: &Import) -> Self {
        Self {
            source_kind: data.source_kind.clone(),
            postman_id: data
                .workspace_id
                .as_ref()
                .or_else(|| data.collections.first()?.postman_id.as_ref())
                .or_else(|| data.environments.first()?.postman_id.as_ref())
                .cloned(),
            references: data.references.clone(),
        }
    }
}

// Preserve file positions including unreadable members. Resolve only unique same-kind IDs.
pub(in crate::api) fn reconcile(
    sources: Vec<Source>,
) -> Result<Vec<Vec<ImportReference>>, &'static str> {
    if sources.len() > 200 {
        return Err("Choose up to 200 files at a time.");
    }
    let mut files = std::collections::HashMap::new();
    let mut groups = Vec::with_capacity(sources.len());
    for (index, source) in sources.into_iter().enumerate() {
        if let (Some(kind), Some(id)) = (source.source_kind, source.postman_id) {
            files
                .entry((kind, id))
                .and_modify(|slot| *slot = None)
                .or_insert(Some(index + 1));
        }
        groups.push(source.references);
    }
    for entry in groups.iter_mut().flatten() {
        if entry.status != "Missing" {
            continue;
        }
        let Some(id) = entry.postman_id.as_ref() else {
            continue;
        };
        let Some(slot) = files.get(&(entry.kind.clone(), id.clone())).copied() else {
            continue;
        };
        entry.postman_id = None;
        entry.file = slot;
        entry.status = if slot.is_some() {
            "In export"
        } else {
            "Multiple files"
        }
        .into();
    }
    Ok(groups)
}
