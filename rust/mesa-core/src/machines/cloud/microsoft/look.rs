//! What Mesa reads before anything is made: whether `az` is there and signed in, and which subscriptions can pay.

use serde_json::{Value, json};

use super::az;
use super::refused::BILLING;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::cloud::made::{Place, plain};
use crate::machines::cloud::refused::Refused;
use crate::machines::cloud::stand::{self, Stand};
use crate::machines::connect::free_name;
use crate::machines::store::Machine;

/// Checked against Microsoft's list on 2026-12-24.
const PLACES: [(&str, &str); 13] = [
    ("eastus2", "Virginia"),
    ("westus2", "Washington"),
    ("canadacentral", "Toronto"),
    ("mexicocentral", "Queretaro"),
    ("brazilsouth", "Sao Paulo"),
    ("northeurope", "Ireland"),
    ("germanywestcentral", "Frankfurt"),
    ("spaincentral", "Madrid"),
    ("southafricanorth", "Johannesburg"),
    ("centralindia", "Pune"),
    ("southeastasia", "Singapore"),
    ("japaneast", "Tokyo"),
    ("australiaeast", "Sydney"),
];

/// Who is signed in, and the subscriptions that can pay; where it stops without.
fn ready() -> Result<(String, Vec<Value>), Box<Stand>> {
    let sign_in = |refused: Refused| Box::new(Stand::refused("sign-in", refused, json!({})));
    let ask = || {
        let message = "Sign in with the Microsoft account that pays for it. Mesa uses this sign-in only to make, change and delete this machine.";
        Box::new(Stand::new("sign-in", message, json!({})))
    };
    let all = match az::json(&["account", "list", "--all", "--refresh"]) {
        Ok(Value::Array(all)) if !all.is_empty() => all,
        Ok(_) => return Err(ask()),
        Err(refused) if refused.why == "signed-out" => return Err(ask()),
        Err(refused) => return Err(sign_in(refused)),
    };
    let account = all[0]["user"]["name"].as_str().filter(|name| plain(name));
    let account = account.unwrap_or("this-account").to_owned();
    let open: Vec<Value> = all
        .iter()
        .filter(|one| matches!(one["state"].as_str(), Some("Enabled" | "PastDue")))
        .filter_map(|one| {
            let (id, name) = (one["id"].as_str()?, one["name"].as_str()?);
            // An account with no subscription is listed under such a name.
            let real = plain(id) && !name.starts_with("N/A(");
            real.then(|| json!({"id": id, "name": crate::machines::link::plain(name)}))
        })
        .collect();
    if open.is_empty() {
        let message = "You are signed in, but this Microsoft account has no active subscription. Azure needs one, with a card, before it creates any machine.";
        let refused = Refused::new("no-billing", message).with(BILLING);
        return Err(Box::new(Stand::refused(
            "billing",
            refused,
            json!({"account": account}),
        )));
    }
    Ok((account, open))
}

pub fn look(known: &[Machine]) -> Stand {
    match ready() {
        Err(stand) => *stand,
        Ok((account, open)) => stand::choose(json!({
            "account": account,
            "name": free_name("my-machine", known),
            "places": stand::places(&PLACES),
            "billing": open,
        })),
    }
}

pub fn place(call: &Call) -> Result<Result<Place, Stand>, Failure> {
    let zone = stand::place(call, &PLACES)?;
    let (account, open) = match ready() {
        Ok(ready) => ready,
        Err(stand) => return Ok(Err(*stand)),
    };
    let project = stand::payer(call, &open)?;
    Ok(Ok(Place {
        account,
        project,
        billing: None,
        project_made: false,
        zone: zone.to_owned(),
    }))
}
