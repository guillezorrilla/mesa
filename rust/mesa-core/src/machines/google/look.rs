//! What Mesa reads before anything is made: whether `gcloud` is there and signed in, whether there is a way to
//! pay, and what there is to choose from. It changes nothing at Google.

use serde_json::{Value, json};

use super::gcloud::{self, Gcloud};
use super::refused::{BILLING, Refused};
use super::stand::Stand;
use super::{places, projects};
use crate::machines::connect::free_name;
use crate::machines::store::Machine;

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
    let projects = match projects::list(&google) {
        Ok(projects) => projects,
        Err(refused) => return Stand::refused(at(&refused, "choose"), refused, more),
    };
    let ours = projects::made();
    let theirs = projects.iter().filter(|project| {
        !ours
            .iter()
            .any(|made| project["projectId"] == made.as_str())
    });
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
