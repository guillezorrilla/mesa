//! What the person chose, checked and written down as the machine that will be made. Google is only read here.

use serde_json::json;

use super::create::Given;
use super::gcloud::{self, Gcloud};
use super::look;
use super::made::{At, Made, plain};
use super::places::PLACES;
use super::refused::Refused;
use super::stand::Stand;
use super::vm;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::own::address::Address;
use crate::machines::store::{self, Machine, Way};
use crate::shared::hash::hex;

pub(super) fn begin(call: &Call, given: &Given, known: &[Machine]) -> Result<Stand, Failure> {
    let name = given.name.as_deref();
    let name = name.ok_or_else(|| Failure::usage("give it a name with --name"))?;
    let letters = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let starts = name.starts_with(|c: char| c.is_ascii_lowercase());
    if !starts || name.len() > 40 || name.ends_with('-') || !name.bytes().all(letters) {
        return Err(Failure::usage(
            "A name has up to 40 small letters, digits and dashes, starts with a letter and does not end with a dash.",
        ));
    }
    let zone = call.values.value("place").unwrap_or(PLACES[0].0);
    if !PLACES.iter().any(|(known, _)| *known == zone) {
        let all: Vec<&str> = PLACES.iter().map(|(zone, _)| *zone).collect();
        return Err(Failure::usage(format!(
            "no place {zone}: {}",
            all.join(", ")
        )));
    }
    let refused = |refused: Refused| Ok(Stand::refused("choose", refused, json!({"name": name})));
    let account = match gcloud::account() {
        Ok(Some(account)) => account,
        Ok(None) => return Ok(look::look(known)),
        Err(why) => return refused(why),
    };
    let google = Gcloud::of(&account);
    let (project, billing, project_made) = match call.values.value("project") {
        Some(project) if plain(project) => (project.to_owned(), None, false),
        Some(_) => return Err(Failure::usage("--project takes the id of a project")),
        None => {
            let open = match look::billing(&google) {
                Ok(open) => open,
                Err(why) => return refused(why),
            };
            let ids: Vec<&str> = open
                .iter()
                .filter_map(|account| account["id"].as_str())
                .collect();
            let billing = match (call.values.value("billing"), ids.as_slice()) {
                (Some(given), ids) if ids.contains(&given) => given,
                (None, [one]) => one,
                _ => {
                    return Err(Failure::usage(format!(
                        "say which billing account pays, with --billing: {}",
                        ids.join(", ")
                    )));
                }
            };
            let empty = match look::empty_project(&google, known) {
                Ok(empty) => empty,
                Err(why) => return refused(why),
            };
            let made = empty.is_some();
            let new = format!(
                "mesa-machine-{}",
                hex(&crate::shared::random::bytes::<4>()?)
            );
            (empty.unwrap_or(new), Some(billing.to_owned()), made)
        }
    };
    let address = Address::read(&format!(
        "{}@{name}.{}",
        vm::USER,
        project.replace(':', ".")
    ));
    let address = address.ok_or_else(|| Failure::usage("--project takes the id of a project"))?;
    let mut machine = Machine::checked(name, Way::Own(address), "default")?;
    machine.google = Some(Made {
        account,
        project,
        billing,
        project_made,
        zone: zone.to_owned(),
        mark: Made::mark()?,
        at: Some(At::Network),
        instance: None,
        disk: None,
        address: None,
        open: false,
    });
    store::add(&machine)?;
    Ok(Stand::part(name, At::Network))
}
