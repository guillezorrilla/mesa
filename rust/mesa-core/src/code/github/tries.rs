//! Each project of this machine tried with plain git, and before that, where GitHub has more than one account
//! here, given the one that can read it (choice.rs).

use std::collections::BTreeMap;

use super::choice::{self, Readers};
use crate::code::account::{Account, Login};
use crate::code::hosts::{HOSTS, Host};
use crate::code::notes::Notes;
use crate::code::projects::{Project, Tried};
use crate::code::settings;
use crate::git::remote::one_name;
use crate::shared::at_once::at_once;

/// Gives each project of `its` that has none the account that can read it.
fn choose(host: &Host, account: &Account, its: Vec<&mut Project>) {
    let found: Vec<(&mut Project, String, Readers)> = at_once(
        its.into_iter().filter_map(|project| {
            let repo = project.repo.clone()?;
            Some((project, repo))
        }),
        |(project, repo)| {
            let readers = choice::readers(host, &repo, &account.all);
            (project, repo, readers)
        },
    );
    let with_alias: Vec<(Option<String>, String)> = found
        .iter()
        .map(|(project, repo, _)| {
            // The host's own name in capitals stands for no account.
            let alias = project.mac_alias.clone();
            let alias = alias.filter(|alias| one_name(&alias.to_lowercase()) != host.host);
            (alias, repo.clone())
        })
        .collect();
    // What one account alone reads says which one an alias stands for.
    let (sure, unsure): (Vec<_>, Vec<_>) = found
        .into_iter()
        .partition(|(_, _, readers)| readers.names.len() < 2);
    for (project, repo, readers) in sure.into_iter().chain(unsure) {
        let peers = with_alias.iter().filter(|(alias, other)| {
            alias.is_some() && *alias == project.mac_alias && *other != repo
        });
        let peers: Vec<String> = peers.map(|(_, repo)| repo.clone()).collect();
        let user = project.user.as_deref();
        match choice::settle(host, &repo, &readers, user, &peers) {
            Ok(name) => {
                choice::keep(host, &repo, &readers, &name);
                (project.account, project.stuck) = (Some(name), None);
            }
            Err(stuck) => project.stuck = Some(stuck),
        }
    }
}

/// Tries each project, at GitHub as the account that can read it where there is more than one.
pub fn try_all(all: &mut [Project], accounts: &BTreeMap<&str, Account>) {
    let several = HOSTS.iter().find_map(|host| {
        let account = accounts.get(host.host)?;
        (account.all.len() > 1 && settings::on(host)).then_some((host, account))
    });
    let own_helper = several.is_some_and(|(host, _)| settings::own_helper(host));
    // Git here uses Mesa's accounts for it.
    let ours =
        |project: &Project, host: &Host| project.host == host.host && project.alias.is_none();
    if let Some((host, account)) = several {
        let notes = Notes::of(host);
        for project in all.iter_mut().filter(|project| ours(project, host)) {
            let kept = project.repo.as_deref().and_then(|repo| notes.account(repo));
            project.account = kept.map(str::to_owned);
        }
        // Where the machine has a helper of its own, only what that one cannot read needs an account.
        let new = all
            .iter_mut()
            .filter(|project| !own_helper && ours(project, host) && project.account.is_none());
        choose(host, account, new.collect());
    }
    at_once(all.iter_mut(), Project::read);
    let Some((host, account)) = several else {
        return;
    };
    // The one it had cannot read it any more. For one with none, all of them were asked just now.
    let failed = |project: &Project| {
        let asked = !own_helper && project.account.is_none();
        let no = [Tried::Unseen, Tried::Refused, Tried::Unsigned].contains(&project.tried);
        // One whose sign-in has ended keeps its repositories for when it is back.
        let mut away = account.all.iter().filter(|one| one.login != Login::Works);
        let away = away.any(|one| Some(&one.name) == project.account.as_ref());
        no && !asked && !away && ours(project, host)
    };
    let before: Vec<Option<String>> = all.iter().map(|project| project.account.clone()).collect();
    choose(
        host,
        account,
        all.iter_mut().filter(|p| failed(p)).collect(),
    );
    let changed = all
        .iter_mut()
        .zip(before)
        .filter(|(project, before)| project.account != *before)
        .map(|(project, _)| project);
    at_once(changed, Project::read);
}
