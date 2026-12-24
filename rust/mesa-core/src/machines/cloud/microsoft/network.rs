//! The resource group of one machine at Microsoft and its network, with one rule that lets in SSH from this Mac's
//! address. All of the machine's is in the group, so deleting it leaves nothing.

use serde_json::Value;

use super::az::{self, Az};
use crate::machines::cloud::made::{Made, plain};
use crate::machines::cloud::refused::Refused;
use crate::machines::cloud::this_mac;

/// Whether the group is there. One whose mark was changed is not Mesa's any more.
pub fn is_there(az: &Az, made: &Made) -> Result<bool, Refused> {
    let named = made.named();
    let there = az.ask(&["group", "exists", "--name", &named])?;
    let there = there
        .as_bool()
        .ok_or_else(|| Refused::unread("Microsoft"))?;
    if there && az.ask(&["group", "show", "--name", &named])?["tags"]["mesa"] != made.mark.as_str()
    {
        return Err(Refused::not_ours("Microsoft", "its resource group"));
    }
    Ok(there)
}

pub fn make(az: &Az, made: &Made) -> Result<(), Refused> {
    let named = made.named();
    for service in ["Microsoft.Compute", "Microsoft.Network"] {
        az.ask(&["provider", "register", "--namespace", service, "--wait"])?;
    }
    let tag = format!("mesa={}", made.mark);
    let place = ["--location", &made.zone];
    if !is_there(az, made)? {
        az.ask(
            &[
                &["group", "create", "--name", &named, "--tags", &tag],
                &place[..],
            ]
            .concat(),
        )?;
    }
    let group = ["--resource-group", &named, "--name", &named];
    az.ask(&[&["network", "nsg", "create"], &group[..], &place[..]].concat())?;
    let_in(az, made)
}

/// Lets in this Mac's address of now alone: every rule that reaches SSH goes, also one a person added, and the one
/// for it is made.
pub fn let_in(az: &Az, made: &Made) -> Result<(), Refused> {
    let from = this_mac::only()?;
    let named = made.named();
    let rule = |act: &str, more: &[&str]| {
        let of = ["--resource-group", &named, "--nsg-name", &named];
        az.ask(&[&["network", "nsg", "rule", act], &of[..], more].concat())
    };
    let rules = rule("list", &[])?;
    let rules = rules
        .as_array()
        .ok_or_else(|| Refused::unread("Microsoft"))?;
    for old in rules
        .iter()
        .filter(|rule| rule["name"] == "ssh" || reaches_ssh(rule))
    {
        let name = old["name"].as_str().filter(|name| plain(name));
        let name = name.ok_or_else(|| Refused::unread("Microsoft"))?;
        rule("delete", &["--name", name])?;
    }
    let new = [
        "--name",
        "ssh",
        "--source-address-prefixes",
        &from,
        "--priority",
        "100",
        "--direction",
        "Inbound",
        "--access",
        "Allow",
        "--protocol",
        "Tcp",
        "--destination-port-ranges",
        "22",
    ];
    rule("create", &new).map(drop)
}

/// Whether a rule lets somebody in to SSH: by its port, a range around it, or all of them.
fn reaches_ssh(rule: &Value) -> bool {
    let is = |key: &str, one: &str| {
        let said = rule[key].as_str();
        said.is_some_and(|said| said.eq_ignore_ascii_case(one))
    };
    let around = |ports: &Value| {
        let ports = ports.as_str().unwrap_or_default();
        let (from, to) = ports.split_once('-').unwrap_or((ports, ports));
        let within = |from: u16, to: u16| (from..=to).contains(&22);
        ports == "*"
            || from
                .parse()
                .is_ok_and(|from| to.parse().is_ok_and(|to| within(from, to)))
    };
    let mut more = rule["destinationPortRanges"]
        .as_array()
        .into_iter()
        .flatten();
    is("direction", "Inbound")
        && is("access", "Allow")
        && (is("protocol", "Tcp") || is("protocol", "*"))
        && (around(&rule["destinationPortRange"]) || more.any(around))
}

/// Whether something in the group costs by itself: a machine, a disk or an address.
pub fn costs(az: &Az, made: &Made) -> Result<bool, Refused> {
    if !is_there(az, made)? {
        return Ok(false);
    }
    let all = az.ask(&["resource", "list", "--resource-group", &made.named()])?;
    let all = all.as_array().ok_or_else(|| Refused::unread("Microsoft"))?;
    Ok(all.iter().any(|one| {
        let kind = one["type"].as_str().unwrap_or_default().to_lowercase();
        kind.starts_with("microsoft.compute/") || kind == "microsoft.network/publicipaddresses"
    }))
}

/// Deletes the group with all in it, and reads that it is gone.
pub fn delete(az: &Az, made: &Made) -> Result<(), Refused> {
    // Signed out, `az` could take a list it kept for the truth.
    az::json(&[
        "account",
        "get-access-token",
        "--subscription",
        &made.project,
        "--query",
        "expiresOn",
    ])?;
    if !is_there(az, made)? {
        return Ok(());
    }
    az.ask(&["group", "delete", "--name", &made.named(), "--yes"])?;
    match is_there(az, made)? {
        false => Ok(()),
        true => Err(Refused::still_there("Microsoft")),
    }
}
