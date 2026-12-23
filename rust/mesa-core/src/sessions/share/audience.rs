//! Who can open a share: anyone with its link, or the people of the company alone, which the Managed
//! config can demand. It is settled before the session is sealed, and what fails never widens it.

use serde_json::Value;

use super::seal::company::Company;
use super::seal::{self, Key};
use crate::cli::output::Failure;
use crate::profile::managed::{self, Managed, rules};

const KEY: &str = "sharing.audience";

pub(super) enum Audience {
    Link,
    Company(Company),
}

/// Whether the company allows shares for its own people alone.
fn forced(managed: Option<&Managed>) -> bool {
    managed.is_some_and(|m| m.only(KEY) == "company")
}

fn refused() -> Failure {
    let what = "A share that anyone with its link can read is not allowed";
    rules::blocked(KEY, what)
}

/// Whether `share`, one this Mac made, is for the company alone. One from before there was a choice is not.
fn is_company(share: &Value) -> bool {
    share["audience"] == "company"
}

/// `link` or `company`, of a share or what is told of one.
pub(super) fn name_of(share: &Value) -> &'static str {
    match is_company(share) {
        true => "company",
        false => "link",
    }
}

/// Refuses `share`, one already made, when it is open and the company allows none that is.
pub(super) fn may_keep(share: &Value) -> Result<(), Failure> {
    match !is_company(share) && forced(managed::current()?.as_ref()) {
        true => Err(refused()),
        false => Ok(()),
    }
}

impl Audience {
    /// Of a new share: the one `asked` for, else the company where this Mac has its key.
    pub(super) fn chosen(asked: Option<&str>) -> Result<Audience, Failure> {
        let managed = managed::current()?;
        let company = managed.as_ref().and_then(Company::of);
        match (asked, company) {
            (Some("link"), _) if forced(managed.as_ref()) => Err(refused()),
            (Some("link"), _) => Ok(Audience::Link),
            (None | Some("company"), Some(company)) => Ok(Audience::Company(company)),
            (None, None) if !forced(managed.as_ref()) => Ok(Audience::Link),
            (None | Some("company"), None) => Err(no_key()),
            (Some(other), _) => {
                let message = format!("--audience is company or link, not {other}");
                Err(Failure::usage(message))
            }
        }
    }

    /// Of new bytes for `share`, one this Mac made: the same people as before.
    pub(super) fn of(share: &Value) -> Result<Audience, Failure> {
        may_keep(share)?;
        match is_company(share) {
            true => Audience::chosen(Some("company")),
            false => Ok(Audience::Link),
        }
    }

    pub(super) fn name(&self) -> &'static str {
        match self {
            Audience::Link => "link",
            Audience::Company(_) => "company",
        }
    }

    /// Who can read it, for one who has `what` ("the link").
    pub(super) fn reads(&self, what: &str) -> String {
        match self {
            Audience::Link => format!("Anyone with {what} can read it"),
            Audience::Company(company) => format!(
                "Only {} can read it, with {what}, in Mesa on their work Mac",
                company.people()
            ),
        }
    }

    pub(super) fn seal(&self, key: &Key, plain: &[u8]) -> Result<Vec<u8>, Failure> {
        match self {
            Audience::Link => seal::seal(key, plain),
            Audience::Company(company) => company.seal(key, plain),
        }
    }
}

fn no_key() -> Failure {
    Failure::usage(
        "this Mac has no company key, so it cannot seal a share for your company alone: your device management delivers one as sharing.companyKeys",
    )
}
