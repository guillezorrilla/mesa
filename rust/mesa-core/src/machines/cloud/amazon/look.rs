//! What Mesa reads before anything is made: whether `aws` is there and signed in, and whether the account can pay.

use serde_json::{Value, json};

use super::aws::{self, Who};
use super::refused::BILLING;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::cloud::made::Place;
use crate::machines::cloud::refused::Refused;
use crate::machines::cloud::stand::{self, Stand};
use crate::machines::connect::free_name;
use crate::machines::store::Machine;

/// Regions that every account has on from the start. Checked against Amazon's list on 2026-12-24.
const PLACES: [(&str, &str); 10] = [
    ("us-east-1", "Virginia"),
    ("us-west-2", "Oregon"),
    ("ca-central-1", "Montreal"),
    ("sa-east-1", "Sao Paulo"),
    ("eu-west-1", "Ireland"),
    ("eu-central-1", "Frankfurt"),
    ("ap-south-1", "Mumbai"),
    ("ap-southeast-1", "Singapore"),
    ("ap-northeast-1", "Tokyo"),
    ("ap-southeast-2", "Sydney"),
];

/// Who is signed in, with a way to pay; where it stops without.
fn ready() -> Result<Who, Box<Stand>> {
    let who = aws::who().map_err(|refused| Box::new(match refused.why {
        "signed-out" => {
            let message = "Sign in with the Amazon account that pays for it. Mesa uses this sign-in only to make, change and delete this machine.";
            Stand::new("sign-in", message, json!({}))
        }
        _ => Stand::refused("sign-in", refused, json!({})),
    }))?;
    match pays(&who) {
        Ok(()) => Ok(who),
        Err(refused) => Err(Box::new(Stand::refused(
            "billing",
            refused,
            json!({"account": who.shown}),
        ))),
    }
}

/// Refused when Amazon says that the account cannot pay. What this sign-in may not read stays open: Amazon then
/// refuses the machine itself.
fn pays(who: &Who) -> Result<(), Refused> {
    let state = aws::json(&["account", "get-account-information"]).unwrap_or(Value::Null);
    match state["AccountState"].as_str() {
        Some("PENDING_ACTIVATION") => {
            let message = "You are signed in, but Amazon is still checking this account. Look there that nothing is missing. It can take up to a day.";
            return Err(Refused::new("no-billing", message).with(BILLING));
        }
        Some("SUSPENDED" | "CLOSED") => {
            let message = "You are signed in, but this Amazon account is not active.";
            return Err(Refused::new("billing-closed", message).with(BILLING));
        }
        _ => {}
    }
    let Ok(said) = aws::json(&["payments", "list-payment-instruments"]) else {
        return Ok(());
    };
    let Some(all) = said["paymentInstrumentSummaries"].as_array() else {
        return Ok(());
    };
    if all.iter().any(|way| way["status"] == "ACTIVE") {
        return Ok(());
    }
    // In an organization another account may pay.
    let payer = aws::json(&["organizations", "describe-organization"]).unwrap_or(Value::Null);
    let payer = payer["Organization"]["MasterAccountId"].as_str();
    if payer.is_some_and(|payer| payer != who.account) {
        return Ok(());
    }
    let message = "You are signed in, but this Amazon account has no working payment method. Amazon asks for a card before it creates any machine.";
    Err(Refused::new("no-billing", message).with(BILLING))
}

pub fn look(known: &[Machine]) -> Stand {
    match ready() {
        Err(stand) => *stand,
        Ok(who) => stand::choose(json!({
            "account": who.shown,
            "name": free_name("my-machine", known),
            "places": stand::places(&PLACES),
        })),
    }
}

pub fn place(call: &Call, _known: &[Machine]) -> Result<Result<Place, Stand>, Failure> {
    let zone = stand::place(call, &PLACES)?;
    Ok(ready().map_err(|stand| *stand).map(|who| Place {
        project: who.account.clone(),
        account: who.account,
        billing: None,
        project_made: false,
        zone: zone.to_owned(),
    }))
}
