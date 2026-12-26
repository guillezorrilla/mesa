//! The GitHub accounts gh has on this machine. gh uses one at a time, the active one, and Mesa never asks it to
//! use another: it asks for an account's token by name, for the one program that needs it.

use super::another;
use crate::code::account::Login;
use crate::code::hosts::Host;
use crate::code::notes::Notes;
use crate::code::settings;
use crate::shared::process::run;

pub struct One {
    pub name: String,
    pub active: bool,
    pub login: Login,
}

/// All of them; none from a gh that cannot list them.
pub fn all() -> Option<Vec<One>> {
    let status = crate::prs::setup::accounts::status()?;
    let all = status["hosts"]["github.com"].as_array();
    let one = |one: &serde_json::Value| {
        Some(One {
            name: one["login"].as_str()?.to_owned(),
            active: one["active"] == true,
            login: match one["state"].as_str() {
                Some("success") => Login::Works,
                Some("error") => Login::Ended,
                _ => Login::Unknown,
            },
        })
    };
    Some(all.into_iter().flatten().filter_map(one).collect())
}

/// `all`, with what Mesa keeps of them brought up to date where Mesa set git up.
pub fn look(host: &Host) -> Option<Vec<One>> {
    let mut all = all()?;
    if !settings::on(host) {
        return Some(all);
    }
    if another::repair(host, &all) {
        all = self::all()?;
    }
    // Signed out by hand; none at all may be a gh that cannot say.
    let gone: Vec<String> = Notes::of(host)
        .repositories()
        .map(|(_, account)| account.to_owned())
        .filter(|account| !all.is_empty() && !all.iter().any(|one| one.name == *account))
        .collect();
    settings::change(host, |notes| {
        gone.iter().for_each(|account| notes.drop_account(account));
        // An earlier Mesa wrote only that it had signed in.
        if let [one] = all.as_slice()
            && notes.get("mesa.login") == Some("true")
        {
            notes.set("mesa.login", Some(&one.name));
        }
        notes.count(all.len());
    });
    Some(all)
}

/// The token of the account `name`, renewed by gh where that is due.
pub fn token(name: &str) -> Option<String> {
    let args = ["auth", "token", "--hostname", "github.com", "--user", name];
    let ran = run("gh", &args, 20).filter(|ran| ran.ok)?;
    let token = ran.stdout.trim();
    let plain = !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic());
    plain.then(|| token.to_owned())
}
