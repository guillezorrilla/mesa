//! A handoff is always a new file. Import and restore never write the checkout.
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::checkout;
use crate::cli::output::Failure;
use crate::projects::files::{Want, checked};
use crate::shared::{hash::sha256, state::create_atomic};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Destination {
    repository: String,
    file: String,
}

fn path(file: String) -> Result<String, Failure> {
    git_path::port::relative_file_path(file)
        .ok()
        .filter(|s| s.ends_with(".mesa-api.json"))
        .ok_or_else(|| {
            Failure::usage("Choose a relative *.mesa-api.json path inside the checkout.")
        })
}

impl Destination {
    pub(super) fn create(self, data: &Value) -> Result<(), Failure> {
        let root = checkout::repository(&self.repository)?;
        let file = path(self.file)?;
        checkout::require_untracked(&root, &file)?;
        let conflict = || {
            Failure::new(
                "conflict",
                "Choose a new file in an existing folder. Nothing was overwritten.",
            )
        };
        let name = checked(&root, &file, Want::New)
            .and_then(Result::ok)
            .ok_or_else(conflict)?;
        match create_atomic(Path::new(&name), data.to_string().as_bytes(), 0o600) {
            Some(true) => Ok(()),
            Some(false) => Err(conflict()),
            None => Err(Failure::internal("Could not create the handoff file.")),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    repository: String,
    file: String,
    target: Option<String>,
    snapshot: Option<String>,
}

pub(in crate::api) fn read(input: &str) -> Result<(Value, String), Failure> {
    let source: Source = serde_json::from_str(input).map_err(|_| {
        Failure::usage("Pipe a repository, handoff file and optional Git revision.")
    })?;
    let root = checkout::repository(&source.repository)?;
    let file = path(source.file)?;
    let target = source
        .target
        .as_deref()
        .map(|rev| checkout::pin(&root, rev))
        .transpose()?;
    let raw = checkout::read(&root, &file, target.as_deref())?;
    let snapshot = sha256(
        json!([root, file, target, sha256(raw.as_bytes())])
            .to_string()
            .as_bytes(),
    );
    if source.snapshot.is_some_and(|prior| prior != snapshot) {
        return Err(Failure::new(
            "conflict",
            "The handoff changed. Review the file again.",
        ));
    }
    let data = serde_json::from_str(&raw).map_err(|_| Failure::usage("Check the handoff JSON."))?;
    let draft = super::preview(&data)
        .ok_or_else(|| Failure::usage("Choose a Mesa workspace handoff."))?
        .map_err(Failure::usage)?;
    let text = format!(
        "Preview of {} collections. Nothing saved.",
        draft.collections.len()
    );
    Ok((
        json!({"draft": draft, "target":target, "snapshot": snapshot}),
        text,
    ))
}
