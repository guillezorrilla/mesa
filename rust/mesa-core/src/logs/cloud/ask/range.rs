//! What an Ask reads of its whole range (range-read.ts): its error groups, counts and deploys.

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::logs::cloud::query::Query;

/// range-read.ts `readRange`: the range's error groups (masked with `mask`), counts and deploys, those
/// between the times `deployed` when given; one that fails is a note, never the Ask's error.
pub(super) fn read(
    call: &Call,
    gcp: &Value,
    query: &Query,
    deployed: Option<(String, String)>,
    mask: bool,
) -> Value {
    let failed = |e: crate::logs::cloud::gcloud::Error| json!({"failed": e.1});
    let errors = || match crate::logs::cloud::errors::cloud_errors(
        gcp,
        query,
        crate::shared::state::now_ms(),
    ) {
        Ok(found) => {
            let found = if mask {
                crate::logs::cloud::errors::mask_errors(found)
            } else {
                found
            };
            json!({"groups": found["groups"], "incidents": found["incidents"], "readFrom": found["readFrom"]})
        }
        Err(e) => failed(e),
    };
    let volume = || crate::logs::cloud::counts::volume::volume(gcp, query).unwrap_or_else(failed);
    let (from, before) = deployed.unzip();
    let deploy_query = Query {
        env: query.env.clone(),
        projects: query.projects.clone(),
        services: query.services.clone(),
        since: from.clone().or_else(|| query.since.clone()),
        before,
        ..Query::default()
    };
    let file = crate::profile::context::path_of(call, "cloudDeploys");
    let deploys = || {
        crate::logs::cloud::deploys::cached(Path::new(&file), &deploy_query, || {
            crate::logs::cloud::deploys::read(gcp, &deploy_query)
        })
        .unwrap_or_else(failed)
    };
    let (errors, volume, deploys) = std::thread::scope(|s| {
        let (errors, volume) = (s.spawn(errors), s.spawn(volume));
        let deploys = deploys();
        let ended = |read: std::thread::ScopedJoinHandle<Value>| {
            read.join()
                .unwrap_or_else(|_| json!({"failed": "the read ended"}))
        };
        (ended(errors), ended(volume), deploys)
    });
    let since = query.since.clone().unwrap_or_else(|| "1h".into());
    json!({"since": since, "errors": errors, "volume": volume, "deploys": deploys, "deploysSince": from})
}
