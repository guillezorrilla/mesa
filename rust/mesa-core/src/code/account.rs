//! Whether a host's own program is signed in, as it says itself.

use serde_json::Value;

use super::hosts::Host;
use crate::shared::process::run;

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
}

pub fn read(host: &Host) -> Account {
    if !crate::shared::programs::which::on_path(host.tool) {
        return Account {
            login: Login::None,
            token: Login::None,
            name: None,
        };
    }
    match host.token {
        None => github(),
        Some(_) => atlassian(),
    }
}

fn github() -> Account {
    let account = |login, name| Account {
        login,
        token: login,
        name,
    };
    let Some(status) = crate::prs::accounts::status() else {
        // A gh from before `--json` says it with its exit alone.
        let args = ["auth", "status", "--hostname", "github.com"];
        return match run("gh", &args, 20) {
            Some(ran) if ran.ok => account(Login::Works, None),
            Some(_) => account(Login::None, None),
            None => account(Login::Unknown, None),
        };
    };
    let all = status["hosts"]["github.com"].as_array();
    let Some(used) = all.and_then(|all| all.iter().find(|one| one["active"] == true)) else {
        return account(Login::None, None);
    };
    let login = match used["state"].as_str() {
        Some("success") => Login::Works,
        Some("error") => Login::Ended,
        _ => Login::Unknown,
    };
    account(login, used["login"].as_str().map(str::to_owned))
}

fn atlassian() -> Account {
    let said = run("twg", &["doctor", "--output", "json"], 30);
    let said: Option<Value> = said.and_then(|ran| serde_json::from_str(&ran.stdout).ok());
    let said = said.map_or(Value::Null, |mut said| said["data"].take());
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
        // Atlassian answers the login beside it, so it is the token.
        Some(_) if login == Login::Works => Login::Ended,
        _ => Login::Unknown,
    };
    Account {
        login,
        token,
        name: there["user"].as_str().map(str::to_owned),
    }
}
