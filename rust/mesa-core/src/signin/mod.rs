//! Company sign-in (CONTEXT.md, ADR-0046): a person signs in at their company's own identity provider,
//! the Mac checks the token, and a company can require it. Nothing here runs without a Managed config
//! that names a provider. Whoever starts an agent or sends to a session asks `allows`; when in doubt
//! the answer is no, and an error is never read as "not required".

mod clock;
pub mod command;
mod connect;
mod exchange;
mod kept;
mod lock;
mod provider;
mod renew;
mod token;
mod words;

pub use lock::{LOCKED, allows, may_work, tell};
pub use renew::{before_work, keep};

use crate::cli::output::Failure;
use crate::profile::managed::Managed;

/// The verified person a new record is stamped with: the issuer and their id there, never an email
/// address, which a company can give to someone else. None when no sign-in holds.
pub fn person(managed: &Managed) -> Option<String> {
    let provider = provider::of(managed)?;
    let (kept, standing) = lock::standing(&provider, managed);
    standing.ok()?;
    kept.map(|kept| kept.person.stamp())
}

/// Where `mesa doctor` says the sign-in goes, when the company names a provider.
pub fn address(managed: &Managed) -> Option<String> {
    let issuer = provider::of(managed)?.issuer;
    Some(issuer.trim_end_matches("/{tenantid}/v2.0").to_owned())
}

/// A sign-in as `managed` asks for it, tried by whoever sets it up: who it was, and the company as the
/// provider names it. Nothing of it is kept or
/// noted, and the sign-in this Mac has stays as it is.
pub(crate) fn trial(
    managed: &Managed,
    show: impl Fn(&str) -> Result<(), Failure>,
) -> Result<(Option<String>, String), Failure> {
    let none = || Failure::usage("no sign-in is set up");
    let provider = provider::of(managed).ok_or_else(none)?;
    let person = connect::tried(managed, &provider, show)?.person;
    Ok((person.email.or(person.name), person.company))
}

/// Whether `managed` names a provider nobody signed in at for real, and its name.
pub(crate) fn untested(managed: &Managed) -> Option<&'static str> {
    let provider = provider::of(managed)?;
    (!provider.tested()).then(|| provider.name())
}

/// What an administrator should know of the sign-in the managed config asks for.
pub fn warnings(managed: &Managed) -> Vec<String> {
    let Some(provider) = provider::of(managed) else {
        return Vec::new();
    };
    let mut said = Vec::new();
    if let Err(refused) = provider.usable() {
        said.push(refused.message);
    }
    if !provider.tested() {
        let name = provider.name();
        said.push(format!(
            "signIn.provider: {name} was not tried with a real account yet"
        ));
    }
    if let Err(refused) = allows(managed) {
        said.push(refused.message);
    }
    said
}
