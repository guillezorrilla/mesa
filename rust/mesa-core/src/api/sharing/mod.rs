//! Versioned local handoffs. A review label identifies the file's author, never grants access.
mod definitions;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

use crate::api::{Import, store};
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns::secret_in;
use definitions::Collection;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Export {
    workspace: String,
    revision: u64,
    author: String,
    #[serde(default)]
    include_paths: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    workspace: String,
    revision: u64,
    author: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Handoff {
    mesa_workspace: u8,
    origin: Origin,
    collections: Vec<Collection>,
}

fn checked(data: &Value) -> Result<Handoff, String> {
    let handoff: Handoff = Handoff::deserialize(data).map_err(|_| "Invalid workspace handoff.")?;
    if handoff.mesa_workspace != 1 || handoff.collections.is_empty() {
        return Err("Choose a version 1 workspace handoff with at least one collection.".into());
    }
    let origin = &handoff.origin;
    if !definitions::safe_name(&origin.author)
        || origin.author.len() > 80
        || !definitions::safe_name(&origin.workspace)
        || origin.revision >= (1 << 53)
    {
        return Err("Check the handoff author, workspace and revision.".into());
    }
    for item in &handoff.collections {
        item.validate()?;
    }
    let encoded = data.to_string();
    if encoded.len() > 8 * 1024 * 1024 || secret_in(encoded.as_bytes()).is_some() {
        return Err("Remove credentials and keep the handoff under 8 MiB.".into());
    }
    Ok(handoff)
}

pub(super) fn run(library: &Path, input: &str) -> Result<Value, Failure> {
    let Export {
        workspace,
        revision,
        author,
        include_paths,
    } = serde_json::from_str(input)
        .map_err(|_| Failure::usage("Pipe a workspace ID, saved revision and author on stdin."))?;
    let library = store::list(library)?;
    if revision != library.revision {
        let actual = library.revision;
        return Err(Failure::new(
            "conflict",
            format!("Library changed from v{revision} to v{actual}. Review the latest saved definitions before exporting."),
        ).with(json!({"expected":revision,"actual":actual})));
    }
    let saved = library
        .workspaces
        .into_iter()
        .find(|w| w.id == workspace && w.archived != Some(true))
        .ok_or_else(|| Failure::usage("Save the active workspace before exporting."))?;
    let data = json!(Handoff {
        mesa_workspace: 1,
        origin: Origin {
            workspace: saved.name,
            revision,
            author: author.trim().into()
        },
        collections: saved
            .collections
            .into_iter()
            .map(|c| Collection::export(c, include_paths))
            .collect(),
    });
    checked(&data).map_err(Failure::usage)?;
    Ok(data)
}

pub(super) fn preview(data: &Value) -> Option<Result<Import, String>> {
    // A CLI JSON envelope can be redirected to a file and reopened unchanged.
    let data = if data["ok"] == true {
        &data["data"]
    } else {
        data
    };
    data.get("mesaWorkspace")?;
    Some(checked(data).and_then(|handoff| {
        Ok(Import {
            handoff: Some(handoff.origin),
            collections: handoff
                .collections
                .into_iter()
                .map(Collection::restore)
                .collect::<Result<_, _>>()?,
            ..Import::default()
        })
    }))
}
