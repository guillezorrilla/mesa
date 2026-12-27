//! Cloud Logs (ADR-0033): every GCP project of `logs.gcp`, read with the person's own gcloud. A
//! module per command family, over the query (`query`), its gcloud and Google calls (`gcloud`,
//! `google`) and what an agent may read (`agent`); the config they all read first is here.

pub mod agent;
pub mod ask;
pub mod config;
pub mod counts;
pub mod deploys;
pub mod entry;
pub mod errors;
pub mod gcloud;
pub mod gcp;
pub mod google;
pub mod noise;
pub mod queries;
pub mod query;
pub mod session;
pub mod setup;
pub mod since;
pub mod star;
pub mod views;

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail_with, usage_error};

/// `gcpConfig`: the profile's config and its `logs.gcp`; not_found when unset.
pub fn gcp_config(call: &Call) -> Result<(Value, Value), ExitCode> {
    let config = crate::profile::config::loaded(call)?;
    let gcp = config["logs"]["gcp"].clone();
    if gcp.is_null() {
        let message = "Cloud Logs has no GCP project yet: run mesa logs setup --project <id>";
        let details = json!({"reason": "not_configured"});
        return Err(fail_with(call.json, "not_found", message, Some(details)));
    }
    Ok((config, gcp))
}

/// `configuredProjects`: each of `projects` one Cloud Logs reads; usage naming them when not.
pub fn configured(call: &Call, projects: &[&str]) -> Result<(Value, Value), ExitCode> {
    let (config, gcp) = gcp_config(call)?;
    let known: Vec<&str> = gcp["projects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if let Some(project) = projects.iter().find(|p| !known.contains(p)) {
        let message = format!(
            "no GCP project {project} in logs.gcp.projects: {}",
            known.join(", ")
        );
        return Err(usage_error(call.json, &message));
    }
    Ok((config, gcp))
}
