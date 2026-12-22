//! The bots of a Company library: `bots/<name>.json`, the file of `mesa bots export`. A person installs one
//! from the list, takes what the company improves in it field by field, and proposes a change to it.

pub(crate) mod accept;
pub(crate) mod apply;
pub(crate) mod command;
pub(crate) mod content;
pub(crate) mod improve;
pub(crate) mod install;
pub(crate) mod link;
pub(crate) mod parts;
pub(crate) mod propose;
pub(crate) mod shelf;
pub(crate) mod words;

/// The name of exactly `text`, by which a person says what they read.
pub(crate) fn digest(text: &[u8]) -> String {
    let hash = ring::digest::digest(&ring::digest::SHA256, text);
    hash.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}
