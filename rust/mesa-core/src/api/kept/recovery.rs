//! One import checkpoint, committed with the definitions and authenticated for that revision.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::sealed::Use;
use crate::api::{Workspace, WorkspaceView, store};
use crate::cli::output::Failure;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Destination {
    pub before: Workspace,
    pub draft: Workspace,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_view: Option<WorkspaceView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied_view: Option<WorkspaceView>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub revision: u64,
    pub counts: String,
    pub destinations: Vec<Destination>,
}

// Snapshots contain only affected items. Rebuild the workspace before checking credentials.
fn contextualize(snapshot: &Workspace, current: &Workspace) -> Workspace {
    let mut full = snapshot.clone();
    full.presets.extend_from_slice(&current.presets);
    let collections: HashSet<_> = snapshot.collections.iter().map(|c| &c.id).collect();
    let environments: HashSet<_> = snapshot.environments.iter().map(|e| &e.id).collect();
    full.collections.extend(
        current
            .collections
            .iter()
            .filter(|c| !collections.contains(&c.id))
            .cloned(),
    );
    full.environments.extend(
        current
            .environments
            .iter()
            .filter(|e| !environments.contains(&e.id))
            .cloned(),
    );
    full
}

fn validate(checkpoint: &Checkpoint, workspaces: &[Workspace]) -> Result<(), Failure> {
    if checkpoint.destinations.is_empty() {
        return Err(Failure::usage(
            "Review the import against the current library.",
        ));
    }
    let mut destinations: HashMap<_, _> = workspaces.iter().map(|w| (&w.id, w)).collect();
    let mut before = Vec::new();
    let mut draft = Vec::new();
    for entry in &checkpoint.destinations {
        let current = destinations
            .remove(&entry.before.id)
            .filter(|w| w.id == entry.draft.id)
            .ok_or_else(|| Failure::usage("Import destinations changed."))?;
        before.push(contextualize(&entry.before, current));
        draft.push(contextualize(&entry.draft, current));
    }
    store::validate_workspaces(&before)?;
    store::validate_workspaces(&draft)
}

pub(in crate::api) fn seal(
    profile: &str,
    checkpoint: &mut Checkpoint,
    revision: u64,
    workspaces: &[Workspace],
) -> Result<String, Failure> {
    if checkpoint.revision != revision - 1 {
        return Err(Failure::usage(
            "Review the import against the current library.",
        ));
    }
    validate(checkpoint, workspaces)
        .map_err(|error| error.with(serde_json::json!({"reason":"invalid_import_undo"})))?;
    checkpoint.revision = revision;
    let bytes = serde_json::to_vec(checkpoint)
        .map_err(|_| Failure::internal("Cannot keep this import's undo."))?;
    Use::ImportUndo.seal(profile, &revision.to_be_bytes(), bytes)
}

pub(in crate::api) fn open(
    profile: &str,
    sealed: &str,
    revision: u64,
    workspaces: &[Workspace],
) -> Result<Checkpoint, Failure> {
    let checkpoint = Use::ImportUndo.open(profile, &revision.to_be_bytes(), sealed)?;
    validate(&checkpoint, workspaces)?;
    Ok(checkpoint)
}
