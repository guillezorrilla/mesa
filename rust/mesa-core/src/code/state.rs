//! What the projects of this machine need of their hosts, and how each stands.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::account::{self, Account, Login};
use super::hosts::{HOSTS, Host};
use super::notes::Notes;
use super::projects::{Project, Tried};
use super::{bitbucket::token, github::tries::try_all, settings};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::at_once::at_once;

/// How a host with a sign-in stands, whose projects are `its`.
fn standing(host: &Host, account: &Account, its: &[Project]) -> &'static str {
    // With the email a token is for, nothing here needs the login.
    let login = match Notes::of(host).get("mesa.email") {
        Some(_) => account.token,
        None => account.login,
    };
    // An alias signs in with a key of its own.
    let mut own = its.iter().filter(|p| p.alias.is_none());
    if [login, account.token].contains(&Login::Ended)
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
    match (login, account.token) {
        (Login::Works, Login::Works) if git => "signed-in",
        (Login::Works, _) => "unfinished",
        (Login::Unknown, _) => "unknown",
        _ => "not-signed-in",
    }
}

fn with_button(host: &Host, account: &Account, its: &[Project]) -> Value {
    let state = standing(host, account, its);
    let notes = Notes::of(host);
    let made = |name: &str| notes.each("mesa.login").any(|made| made == name);
    let accounts: Vec<Value> = account
        .all
        .iter()
        .map(|one| {
            json!({
                "name": one.name,
                "active": one.active,
                "ended": one.login == Login::Ended,
                // Mesa signs out only what it signed in.
                "made": made(&one.name),
            })
        })
        .collect();
    // What a login adds beside the token, for one that needs none.
    let extra = notes
        .get("mesa.email")
        .map(|_| account.login == Login::Works && notes.get("mesa.twg").is_some());
    json!({
        "id": host.id,
        "host": host.host,
        "name": host.name,
        "state": state,
        "account": account.name.as_ref().filter(|_| state != "not-signed-in"),
        "accounts": accounts,
        "extra": extra,
        "installed": crate::shared::programs::which::on_path(host.tool),
        "terms": host.terms(),
        "manage": host.manage,
        "projects": projects(its, state == "signed-in"),
    })
}

fn projects(its: &[Project], works: bool) -> Vec<Value> {
    its.iter().map(|project| project.json(works)).collect()
}

/// Keeps the Mac's names for a host signed in to here, but one that this machine's own SSH knows.
fn keep_aliases(aliases: &[(String, String)]) {
    for host in HOSTS.iter().filter(|host| settings::on(host)) {
        let mut all: Vec<String> = Notes::of(host)
            .each("mesa.alias")
            .map(str::to_owned)
            .collect();
        let new = aliases.iter().filter(|(_, real)| real == host.host);
        all.extend(new.map(|(alias, _)| alias.clone()));
        all.sort();
        all.dedup();
        all.retain(|alias| {
            crate::git::remote::ssh_host(alias).is_none_or(|real| real.eq_ignore_ascii_case(alias))
        });
        settings::change(host, |notes| {
            notes.set("mesa.alias", None);
            all.iter().for_each(|alias| notes.add("mesa.alias", alias));
        });
    }
}

/// `also` is the address of a project that is not here yet, whose host is shown too, and `aliases` are names of
/// the Mac's SSH config with the host each leads to.
pub fn read(
    call: &Call,
    also: Option<&str>,
    aliases: &[(String, String)],
) -> Result<Value, Failure> {
    let mut all = super::projects::listed(call, aliases)?;
    // With the names of the hosts themselves that an address has in other letters.
    let written = all
        .iter()
        .filter_map(|project| Some((project.mac_alias.clone()?, project.host.clone())));
    keep_aliases(&aliases.iter().cloned().chain(written).collect::<Vec<_>>());
    let also = also.and_then(|url| crate::projects::clone::repository_url(url).ok());
    let also = also.and_then(|(url, _)| super::projects::host_of(&url));
    let also = also.map(|(host, _)| {
        let real = aliases.iter().find(|(alias, _)| *alias == host);
        real.map_or(host.clone(), |(_, real)| real.clone())
    });
    let names = all.iter().map(|project| &project.host).chain(&also);
    let shown: Vec<&Host> = HOSTS
        .iter()
        .filter(|host| names.clone().any(|name| name == host.host))
        .collect();
    let accounts: BTreeMap<&str, Account> =
        at_once(shown.into_iter(), |host| (host.host, account::read(host)))
            .into_iter()
            .collect();
    try_all(&mut all, &accounts);
    let mut by_host: BTreeMap<String, Vec<Project>> = BTreeMap::new();
    if let Some(host) = also {
        by_host.entry(host).or_default();
    }
    for project in all {
        by_host
            .entry(project.host.clone())
            .or_default()
            .push(project);
    }
    let mut hosts: Vec<Value> = by_host
        .iter()
        .map(|(host, its)| {
            match super::hosts::of(host).zip(accounts.get(host.as_str())) {
                Some((known, account)) => with_button(known, account, its),
                None => json!({"id": null, "host": host, "name": host, "state": "no-button", "projects": projects(its, false)}),
            }
        })
        .collect();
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
