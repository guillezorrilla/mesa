//! `mesa machines delete` (ADR-0058): what is lost with a machine Mesa made at a cloud, then after a yes the
//! machine, its disk and its network, and a look there whether they are gone. An entry whose machine may
//! still cost stays, so it can be looked at again.

use std::process::ExitCode;

use serde_json::json;

use super::lost::lost;
use super::made::{At, Made};
use super::now::{self, Now};
use super::stand::link_json;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::decisions::guardrail::gate::confirm;
use crate::machines::command::note;
use crate::machines::own::key;
use crate::machines::store::{self, Machine, Way};
use crate::machines::vault_copy::Copy;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Deleting a machine")?;
    if call.values.given("yes") {
        now::over(call.arg("name"));
    }
    let machine = store::find(call.arg("name"))?;
    let name = &machine.name;
    let Some(made) = machine.made.clone() else {
        return Err(Failure::usage(format!(
            "Mesa did not make {name}, so it does not delete it. Delete it where you made it, then take it off this Mac with mesa machines remove {name}"
        )));
    };
    let cloud = made.cloud();
    let short = cloud.words().short;
    if !call.values.given("yes") {
        let (data, text) = lost(&machine, &made);
        if call.json {
            return Ok(say_data(true, &data, &text));
        }
        eprintln!("{text}");
        if !confirm(&format!("Delete {name} and its disk at {short}?")) {
            return Err(Failure::usage("nothing was deleted"));
        }
    }
    let project = made.project.clone();
    let page = cloud.page(&made);
    let ours = made.project_made;
    let _now = Now::of(name);
    now::says(name, "Shutting the machine down and deleting it");
    let (state, why, mut message, link) = match cloud.gone(name, made.clone()) {
        Ok(left) => {
            forget(call, &machine, &made)?;
            let mut message = match made.at {
                Some(At::Network) => {
                    format!("No machine was made for {name}, and nothing costs money.")
                }
                _ => format!("{name} and its disk are gone at {short}, and cost nothing more."),
            };
            if let Some(left) = left {
                message.push_str(&format!(" {left}"));
            }
            if ours {
                message.push_str(&format!(
                    " The empty project {project} stays there. It costs nothing, and Mesa uses it for your next machine."
                ));
            }
            ("gone", None, message, None)
        }
        Err(refused) => {
            let link = match refused.link {
                Some((label, url)) => (label, url.to_owned()),
                None => page,
            };
            let message = match refused.why {
                "address" => refused.message,
                _ => format!("{} {name} may still cost money.", refused.message),
            };
            ("unsure", Some(refused.why), message, Some(link))
        }
    };
    if let Some(copy) = Copy::read(name).filter(|_| state == "gone") {
        message.push_str(&format!(
            " The copy of its notes stays at {}",
            copy.folder.display()
        ));
    }
    let mut data = json!({"name": name, "state": state, "message": message});
    let mut text = message;
    if let Some(why) = why {
        data["why"] = json!(why);
    }
    if let Some((label, url)) = link {
        data["link"] = link_json(label, &url);
        text.push_str(&format!("\n{label}: {url}"));
    }
    let code = say_data(call.json, &data, &text);
    match state == "unsure" && !call.json {
        true => Ok(ExitCode::from(1)),
        false => Ok(code),
    }
}

/// Takes it off this Mac, and the sign-in with the last one.
fn forget(call: &Call, machine: &Machine, made: &Made) -> Result<(), Failure> {
    if let Way::Own(address) = &machine.way {
        key::forget(address)?;
    }
    store::remove(&machine.name)?;
    note(call, "machine.deleted", machine);
    if !call.values.given("keep-sign-in") {
        sign_out(made)?;
    }
    Ok(())
}

/// Takes the sign-in back when no machine here needs it any more.
pub fn sign_out(made: &Made) -> Result<(), Failure> {
    let left = store::list()?;
    let others = left.iter().filter_map(|machine| machine.made.as_ref());
    let others: Vec<&Made> = others.filter(|other| other.cloud == made.cloud).collect();
    made.cloud().sign_out(made, &others);
    Ok(())
}
