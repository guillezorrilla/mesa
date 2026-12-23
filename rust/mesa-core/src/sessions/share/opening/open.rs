//! A share opened: from a sealed file with its key, or by its link from the store that has it.

use std::io::IsTerminal;

use serde_json::{Value, json};

use super::received;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::share::link::{Address, At, Link, SITE};
use crate::sessions::share::seal::{self, Key, SEALED_MAX};

pub(in crate::sessions::share) fn opened(call: &Call) -> Result<Value, Failure> {
    crate::profile::managed::rules::on("sharing.enabled")?;
    let (from, key) = (call.arg("share"), call.values.value("key"));
    if from == "-" || from.contains("://") {
        if key.is_some() {
            return Err(Failure::usage(
                "a share link has its key in it: leave --key out",
            ));
        }
        return fetched(call, &given_link(from)?);
    }
    // The refusals never repeat what was given.
    let key = match key {
        None => {
            return Err(Failure::usage(
                "a sealed file opens with its key: --key <key>",
            ));
        }
        Some("-") => piped("the key")?,
        Some(key) => key.to_owned(),
    };
    let key = Key::parse(&key)
        .ok_or_else(|| Failure::usage("that is not a share's key: it has 43 characters"))?;
    let sealed = read_sealed(&crate::shared::state::absolute(from)?)?;
    received::read(&seal::company::open(&key, &sealed)?)
}

/// The share link `given` is, or stdin's for `-`, which keeps its key out of the process list.
pub(super) fn given_link(given: &str) -> Result<Link, Failure> {
    let given = match given {
        "-" => piped("the share link")?,
        link => link.to_owned(),
    };
    Link::parse(given.trim()).ok_or_else(|| {
        Failure::usage(format!(
            "that is not a whole Mesa share link: one starts with {SITE}/s/ or, from someone's own store, {SITE}/b#. If yours starts with another address of Mesa's, update Mesa"
        ))
    })
}

/// The share `link` names, from Mesa's store, or from someone's bucket once a person agreed to its
/// host.
pub(super) fn fetched(call: &Call, link: &Link) -> Result<Value, Failure> {
    crate::profile::managed::rules::on("sharing.enabled")?;
    let sealed = match &link.at {
        At::Mesa(id) => crate::sessions::share::store::fetch(&crate::sources::fetch::broker(), id)?,
        At::Bucket(address) => {
            host_agreed(call, address)?;
            crate::sessions::share::bucket::answer::fetch(address)?
        }
    };
    received::read(&seal::company::open(&link.key, &sealed)?)
}

/// A link into someone's own bucket names a host that whoever wrote it chose: nothing is asked there
/// before the person has seen it, at a terminal or as `--from-host`.
fn host_agreed(call: &Call, address: &Address) -> Result<(), Failure> {
    let host = &address.host;
    let says = format!("This share is not in Mesa's store but in someone's own, at {host}.");
    match call.values.value("from-host") {
        Some(given) if given == host => return Ok(()),
        None if !call.json && std::io::stdin().is_terminal() => {
            let question = format!("{says} Read it from there?");
            return match crate::decisions::guardrail::gate::confirm(&question) {
                true => Ok(()),
                false => Err(Failure::usage("not read")),
            };
        }
        _ => {}
    }
    let message = format!("{says} Pass --from-host {host} to read it from there");
    Err(Failure::usage(message).with(json!({"reason": "own_bucket", "host": host})))
}

fn piped(what: &str) -> Result<String, Failure> {
    let read = crate::cli::piped::read_stdin();
    let bytes = read.ok_or_else(|| Failure::usage(format!("pipe {what} in on stdin")))?;
    Ok(String::from_utf8_lossy(&bytes).trim().to_owned())
}

fn read_sealed(file: &str) -> Result<Vec<u8>, Failure> {
    use std::io::Read;
    let failed = |e: std::io::Error| {
        Failure::new(
            "not_found",
            crate::shared::state::node_error(&e, "open", file),
        )
    };
    let mut sealed = Vec::new();
    let read = std::fs::File::open(file).map_err(failed)?;
    // One byte over is enough to refuse it.
    let mut read = read.take(SEALED_MAX as u64 + 1);
    read.read_to_end(&mut sealed).map_err(failed)?;
    if sealed.len() > SEALED_MAX {
        return Err(Failure::usage(format!(
            "{file} is over the {SEALED_MAX} bytes a share may have"
        )));
    }
    Ok(sealed)
}
