//! The projects that Mesa made on this Mac. A label at Google proves nothing: anybody can share a project that
//! has it, and whoever made that one would hold the machine and spend from the person's billing account.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::gcloud::Gcloud;
use crate::cli::output::Failure;
use crate::machines::cloud::refused::Refused;
use crate::machines::store::Machine;
use crate::shared::hash::hex;
use crate::shared::state::{self, Change};

fn file() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".mesa/.google-projects.json")
}

/// Their ids.
pub fn made() -> Vec<String> {
    state::read_object(&file()).keys().cloned().collect()
}

/// The id of a new one, kept before Google is asked for it.
pub fn new() -> Result<String, Failure> {
    let id = format!(
        "mesa-machine-{}",
        hex(&crate::shared::random::bytes::<6>()?)
    );
    state::change_json(&file(), |kept| {
        let mut all = kept.and_then(Value::as_object).cloned().unwrap_or_default();
        all.insert(id.clone(), json!(true));
        Change::Next(Value::Object(all), id)
    })
    .unwrap_or_else(|| {
        let path = file().display().to_string();
        Err(Failure::internal(format!("cannot write {path}")))
    })
}

/// Those the account has now, Mesa's own too.
pub fn list(google: &Gcloud) -> Result<Vec<Value>, Refused> {
    let mut all = google.list(&["projects", "list"])?;
    all.retain(|project| {
        let active = project["lifecycleState"]
            .as_str()
            .is_none_or(|state| state == "ACTIVE");
        active && project["projectId"].is_string()
    });
    Ok(all)
}

/// One that Mesa made for an earlier machine and that has none now.
pub fn empty(google: &Gcloud, known: &[Machine]) -> Result<Option<String>, Refused> {
    let ours = made();
    for project in list(google)? {
        let id = project["projectId"].as_str().unwrap_or_default();
        let mut used = known.iter().filter_map(|machine| machine.made.as_ref());
        if !ours.iter().any(|made| made == id) || used.any(|made| made.project == id) {
            continue;
        }
        let of = format!("--project={id}");
        let empty = match google.list(&["compute", "instances", "list", &of]) {
            Ok(machines) => machines.is_empty(),
            // One where nothing was ever turned on.
            Err(refused) => refused.why == "service-off",
        };
        if empty {
            return Ok(Some(id.to_owned()));
        }
    }
    Ok(None)
}
