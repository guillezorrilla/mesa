//! `mesa machines delete` (ADR-0058): what is lost with a machine Mesa made at Google, then after a yes the
//! machine, its disk and its network, and a look at Google whether they are gone. An entry whose machine may
//! still cost stays, so it can be looked at again.

use std::process::ExitCode;

use serde_json::json;

use super::gcloud::{Gcloud, pause};
use super::lost::lost;
use super::made::{At, Made};
use super::refused::Refused;
use super::stand::{instances_page, link_json};
use super::{network, vm};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::decisions::guardrail::gate::confirm;
use crate::machines::command::note;
use crate::machines::own::key;
use crate::machines::store::{self, Machine, Way};
use crate::machines::vault_copy::Copy;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Deleting a machine")?;
    let machine = store::find(call.arg("name"))?;
    let name = &machine.name;
    let Some(made) = machine.google.clone() else {
        return Err(Failure::usage(format!(
            "Mesa did not make {name}, so it does not delete it. Delete it where you made it, then take it off this Mac with mesa machines remove {name}"
        )));
    };
    if !call.values.given("yes") {
        let (data, text) = lost(&machine, &made);
        if call.json {
            return Ok(say_data(true, &data, &text));
        }
        eprintln!("{text}");
        if !confirm(&format!("Delete {name} and its disk at Google?")) {
            return Err(Failure::usage("nothing was deleted"));
        }
    }
    let project = made.project.clone();
    let page = instances_page(&made);
    let ours = made.project_made;
    let (state, why, mut message, link) = match gone(name, made.clone()) {
        Ok(left) => {
            forget(call, &machine, &made)?;
            let mut message = match made.at {
                Some(At::Network) => {
                    format!("No machine was made for {name}, and nothing costs money.")
                }
                _ => format!("{name} and its disk are gone at Google, and cost nothing more."),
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

/// Deletes all that Mesa made for the machine and reads at Google that it is gone; what is left and free.
fn gone(name: &str, mut made: Made) -> Result<Option<String>, Refused> {
    let google = Gcloud::of(&made.account);
    let free = |made: &Made, refused: Refused| {
        format!(
            "Its network, {}, may still be in the project {}. A network costs nothing. {}",
            made.named(),
            made.project,
            refused.message
        )
    };
    if made.at == Some(At::Network) {
        // Nothing that costs was asked for. In a project of Mesa's own the rest stays with it.
        let left = network::open_up(&google, &made).err();
        return Ok(left
            .filter(|_| made.billing.is_none())
            .map(|refused| free(&made, refused)));
    }
    let mut found = vm::find(&google, name, &made)?;
    let mut seen = made.instance.is_some();
    let mut left = None;
    for more in (0..3).rev() {
        if let Some(vm) = &found.vm {
            seen = true;
            if vm.address.is_some() {
                made.address = vm.address.clone();
                store::keep_made(name, &made)?;
            }
        }
        vm::delete(&google, name, &made, &found)?;
        // Without its network a machine that was asked for and is not seen yet cannot be made any more.
        left = network::open_up(&google, &made).err();
        if more == 0 || left.as_ref().is_none_or(|refused| refused.why != "busy") {
            break;
        }
        pause();
        found = vm::find(&google, name, &made)?;
    }
    let still = vm::find(&google, name, &made)?;
    if still.vm.is_some() || still.disk.is_some() || left.is_some() && !seen {
        return Err(Refused::new(
            "still-there",
            "Google does not show it as gone yet. Look again in a minute.",
        ));
    }
    if let Some(address) = vm::kept_address(&google, &made)? {
        let message = format!(
            "The machine and its disk are gone, but its address was kept at Google as {address}, which costs money by itself. Mesa did not keep it, so it does not delete it: release it at Google, then look again."
        );
        let url = "https://console.cloud.google.com/networking/addresses/list";
        return Err(Refused::new("address", message).with(("Open the addresses", url)));
    }
    Ok(left.map(|refused| free(&made, refused)))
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
    let mut others = left
        .iter()
        .filter_map(|machine| machine.google.as_ref())
        .peekable();
    if others.peek().is_none() {
        Gcloud::sign_out_all();
    } else if !others.any(|other| other.account == made.account) {
        Gcloud::of(&made.account).sign_out();
    }
    Ok(())
}
