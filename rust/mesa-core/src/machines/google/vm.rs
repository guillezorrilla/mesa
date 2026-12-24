//! The machine itself and its disk at Google: made once, found again by Mesa's mark and Google's id, and deleted
//! only when both are right.

use serde_json::Value;

use super::gcloud::Gcloud;
use super::made::Made;
use super::refused::Refused;
use crate::machines::own::address::Address;
use crate::machines::own::key;

/// The user Mesa signs in as. Google's own program on the machine makes it, with `sudo`.
pub const USER: &str = "mesa";

/// What of a machine is there.
#[derive(Default)]
pub struct Found {
    pub vm: Option<Vm>,
    /// The id of its disk.
    pub disk: Option<String>,
}

pub struct Vm {
    id: String,
    /// What it is called now: somebody may have given its name to another.
    name: String,
    zone: String,
    pub address: Option<String>,
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn of(made: &Made) -> String {
    format!("--project={}", made.project)
}

/// Looks through the whole project: a filter of Google's that reads otherwise than Mesa thinks would say that
/// nothing is there.
pub fn find(google: &Gcloud, name: &str, made: &Made) -> Result<Found, Refused> {
    let mut found = Found::default();
    for vm in google.list(&["compute", "instances", "list", &of(made)])? {
        let marked = vm["labels"]["mesa"] == made.mark.as_str();
        let id = text(&vm["id"]).ok_or_else(Refused::unread)?;
        let ours = match &made.instance {
            Some(known) => *known == id,
            None => marked && vm["name"] == name,
        };
        if !ours {
            continue;
        }
        if !marked {
            let message = format!(
                "The label mesa was changed on {name} at Google, so Mesa cannot be sure that it made this machine and leaves it as it is."
            );
            return Err(Refused::new("not-ours", message));
        }
        let zone = vm["zone"].as_str().unwrap_or(&made.zone);
        found.vm = Some(Vm {
            id,
            name: text(&vm["name"]).ok_or_else(Refused::unread)?,
            zone: zone.rsplit('/').next().unwrap_or(zone).to_owned(),
            address: text(&vm["networkInterfaces"][0]["accessConfigs"][0]["natIP"]),
        });
    }
    let named = made.named();
    for disk in google.list(&["compute", "disks", "list", &of(made)])? {
        let id = text(&disk["id"]).ok_or_else(Refused::unread)?;
        if disk["name"] == named.as_str() && made.disk.as_ref().is_none_or(|known| *known == id) {
            found.disk = Some(id);
        }
    }
    Ok(found)
}

/// Makes it, unless an earlier run did, and keeps its ids.
pub fn create(
    google: &Gcloud,
    name: &str,
    address: &Address,
    made: &mut Made,
) -> Result<(), Refused> {
    if !key::is_there(address)? {
        // The machine's own key is known once it runs.
        key::make(address, "")?;
    }
    let mut found = find(google, name, made)?;
    if found.vm.is_none() {
        if found.disk.is_some() {
            delete_disk(google, made)?;
        }
        let asked = ask(google, name, &key::public(address)?, made);
        found = find(google, name, made)?;
        if found.vm.is_none() {
            return Err(match asked {
                Ok(()) => Refused::unread(),
                Err(refused) if refused.why == "exists" => Refused::new(
                    "name",
                    format!(
                        "A machine called {name} is in this project at Google already. Choose another name."
                    ),
                ),
                Err(refused) => refused,
            });
        }
    }
    if let Some(vm) = found.vm {
        made.instance = Some(vm.id);
        made.address = vm.address;
    }
    made.disk = found.disk;
    Ok(())
}

/// Ubuntu, with an address of its own that ends with it, as it must reach the internet, and no port that is open.
/// Programs on it get no access to the account at Google.
fn ask(google: &Gcloud, name: &str, public: &str, made: &Made) -> Result<(), Refused> {
    let ours = made.named();
    google.run(&[
        "compute",
        "instances",
        "create",
        name,
        &of(made),
        &format!("--zone={}", made.zone),
        "--machine-type=e2-medium",
        &format!(
            "--create-disk=boot=yes,auto-delete=yes,name={ours},image-family=ubuntu-2404-lts-amd64,image-project=ubuntu-os-cloud,size=30GB,type=pd-balanced"
        ),
        &format!("--network-interface=network={ours},subnet={ours},stack-type=IPV4_ONLY"),
        "--no-service-account",
        "--no-scopes",
        &format!("--labels=mesa={}", made.mark),
        // Nobody else's key of the project opens it, and it tells Google the key it answers with.
        &format!(
            "--metadata=enable-oslogin=FALSE,block-project-ssh-keys=TRUE,serial-port-enable=FALSE,enable-guest-attributes=TRUE,ssh-keys={USER}:{public}"
        ),
    ])
}

fn delete_disk(google: &Gcloud, made: &Made) -> Result<(), Refused> {
    let zone = format!("--zone={}", made.zone);
    let gone = google.run(&[
        "compute",
        "disks",
        "delete",
        &made.named(),
        &zone,
        &of(made),
    ]);
    gone.or_else(|refused| {
        if refused.why == "missing" {
            Ok(())
        } else {
            Err(refused)
        }
    })
}

/// Deletes what `found` has.
pub fn delete(google: &Gcloud, name: &str, made: &Made, found: &Found) -> Result<(), Refused> {
    if let Some(vm) = &found.vm {
        let zone = format!("--zone={}", vm.zone);
        let args = [
            "compute",
            "instances",
            "delete",
            &vm.name,
            &zone,
            &of(made),
            "--delete-disks=boot",
        ];
        match google.run(&args) {
            Err(refused) if refused.why != "missing" => return Err(refused),
            _ => {}
        }
    }
    let left = find(google, name, made)?;
    // A machine that is still there holds its disk.
    match (left.vm, left.disk) {
        (None, Some(_)) => delete_disk(google, made),
        _ => Ok(()),
    }
}

/// The name of an address somebody kept there that is the machine's: it costs after the machine is gone.
pub fn kept_address(google: &Gcloud, made: &Made) -> Result<Option<String>, Refused> {
    let Some(address) = &made.address else {
        return Ok(None);
    };
    let kept = google.list(&["compute", "addresses", "list", &of(made)])?;
    let same = kept.iter().find(|kept| kept["address"] == address.as_str());
    Ok(same.map(|kept| text(&kept["name"]).unwrap_or_else(|| address.clone())))
}
