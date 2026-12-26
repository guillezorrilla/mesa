//! Where the person wants the machine at Google, checked. Google is only read here.

use serde_json::json;

use super::gcloud::{self, Gcloud};
use super::places::PLACES;
use super::{look, projects};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::cloud::made::{Place, plain};
use crate::machines::cloud::refused::Refused;
use crate::machines::cloud::stand::{self, Stand};
use crate::machines::store::Machine;

pub fn place(call: &Call, known: &[Machine]) -> Result<Result<Place, Stand>, Failure> {
    let zone = stand::place(call, &PLACES)?;
    let refused = |refused: Refused| Ok(Err(Stand::refused("choose", refused, json!({}))));
    let account = match gcloud::account() {
        Ok(Some(account)) => account,
        Ok(None) => return Ok(Err(look::look(known))),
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
            let billing = stand::payer(call, &open)?;
            let empty = match projects::empty(&google, known) {
                Ok(empty) => empty,
                Err(why) => return refused(why),
            };
            let made = empty.is_some();
            let project = match empty {
                Some(project) => project,
                None => projects::new()?,
            };
            (project, Some(billing), made)
        }
    };
    Ok(Ok(Place {
        account,
        project,
        billing,
        project_made,
        zone: zone.to_owned(),
    }))
}
