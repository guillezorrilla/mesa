//! One import checkpoint, committed with the definitions and authenticated for that revision.
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};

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

pub(super) fn seal(
    profile: &str,
    checkpoint: &mut Checkpoint,
    revision: u64,
) -> Result<String, Failure> {
    if checkpoint.revision != revision - 1 || checkpoint.destinations.is_empty() {
        return Err(Failure::usage(
            "Review the import against the current library.",
        ));
    }
    for entry in &checkpoint.destinations {
        if entry.before.id != entry.draft.id {
            return Err(Failure::usage("Import destinations changed."));
        }
    }
    store::validate_workspaces(checkpoint.destinations.iter().map(|d| &d.before))?;
    store::validate_workspaces(checkpoint.destinations.iter().map(|d| &d.draft))?;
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

pub(super) fn open(profile: &str, sealed: &str, revision: u64) -> Result<Checkpoint, Failure> {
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
    serde_json::from_slice(plain).map_err(|_| unavailable())
}
