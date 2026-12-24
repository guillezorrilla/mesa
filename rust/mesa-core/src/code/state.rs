//! What the projects of this machine need of their hosts, and how each stands.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::account::{self, Account, Login};
use super::hosts::Host;
use super::projects::Project;
use super::{settings, token};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// How a host with a sign-in stands, whose projects are `its`.
fn standing(host: &Host, account: &Account, its: &[&Project]) -> &'static str {
    use super::projects::Tried;
    // An alias signs in with a key of its own.
    let mut own = its.iter().filter(|p| p.alias.is_none());
    if [account.login, account.token].contains(&Login::Ended)
        // gh asks its host itself. The token git has is told by the projects, unless one of them works.
        || (host.token.is_some()
            && own.clone().any(|p| p.tried == Tried::Refused)
            && !own.clone().any(|p| p.tried == Tried::Reached))
    {
        return "ended";
    }
    let reached = own.clone().next().is_some() && own.all(|p| p.tried == Tried::Reached);
    let git = settings::on(host) || settings::own_helper(host) || reached;
    let git =
        git && (host.token.is_none() || token::kept(host).is_some() || settings::own_helper(host));
    match (account.login, account.token) {
        (Login::Works, Login::Works) if git => "signed-in",
        (Login::Works, _) => "unfinished",
        (Login::Unknown, _) => "unknown",
        _ => "not-signed-in",
    }
}

fn with_button(host: &Host, its: &[&Project]) -> Value {
    let account = account::read(host);
    let state = standing(host, &account, its);
    json!({
        "id": host.id,
        "host": host.host,
        "name": host.name,
        "state": state,
        "account": account.name.filter(|_| state != "not-signed-in"),
        "installed": crate::shared::programs::which::on_path(host.tool),
        "terms": host.terms(),
        "manage": host.manage,
        "projects": projects(its, state == "signed-in"),
    })
}

fn projects(its: &[&Project], works: bool) -> Vec<Value> {
    its.iter().map(|project| project.json(works)).collect()
}

/// `also` is the address of a project that is not here yet, whose host is shown too.
pub fn read(call: &Call, also: Option<&str>) -> Result<Value, Failure> {
    let all = super::projects::all(call)?;
    let also = also.and_then(|url| crate::projects::clone::repository_url(url).ok());
    let also = also.and_then(|(url, _)| super::projects::host_of(&url));
    let mut by_host: BTreeMap<&str, Vec<&Project>> = BTreeMap::new();
    if let Some((host, _)) = &also {
        by_host.entry(host).or_default();
    }
    for project in &all {
        by_host.entry(&project.host).or_default().push(project);
    }
    let mut hosts: Vec<Value> = std::thread::scope(|scope| {
        let asked: Vec<_> = by_host
            .iter()
            .map(|(host, its)| {
                scope.spawn(move || match super::hosts::of(host) {
                    Some(known) => with_button(known, its),
                    None => json!({"id": null, "host": host, "name": host, "state": "no-button", "projects": projects(its, false)}),
                })
            })
            .collect();
        asked
            .into_iter()
            .filter_map(|one| one.join().ok())
            .collect()
    });
    // The ones with a button first.
    hosts.sort_by_key(|host| host["id"].is_null());
    let waits = super::waits::all(call, |project| {
        hosts.iter().find_map(|host| {
            let its = host["projects"].as_array()?;
            let one = its.iter().find(|p| p["name"] == project)?;
            let fine = one["ok"] == true
                && ["signed-in", "no-button"]
                    .iter()
                    .any(|s| host["state"] == *s);
            (!fine).then(|| host["name"].as_str().unwrap_or_default().to_owned())
        })
    })?;
    Ok(json!({"hosts": hosts, "identity": super::identity::read(), "waits": waits}))
}
