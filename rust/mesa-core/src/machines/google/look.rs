//! What Mesa reads before anything is made: whether `gcloud` is there and signed in, whether there is a way to
//! pay, and what there is to choose from. It changes nothing at Google.

use serde_json::{Value, json};

use super::gcloud::{self, Gcloud};
use super::places;
use super::refused::{BILLING, Refused};
use super::stand::Stand;
use crate::machines::connect::free_name;
use crate::machines::store::Machine;

/// The label of a project that Mesa made for a machine.
const OURS: &str = "machine";

pub fn look(known: &[Machine]) -> Stand {
    let account = match gcloud::account() {
        Ok(Some(account)) => account,
        Ok(None) => {
            let message = "Sign in with the Google account that pays for it. Mesa uses this sign-in only to make, reach and delete this machine.";
            return Stand::new("sign-in", message, json!({}));
        }
        Err(refused) => return Stand::refused("sign-in", refused, json!({})),
    };
    let google = Gcloud::of(&account);
    let more = json!({"account": account});
    let billing = match billing(&google) {
        Ok(billing) => billing,
        Err(refused) => return Stand::refused(at(&refused, "billing"), refused, more),
    };
    let projects = match projects(&google) {
        Ok(projects) => projects,
        Err(refused) => return Stand::refused(at(&refused, "choose"), refused, more),
    };
    let theirs = projects
        .iter()
        .filter(|project| project["labels"]["mesa"] != OURS);
    let theirs: Vec<Value> = theirs
        .map(|project| {
            let id = &project["projectId"];
            let name = if project["name"].is_string() {
                &project["name"]
            } else {
                id
            };
            json!({"id": id, "name": name})
        })
        .collect();
    let more = json!({
        "account": account,
        "name": free_name("my-machine", known),
        "places": places::json(),
        "billing": billing,
        "projects": theirs,
    });
    Stand::new(
        "choose",
        "Choose a name and a place. It costs money until you delete it.",
        more,
    )
}

fn at(refused: &Refused, at: &'static str) -> &'static str {
    match refused.why {
        "signed-out" => "sign-in",
        _ => at,
    }
}

/// The billing accounts that can pay; a refusal when there is none.
pub fn billing(google: &Gcloud) -> Result<Vec<Value>, Refused> {
    let all = google.list(&["billing", "accounts", "list"])?;
    let open: Vec<Value> = all
        .iter()
        .filter(|account| account["open"] == true)
        .filter_map(|account| {
            let id = account["name"]
                .as_str()?
                .trim_start_matches("billingAccounts/");
            Some(json!({"id": id, "name": account["displayName"].as_str().unwrap_or(id)}))
        })
        .collect();
    if open.is_empty() {
        let (why, message) = match all.is_empty() {
            true => (
                "no-billing",
                "You are signed in, but this Google account has no active billing account. Google asks for one, with a card, before it creates any machine.",
            ),
            false => (
                "billing-closed",
                "You are signed in, but the billing account of this Google account is closed. Google asks for an active one, with a card, before it creates any machine.",
            ),
        };
        return Err(Refused::new(why, message).with(BILLING));
    }
    Ok(open)
}

fn projects(google: &Gcloud) -> Result<Vec<Value>, Refused> {
    let mut all = google.list(&["projects", "list"])?;
    all.retain(|project| {
        let active = project["lifecycleState"]
            .as_str()
            .is_none_or(|state| state == "ACTIVE");
        active && project["projectId"].is_string()
    });
    Ok(all)
}

/// A project Mesa made for an earlier machine that has none now.
pub fn empty_project(google: &Gcloud, known: &[Machine]) -> Result<Option<String>, Refused> {
    for project in projects(google)? {
        let id = project["projectId"].as_str().unwrap_or_default();
        let used = known.iter().filter_map(|machine| machine.google.as_ref());
        if project["labels"]["mesa"] != OURS || used.into_iter().any(|made| made.project == id) {
            continue;
        }
        let of = format!("--project={id}");
        let empty = match google.list(&["compute", "instances", "list", &of]) {
            Ok(machines) => machines.is_empty(),
            // One where nothing was ever turned on.
            Err(refused) => refused.why == "service-off",
        };
        if empty {
            return Ok(Some(id.to_owned()));
        }
    }
    Ok(None)
}
