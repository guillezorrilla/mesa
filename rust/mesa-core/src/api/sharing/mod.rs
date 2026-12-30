//! Versioned local handoffs. A review label identifies the file's author, never grants access.
mod definitions;
mod edit;
mod file;
mod reconcile;
pub(super) use file::read;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

use crate::api::{Import, store};
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns::secret_in;
use definitions::Collection;

// A request link always uses the same base, even if a handoff would retain a named origin.
pub(super) fn request_route(request: &crate::api::Request) -> Result<String, &'static str> {
    // A scheme variable can expand to "https:" and turn the first segment into a host.
    let raw = request
        .url
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or_default();
    let base = raw.split('/').next().unwrap_or_default();
    let literal = raw.split_once("://").is_some_and(|(scheme, rest)| {
        matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") && !rest.starts_with('/')
    });
    if raw.contains('\\') || !(literal || (definitions::reference(base) && !raw.contains("//"))) {
        return Err("Use an HTTP URL or a single base URL variable, or share without paths.");
    }
    let mut route = edit::template(request);
    let end = route.find(['/', '?']).unwrap_or(route.len());
    route.replace_range(..end, "{{baseUrl}}");
    if secret_in(route.as_bytes()).is_some() {
        return Err("Remove credentials from the path or share without paths.");
    }
    Ok(route)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Export {
    workspace: String,
    revision: u64,
    author: String,
    #[serde(default)]
    include_paths: bool,
    collections: Option<Vec<String>>,
    reviewed: Option<Value>,
    destination: Option<file::Destination>,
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
    if handoff
        .collections
        .iter()
        .map(Collection::request_count)
        .sum::<usize>()
        > crate::api::import::REQUEST_LIMIT
    {
        return Err("Split the handoff into fewer requests.".into());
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
        collections,
        reviewed,
        destination,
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
    let allow_capture = collections.is_some();
    let mut selected =
        collections.map(|ids| ids.into_iter().collect::<std::collections::HashSet<_>>());
    let collections = saved
        .collections
        .into_iter()
        .filter(|c| selected.as_mut().is_none_or(|ids| ids.remove(&c.id)))
        .map(|c| Collection::export(c, include_paths, allow_capture))
        .collect::<Result<Vec<_>, _>>()
        .map_err(Failure::usage)?;
    let data = json!(Handoff {
        mesa_workspace: 1,
        origin: Origin {
            workspace: saved.name,
            revision,
            author: author.trim().into()
        },
        collections,
    });
    checked(&data).map_err(Failure::usage)?;
    if selected.is_some_and(|ids| !ids.is_empty())
        || reviewed.as_ref().is_some_and(|prior| prior != &data)
        || (destination.is_some() && reviewed.is_none())
    {
        return Err(Failure::new(
            "conflict",
            "Review the selected collections again before sharing.",
        ));
    }
    if let Some(destination) = destination {
        destination.create(&data)?;
    }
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
