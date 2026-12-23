//! Mesa's secrets, each under a service and an account: the login Keychain on a Mac (mac.rs), a file
//! only its owner can read on Linux (files.rs, ADR-0049). Callers do not learn which.

mod files;
mod mac;

use std::process::ExitCode;

use crate::shared::system::{self, System};

pub use files::{Found, check, is_the_folder};

/// `get`: the item's value, `None` when there is none.
pub fn get(service: &str, account: &str) -> Option<Result<Option<String>, String>> {
    match system::here() {
        System::Mac => mac::get(service, account),
        System::Linux => Some(files::get(service, account)),
    }
}

/// `set`: values are printable ASCII.
pub fn set(service: &str, account: &str, value: &str) -> Option<Result<(), String>> {
    if !value.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        return Some(Err("a Keychain value must be printable ASCII".into()));
    }
    match system::here() {
        System::Mac => mac::set(service, account, value),
        System::Linux => Some(files::set(service, account, value)),
    }
}

/// `delete`: false when there was nothing to delete.
pub fn delete(service: &str, account: &str) -> Option<Result<bool, String>> {
    match system::here() {
        System::Mac => mac::delete(service, account),
        System::Linux => Some(files::delete(service, account)),
    }
}

/// `text` about the Keychain, as this system keeps secrets.
pub(crate) fn said(text: &str) -> String {
    if !system::linux() {
        return text.to_owned();
    }
    [
        "this Mac's Keychain",
        "This Mac's Keychain",
        "the Keychain",
        "The Keychain",
    ]
    .iter()
    .fold(text.to_owned(), |text, name| {
        text.replace(name, "~/.mesa/secrets")
    })
}

/// The Keychain's answer, `None` (one this module did not read) as its error.
pub fn answered<T>(read: Option<Result<T, String>>) -> Result<T, String> {
    read.unwrap_or_else(|| Err("the Keychain's answer could not be read".into()))
}

/// `answered`, its failure as a command refuses with it.
pub(crate) fn asked<T>(read: Option<Result<T, String>>) -> Result<T, crate::cli::output::Failure> {
    answered(read).map_err(crate::cli::output::Failure::internal)
}

/// A Keychain failure as the command's answer: core's MesaError('internal').
pub fn failed(json: bool, message: &str) -> ExitCode {
    crate::cli::output::fail(json, "internal", message)
}
