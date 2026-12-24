//! `mesa machines delete` (ADR-0056): what is lost with a machine Mesa made at Google, then after a yes the
//! machine, its disk and its network, and a look at Google whether they are gone. An entry whose machine may
//! still cost stays, so it can be looked at again.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::gcloud::{Gcloud, pause};
use super::made::{At, Made};
use super::refused::Refused;
use super::stand::instances_page;
use super::{network, vm};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::decisions::guardrail::gate::confirm;
use crate::machines::command::note;
use crate::machines::link::{self, Link, plain};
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
        let (mut data, text) = lost(&machine, &made);
        data["message"] = json!(text);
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
        data["link"] = json!({"label": label, "url": url});
        text.push_str(&format!("\n{label}: {url}"));
    }
    let code = say_data(call.json, &data, &text);
    match state == "unsure" && !call.json {
        true => Ok(ExitCode::from(1)),
        false => Ok(code),
    }
}

/// What is on the machine and nowhere else for all Mesa knows.
fn lost(machine: &Machine, made: &Made) -> (Value, String) {
    let name = &machine.name;
    let mut data = json!({"name": name, "state": "asks"});
    let mut text = format!(
        "This deletes {name} and its disk at Google, with everything on it. It then costs nothing more."
    );
    if made.at.is_some() {
        // Nobody worked on it yet.
        return (data, text);
    }
    let there = Link::open(machine).ok().and_then(|mut link| {
        let mut ask = |args: &[&str]| -> Option<Vec<Value>> {
            let reply = link.ask(args, String::new).ok()??;
            match link::read(&reply) {
                Ok(said) => Some(said.as_array()?.clone()),
                // One without a profile yet has nothing.
                Err(failure) => (failure.details?["code"] == "not_found").then(Vec::new),
            }
        };
        Some((ask(&["projects"])?, ask(&["sessions"])?))
    });
    let copied = Copy::read(name).is_some_and(|copy| copy.at.is_some() && !copy.stopped());
    data["notesCopied"] = json!(copied);
    data["reached"] = json!(there.is_some());
    let notes = if copied {
        "Its notes are in the copy on this Mac, as they were when it was last in step."
    } else {
        "Its notes are lost too: this Mac has no copy of them."
    };
    match there {
        None => text.push_str(" Mesa could not look at what is on it: work there that you did not bring back is lost."),
        Some((projects, sessions)) => {
            let names = projects.iter().filter_map(|project| project["name"].as_str());
            let names: Vec<String> = names.map(plain).collect();
            data["projects"] = json!(names);
            data["sessions"] = json!(sessions.len());
            if !names.is_empty() {
                text.push_str(&format!(
                    " Lost, unless you pushed or brought it back: work in {}.",
                    names.join(", ")
                ));
            }
            text.push_str(&format!(" Sessions there: {}.", sessions.len()));
        }
    }
    text.push_str(&format!(" {notes}"));
    (data, text)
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
                made.keep(name)?;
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
    let left = store::list()?;
    let mut others = left.iter().filter_map(|machine| machine.google.as_ref());
    // Whoever stopped before there was a machine may choose again.
    let chooses = matches!(made.at, Some(At::Network | At::Create));
    if !chooses && !others.any(|other| other.account == made.account) {
        Gcloud::of(&made.account).sign_out();
    }
    Ok(())
}
