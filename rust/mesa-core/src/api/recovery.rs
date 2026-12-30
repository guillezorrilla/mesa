//! One import checkpoint, committed with the definitions and authenticated for that revision.
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::{Workspace, WorkspaceView, store};
use crate::cli::output::Failure;
use crate::shared::{formats::base64url, keychain, random};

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

fn unavailable() -> Failure {
    Failure::internal("Cannot unlock API import undo. Check this profile's secret store.")
}

fn cipher(profile: &str, create: bool) -> Result<LessSafeKey, Failure> {
    let service = format!("mesa.{profile}.api");
    let account = "import-undo";
    let bytes = match keychain::asked(keychain::get(&service, account))? {
        Some(value) => base64url::decode(&value).ok_or_else(unavailable)?,
        None if create => {
            let bytes = random::bytes::<32>()?;
            keychain::asked(keychain::set(&service, account, &base64url::encode(&bytes)))?;
            bytes.to_vec()
        }
        None => return Err(unavailable()),
    };
    UnboundKey::new(&AES_256_GCM, &bytes)
        .map(LessSafeKey::new)
        .map_err(|_| unavailable())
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

pub(super) fn seal(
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
    let mut bytes = serde_json::to_vec(checkpoint).map_err(|_| unavailable())?;
    let nonce = random::bytes::<NONCE_LEN>()?;
    cipher(profile, true)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(revision.to_be_bytes()),
            &mut bytes,
        )
        .map_err(|_| unavailable())?;
    Ok(base64url::encode(&[&nonce[..], &bytes].concat()))
}

pub(super) fn open(
    profile: &str,
    sealed: &str,
    revision: u64,
    workspaces: &[Workspace],
) -> Result<Checkpoint, Failure> {
    let mut bytes = base64url::decode(sealed).ok_or_else(unavailable)?;
    let (nonce, body) = bytes
        .split_at_mut_checked(NONCE_LEN)
        .ok_or_else(unavailable)?;
    let plain = cipher(profile, false)?
        .open_in_place(
            Nonce::try_assume_unique_for_key(nonce).map_err(|_| unavailable())?,
            Aad::from(revision.to_be_bytes()),
            body,
        )
        .map_err(|_| unavailable())?;
    let checkpoint = serde_json::from_slice(plain).map_err(|_| unavailable())?;
    validate(&checkpoint, workspaces)?;
    Ok(checkpoint)
}
