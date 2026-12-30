//! Local Postman workspace listings and dump indexes. Never follow a link or echo its label.
use super::{Import, Value, postman};
use crate::api::ImportReference;

pub(super) fn read(doc: &Value, preview: &mut Import) -> Result<(), String> {
    let listing = doc
        .get("workspace")
        .filter(|v| v.is_object())
        .unwrap_or(doc);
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

// ZIP members can precede their index or follow it. Only a unique identity resolves a reference.
pub(super) fn reconcile(rows: &mut [Value]) {
    let mut files = std::collections::HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        let data = &row["data"];
        for (kind, id) in [
            ("Collection", &data["collections"][0]["postmanId"]),
            ("Environment", &data["environments"][0]["postmanId"]),
            ("Workspace", &data["workspaceId"]),
        ] {
            if let Some(id) = id.as_str() {
                files
                    .entry((kind, id.to_owned()))
                    .and_modify(|slot| *slot = None)
                    .or_insert(Some(index + 1));
            }
        }
    }
    for row in rows {
        let Some(entries) = row
            .get_mut("data")
            .and_then(|data| data.get_mut("references"))
            .and_then(Value::as_array_mut)
        else {
            continue;
        };
        for entry in entries {
            if entry["status"] != "Missing" {
                continue;
            }
            let Some(id) = entry["postmanId"].as_str() else {
                continue;
            };
            let kind = match entry["kind"].as_str() {
                Some("Globals") => "Environment",
                Some(kind) => kind,
                None => continue,
            };
            let Some(slot) = files.get(&(kind, id.to_owned())) else {
                continue;
            };
            // Replacing a digest with a member number keeps the output inside the checked budget.
            if let Some(fields) = entry.as_object_mut() {
                fields.remove("postmanId");
            }
            if let Some(file) = slot {
                entry["file"] = (*file).into();
                entry["status"] = "In export".into();
            } else {
                entry["status"] = "Multiple files".into();
            }
        }
    }
}
