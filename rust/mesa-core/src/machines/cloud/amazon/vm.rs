//! The machine itself and its disk at Amazon: made once, found again by Mesa's mark, and deleted by it.

use serde_json::{Value, json};

use super::aws::Aws;
use super::{network, refused};
use crate::machines::cloud::made::{At, Made, plain};
use crate::machines::cloud::reach::HostKey;
use crate::machines::cloud::refused::Refused;
use crate::machines::cloud::{USER, pause};
use crate::machines::own::address::Address;
use crate::machines::own::key;
use crate::machines::store;

/// Ubuntu 24.04, as its maker Canonical publishes it.
const IMAGE: &str =
    "/aws/service/canonical/ubuntu/server/24.04/stable/current/amd64/hvm/ebs-gp3/ami-id";
const CANONICAL: &str = "099720109477";
/// How often a disk that goes with its machine is looked for again.
const TRIES: u32 = 12;

/// What of a machine is there.
pub struct Found {
    pub vm: Option<Vm>,
    /// The ids of its disk.
    pub disks: Vec<String>,
}

pub struct Vm {
    id: String,
    state: String,
    address: Option<String>,
    mark: Option<String>,
}

fn text(value: &Value) -> Option<String> {
    let text = value.as_str().filter(|text| plain(text));
    text.map(str::to_owned)
}

pub fn find(aws: &Aws, made: &Made) -> Result<Found, Refused> {
    let marked = aws.marked("describe-instances", "Reservations", made)?;
    let mut vm = live(&marked)?;
    if let (None, Some(id)) = (&vm, &made.instance) {
        // Its mark may be gone, and it costs all the same.
        let said = match aws.ec2(&["describe-instances", "--instance-ids", id]) {
            Err(refused) if refused.why == "missing" => Value::Null,
            said => said?,
        };
        let all = said["Reservations"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        vm = live(all)?;
        if vm
            .as_ref()
            .is_some_and(|vm| vm.mark.as_ref() != Some(&made.mark))
        {
            return Err(Refused::not_ours("Amazon", "the machine"));
        }
    }
    let disks = aws.marked("describe-volumes", "Volumes", made)?;
    let disks = disks.iter().filter_map(|disk| text(&disk["VolumeId"]));
    Ok(Found {
        vm,
        disks: disks.collect(),
    })
}

/// The one of a list that is not gone: Amazon shows one that is for an hour more.
fn live(groups: &[Value]) -> Result<Option<Vm>, Refused> {
    let unread = || Refused::unread("Amazon");
    let all = groups
        .iter()
        .filter_map(|group| group["Instances"].as_array());
    for one in all.flatten() {
        let state = text(&one["State"]["Name"]).ok_or_else(unread)?;
        if state != "terminated" {
            let mut tags = one["Tags"].as_array().into_iter().flatten();
            return Ok(Some(Vm {
                id: text(&one["InstanceId"]).ok_or_else(unread)?,
                state,
                address: text(&one["PublicIpAddress"]),
                mark: tags
                    .find(|tag| tag["Key"] == "mesa")
                    .and_then(|tag| text(&tag["Value"])),
            }));
        }
    }
    Ok(None)
}

/// Makes it, unless an earlier run did, and waits until it has an address.
pub fn create(aws: &Aws, name: &str, key: &Address, made: &mut Made) -> Result<(), Refused> {
    let id = match find(aws, made)?.vm {
        Some(vm) => vm.id,
        None => ask(aws, name, &key::public(key)?, made)?,
    };
    made.instance = Some(id.clone());
    let waited = aws.ec2(&["wait", "instance-running", "--instance-ids", &id]);
    if find(aws, made)?.vm.is_none() {
        return Err(Refused::new("not-started", refused::NOT_STARTED));
    }
    waited?;
    made.address = Some(address(aws, name, made)?);
    Ok(())
}

/// Its address now.
pub fn address(aws: &Aws, name: &str, made: &Made) -> Result<String, Refused> {
    let vm = find(aws, made)?.vm;
    let vm = vm.ok_or_else(|| Refused::absent("Amazon", name))?;
    if vm.state.starts_with("stop") {
        return Err(Refused::turned_off("Amazon", name));
    }
    vm.address.ok_or_else(|| Refused::no_address(name))
}

/// Ubuntu, with an encrypted disk that goes with it, an address that ends with it, and no access to the account
/// at Amazon. Its id.
fn ask(aws: &Aws, name: &str, public: &str, made: &Made) -> Result<String, Refused> {
    let unread = || Refused::unread("Amazon");
    let group = network::group(aws, made)?;
    let image = aws.ask(&["ssm", "get-parameter", "--name", IMAGE])?;
    let image = text(&image["Parameter"]["Value"]).ok_or_else(unread)?;
    let about = aws.ec2(&[
        "describe-images",
        "--owners",
        CANONICAL,
        "--image-ids",
        &image,
    ])?;
    let root = about["Images"][0]["RootDeviceName"].as_str();
    let disk = json!([{"DeviceName": root.ok_or_else(unread)?, "Ebs": {
        "VolumeSize": 30, "VolumeType": "gp3", "Encrypted": true, "DeleteOnTermination": true}}]);
    let tags = |of: &str| {
        json!({"ResourceType": of, "Tags": [
            {"Key": "mesa", "Value": made.mark}, {"Key": "Name", "Value": name}]})
    };
    let said = aws.ec2(&[
        "run-instances",
        "--image-id",
        &image,
        "--instance-type",
        "t3.medium",
        // Holds back a second one, also when the answer to the first was lost.
        "--client-token",
        &made.mark,
        "--security-group-ids",
        &group,
        "--associate-public-ip-address",
        "--block-device-mappings",
        &disk.to_string(),
        "--metadata-options",
        "HttpTokens=required",
        // Hard work does not cost more.
        "--credit-specification",
        "CpuCredits=standard",
        "--user-data",
        &first_start(public),
        "--tag-specifications",
        &json!([tags("instance"), tags("volume")]).to_string(),
    ])?;
    text(&said["Instances"][0]["InstanceId"]).ok_or_else(unread)
}

/// What the machine does when it first starts: a user that only Mesa's key opens, and no other way in.
fn first_start(public: &str) -> String {
    let user = json!({
        "name": USER,
        "shell": "/bin/bash",
        "lock_passwd": true,
        "sudo": "ALL=(ALL) NOPASSWD:ALL",
        "ssh_authorized_keys": [public],
    });
    let setup = json!({"users": [user], "disable_root": true, "ssh_pwauth": false});
    format!("#cloud-config\n{setup}\n")
}

/// The keys the machine wrote on its console, which only the account reads.
pub fn keys(aws: &Aws, made: &Made) -> Result<Vec<HostKey>, Refused> {
    let id = made.instance.as_deref().unwrap_or_default();
    let said = aws.ec2(&["get-console-output", "--instance-id", id, "--latest"])?;
    let text = said["Output"].as_str().unwrap_or_default();
    let keys = text.split_once("-----BEGIN SSH HOST KEY KEYS-----");
    let keys = keys.and_then(|(_, rest)| rest.split_once("-----END SSH HOST KEY KEYS-----"));
    Ok(keys.map_or(Vec::new(), |(keys, _)| HostKey::all(keys)))
}

/// Deletes all that Mesa made and reads that it is gone; what is left and free.
pub fn gone(aws: &Aws, name: &str, mut made: Made) -> Result<Option<String>, Refused> {
    let free = |refused: Refused| {
        format!(
            "Its network rule may still be there, which costs nothing. {}",
            refused.message
        )
    };
    if made.at == Some(At::Network) {
        // Nothing that costs was asked for.
        return Ok(network::open_up(aws, &made).err().map(free));
    }
    let found = find(aws, &made)?;
    let seen = found.vm.is_some() || made.instance.is_some();
    if let Some(vm) = &found.vm {
        if vm.address.is_some() {
            made.address = vm.address.clone();
            store::keep_made(name, &made)?;
        }
        aws.ec2(&["terminate-instances", "--instance-ids", &vm.id])?;
        aws.ec2(&["wait", "instance-terminated", "--instance-ids", &vm.id])?;
    }
    let mut still = find(aws, &made)?;
    for _ in 0..TRIES {
        if still.vm.is_some() || still.disks.is_empty() {
            break;
        }
        // One that did not go with its machine.
        for disk in &still.disks {
            match aws.ec2(&["delete-volume", "--volume-id", disk]) {
                Err(refused) if refused.why == "signed-out" => return Err(refused),
                _ => {}
            }
        }
        pause();
        still = find(aws, &made)?;
    }
    // Without its network a machine that was asked for and is not seen yet still shows itself.
    let mut left = network::open_up(aws, &made).err();
    for _ in 0..TRIES {
        // Amazon takes a while to see that nothing is in it any more.
        if !left.as_ref().is_some_and(|left| left.why == "busy") {
            break;
        }
        pause();
        left = network::open_up(aws, &made).err();
    }
    let used = left.as_ref().is_some_and(|left| left.why == "busy");
    if still.vm.is_some() || !still.disks.is_empty() || used || left.is_some() && !seen {
        return Err(Refused::still_there("Amazon"));
    }
    if let Some(address) = &made.address {
        let kept = aws.ec2(&["describe-addresses"])?;
        let mut kept = kept["Addresses"].as_array().into_iter().flatten();
        if kept.any(|kept| kept["PublicIp"] == address.as_str()) {
            let message = format!(
                "The machine and its disk are gone, but its address {address} was kept at Amazon, which costs money by itself. Mesa did not keep it, so it does not delete it: release it at Amazon, then look again."
            );
            let page = "https://console.aws.amazon.com/ec2/home#Addresses:";
            return Err(Refused::new("address", message).with(("Open the addresses", page)));
        }
    }
    Ok(left.map(free))
}
