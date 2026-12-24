//! Each project of this machine tried with plain git, and before that, where GitHub has more than one account
//! here, given the one that can read it (choice.rs).

use std::collections::BTreeMap;

use super::account::Account;
use super::choice::{self, Readers, Stuck};
use super::hosts::{HOSTS, Host};
use super::notes::Notes;
use super::projects::{Project, Tried};
use super::settings;

/// `each` of `all` at once, for what waits on a host.
pub fn at_once<T: Send, R: Send>(
    all: impl Iterator<Item = T>,
    each: impl Fn(T) -> R + Sync,
) -> Vec<R> {
    std::thread::scope(|scope| {
        let each = &each;
        let asked: Vec<_> = all.map(|one| scope.spawn(move || each(one))).collect();
        let got = asked.into_iter();
        got.filter_map(|one| one.join().ok()).collect()
    })
}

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
        .map(|(project, repo, _)| (project.mac_alias.clone(), repo.clone()))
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
        let settled = choice::settle(host, &repo, &readers, user, &peers);
        project.choose = settled == Err(Stuck::Several);
        if let Ok(name) = settled {
            project.account = Some(name);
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
        no && !asked && ours(project, host)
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
