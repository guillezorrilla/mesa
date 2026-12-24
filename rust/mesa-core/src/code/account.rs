//! Whether a host's own program is signed in, as it says itself.

use serde_json::Value;

use super::github::accounts::{self, One};
use super::hosts::Host;
use super::notes::Notes;
use crate::shared::process::{Ran, run};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Login {
    Works,
    /// The host does not take it any more.
    Ended,
    None,
    /// It could not be asked.
    Unknown,
}

pub struct Account {
    pub login: Login,
    /// What pull requests are read with, where that is not the login.
    pub token: Login,
    pub name: Option<String>,
    /// Each of GitHub's.
    pub all: Vec<One>,
}

pub fn read(host: &Host) -> Account {
    if !crate::shared::programs::which::on_path(host.tool) {
        return Account {
            login: Login::None,
            token: Login::None,
            name: None,
            all: Vec::new(),
        };
    }
    match host.token {
        None => github(accounts::look(host)),
        Some(_) => atlassian(host),
    }
}

fn github(all: Option<Vec<One>>) -> Account {
    let account = |login, name, all| Account {
        login,
        token: login,
        name,
        all,
    };
    let Some(all) = all else {
        // A gh from before `--json` says it with its exit alone.
        let args = ["auth", "status", "--hostname", "github.com"];
        let login = match run("gh", &args, 20) {
            Some(ran) if ran.ok => Login::Works,
            Some(_) => Login::None,
            None => Login::Unknown,
        };
        return account(login, None, Vec::new());
    };
    let used = all.iter().find(|one| one.active).or(all.first());
    let Some(used) = used else {
        return account(Login::None, None, all);
    };
    let login = match all.iter().any(|one| one.login == Login::Works) {
        true => Login::Works,
        false => used.login,
    };
    account(login, Some(used.name.clone()), all)
}

const DOCTOR: [&str; 3] = ["doctor", "--output", "json"];

fn data(doctor: Option<Ran>) -> Value {
    let said: Option<Value> = doctor.and_then(|ran| serde_json::from_str(&ran.stdout).ok());
    said.map_or(Value::Null, |mut said| said["data"].take())
}

/// Whether twg has a token for Bitbucket that works when a person or an agent runs it.
pub fn twg_has_its_own() -> bool {
    data(run("twg", &DOCTOR, 30))["bitbucket"]["ok"] == true
}

fn atlassian(host: &Host) -> Account {
    let said = data(super::programs::twg(&DOCTOR, 30));
    let there = &said["auth"]["resolved"];
    let login = match (there["tokenPresent"].as_bool(), &said["connectivity"]) {
        (None, _) => Login::Unknown,
        (Some(false), _) => Login::None,
        (_, asked) if asked["ok"] == true => Login::Works,
        (_, asked) if asked["statusCode"] == 401 => Login::Ended,
        _ => Login::Unknown,
    };
    let bitbucket = &said["bitbucket"];
    let token = match bitbucket["status"].as_str() {
        _ if bitbucket["ok"] == true => Login::Works,
        Some("missing") => Login::None,
        Some("invalid-or-expired" | "forbidden") => Login::Ended,
        // Atlassian answers the login beside it, so it is the token.
        Some(_) if login == Login::Works => Login::Ended,
        _ => Login::Unknown,
    };
    Account {
        login,
        token,
        name: there["user"]
            .as_str()
            .or(Notes::of(host).get("mesa.email"))
            .map(str::to_owned),
        all: Vec::new(),
    }
}
