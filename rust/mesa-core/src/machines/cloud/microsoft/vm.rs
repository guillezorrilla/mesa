//! The machine itself at Microsoft, in its own resource group: made once, and found again there.

use serde_json::Value;

use super::az::Az;
use super::network;
use crate::machines::cloud::USER;
use crate::machines::cloud::made::{Made, plain};
use crate::machines::cloud::reach::HostKey;
use crate::machines::cloud::refused::Refused;
use crate::machines::own::address::Address;
use crate::machines::own::key;

pub fn find(az: &Az, name: &str, made: &Made) -> Result<Option<Value>, Refused> {
    if !network::is_there(az, made)? {
        return Ok(None);
    }
    let named = made.named();
    let all = az.ask(&["vm", "list", "--resource-group", &named, "--show-details"])?;
    let all = all.as_array().ok_or_else(|| Refused::unread("Microsoft"))?;
    Ok(all.iter().find(|vm| vm["name"] == name).cloned())
}

/// Makes it, unless an earlier run did.
pub fn create(az: &Az, name: &str, key: &Address, made: &mut Made) -> Result<(), Refused> {
    if find(az, name, made)?.is_none() {
        let asked = ask(az, name, &key::public(key)?, made);
        if find(az, name, made)?.is_none() {
            return asked.and(Err(Refused::unread("Microsoft")));
        }
    }
    made.address = Some(address(az, name, made)?);
    Ok(())
}

/// Its address now.
pub fn address(az: &Az, name: &str, made: &Made) -> Result<String, Refused> {
    let vm = find(az, name, made)?;
    let vm = vm.ok_or_else(|| Refused::absent("Microsoft", name))?;
    // Azure can refuse a machine and keep it.
    if vm["provisioningState"] == "Failed" {
        let message = "Microsoft kept the machine but could not start it. Stop and delete it, then create it again.";
        return Err(Refused::new("not-started", message));
    }
    let state = vm["powerState"].as_str().unwrap_or_default();
    if ["stopped", "stopping", "deallocat"]
        .iter()
        .any(|off| state.contains(off))
    {
        return Err(Refused::turned_off("Microsoft", name));
    }
    let address = vm["publicIps"].as_str().filter(|address| plain(address));
    let address = address.map(str::to_owned);
    address.ok_or_else(|| Refused::no_address(name))
}

/// Ubuntu, with an encrypted disk, only Mesa's key, and no access to the subscription.
fn ask(az: &Az, name: &str, public: &str, made: &Made) -> Result<(), Refused> {
    let named = made.named();
    az.ask(&[
        "vm",
        "create",
        "--resource-group",
        &named,
        "--name",
        name,
        "--location",
        &made.zone,
        "--image",
        "Canonical:ubuntu-24_04-lts:server:latest",
        "--size",
        "Standard_B2als_v2",
        "--storage-sku",
        "StandardSSD_LRS",
        "--admin-username",
        USER,
        "--authentication-type",
        "ssh",
        "--ssh-key-values",
        public,
        "--nsg",
        &named,
        "--nsg-rule",
        "NONE",
        "--public-ip-sku",
        "Standard",
        "--os-disk-delete-option",
        "Delete",
        "--nic-delete-option",
        "Delete",
    ])
    .map(drop)
}

/// The keys it answers with, as Microsoft reads them on the machine.
pub fn keys(az: &Az, name: &str, made: &Made) -> Result<Vec<HostKey>, Refused> {
    let said = az.ask(&[
        "vm",
        "run-command",
        "invoke",
        "--resource-group",
        &made.named(),
        "--name",
        name,
        "--command-id",
        "RunShellScript",
        "--scripts",
        "cat /etc/ssh/ssh_host_*_key.pub",
    ])?;
    let all = said["value"].as_array().into_iter().flatten();
    let texts = all.filter_map(|one| one["message"].as_str());
    Ok(texts.flat_map(HostKey::all).collect())
}
