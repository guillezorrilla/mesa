//! Logs: local servers' logs, and Cloud Logs through gcloud (queries, errors, incidents, asks, deploys, volume).

pub mod cloud;
pub mod local;
pub mod normalize;
