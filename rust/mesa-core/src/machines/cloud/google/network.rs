//! The network of one machine: made for it alone, with one rule that lets in SSH from Google's gateway. So the
//! networks, rules and machines a project had are not touched, and nothing of theirs reaches this one.

use serde_json::{Value, json};

use super::gcloud::Gcloud;
use super::places::region;
use super::refused;
use crate::machines::cloud::made::Made;
use crate::machines::cloud::now::says;
use crate::machines::cloud::pause;
use crate::machines::cloud::refused::Refused;
use crate::machines::store::keep_made;

/// Google's gateway (IAP), by its docs on 2026-12-24.
const GATEWAY: &str = "35.235.240.0/20";
/// How often something Google just made is asked for again.
const TRIES: u32 = 24;

/// `args`, done already by an earlier run that was cut off or now; again while Google is still turning the
/// service on.
fn done(google: &Gcloud, args: &[&str]) -> Result<(), Refused> {
    let mut left = TRIES;
    loop {
        match google.run(args) {
            Err(refused) if refused.why == "exists" => return Ok(()),
            Err(refused) if matches!(refused.why, "service-off" | "busy") && left > 0 => pause(),
            other => return other,
        }
        left -= 1;
    }
}

/// The project, with its billing and the two services a machine and the gateway need.
fn project(google: &Gcloud, name: &str, made: &mut Made) -> Result<(), Refused> {
    let id = made.project.clone();
    let of = format!("--project={id}");
    if let Some(billing) = &made.billing {
        if !made.project_made {
            says(name, "Making a project for it");
            done(
                google,
                &[
                    "projects",
                    "create",
                    &id,
                    "--name=Mesa machine",
                    "--no-enable-cloud-apis",
                ],
            )?;
            made.project_made = true;
            keep_made(name, made)?;
        }
        says(name, "Setting who pays for the project");
        let billing = format!("--billing-account={billing}");
        let linked = google.run(&["billing", "projects", "link", &id, &billing]);
        linked.map_err(|refused| match refused.why {
            // What Google says of an account it does not take names no cause.
            // An account that may see one but not use it is refused as one that may not.
            "other" | "permission" => {
                let said = refused.message.trim_start_matches("Google refused: ");
                refused::billing(said.rsplit("Google said: ").next().unwrap_or(said))
            }
            _ => refused,
        })?;
    } else if let Ok(billing) = google.json(&["billing", "projects", "describe", &id])
        && billing["billingEnabled"] == false
    {
        let message = format!(
            "The project {id} has no active billing account. Give it one at Google, or choose a new project."
        );
        return Err(Refused::new("billing", message).with(super::refused::BILLING));
    }
    says(name, "Turning the project's services on");
    google.run(&[
        "services",
        "enable",
        "compute.googleapis.com",
        "iap.googleapis.com",
        &of,
    ])
}

/// Makes it, and gives the rules of others that let SSH in there: an organization's reach every network.
pub fn close(google: &Gcloud, name: &str, made: &mut Made) -> Result<Vec<String>, Refused> {
    project(google, name, made)?;
    says(name, "Making its network, closed to all but you");
    let ours = made.named();
    let of = format!("--project={}", made.project);
    let on = format!("--network={ours}");
    let what = format!("--description=Made by Mesa for {name}");
    done(
        google,
        &[
            "compute",
            "networks",
            "create",
            &ours,
            "--subnet-mode=custom",
            &what,
            &of,
        ],
    )?;
    let region = format!("--region={}", region(&made.zone));
    done(
        google,
        &[
            "compute",
            "networks",
            "subnets",
            "create",
            &ours,
            &on,
            "--range=10.0.0.0/24",
            &region,
            &of,
        ],
    )?;
    let from = format!("--source-ranges={GATEWAY}");
    done(
        google,
        &[
            "compute",
            "firewall-rules",
            "create",
            &ours,
            &on,
            "--direction=INGRESS",
            "--action=ALLOW",
            "--rules=tcp:22",
            &from,
            &what,
            &of,
        ],
    )?;
    says(name, "Checking that the network is closed");
    for _ in 0..TRIES {
        let rules = google.json(&["compute", "networks", "get-effective-firewalls", &ours, &of])?;
        if let Some(others) = others(&rules, &ours) {
            return Ok(others);
        }
        pause();
    }
    Err(Refused::unread("Google"))
}

/// Takes it away; one that is gone already is fine. While a machine is on it Google refuses, and once it is
/// gone none can be made there any more.
pub fn open_up(google: &Gcloud, made: &Made) -> Result<(), Refused> {
    let ours = made.named();
    let of = format!("--project={}", made.project);
    let region = format!("--region={}", region(&made.zone));
    let gone = |args: &[&str]| match google.run(args) {
        Err(refused) if refused.why == "missing" => Ok(()),
        other => other,
    };
    gone(&["compute", "firewall-rules", "delete", &ours, &of])?;
    gone(&[
        "compute", "networks", "subnets", "delete", &ours, &region, &of,
    ])?;
    gone(&["compute", "networks", "delete", &ours, &of])
}

/// The rules in effect that let anybody but the gateway reach SSH, in a person's words. None when `rules` does
/// not hold Mesa's own one, as it is then not what is in effect.
fn others(rules: &Value, ours: &str) -> Option<Vec<String>> {
    let rules = if rules.is_array() { &rules[0] } else { rules };
    let all = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let direct = all(&rules["firewalls"]);
    if !direct.iter().any(|rule| rule["name"] == ours) {
        return None;
    }
    let open = |rule: &Value, lets: &Value, protocol: &str| {
        rule["direction"] != "EGRESS"
            && rule["disabled"] != true
            && all(lets)
                .iter()
                .any(|let_in| ssh(&let_in[protocol], &let_in["ports"]))
    };
    let mut found = Vec::new();
    let mut say = |name: &Value, of: &Value, ranges: &str| {
        let from: Vec<String> = all(&of[ranges])
            .iter()
            .filter_map(|r| Some(r.as_str()?.to_owned()))
            .collect();
        // A tag, a region or a list of names lets in as well as a range does.
        let more = of.as_object().is_some_and(|of| {
            of.iter().any(|(key, value)| {
                let source = key.starts_with("src") || key.starts_with("source");
                source && key != ranges && !matches!(value, Value::Null) && *value != json!([])
            })
        });
        if from != [GATEWAY] || more {
            let name = name
                .as_str()
                .filter(|name| !name.is_empty())
                .unwrap_or("a rule");
            let from = if from.is_empty() || more {
                "others".to_owned()
            } else {
                from.join(", ")
            };
            found.push(crate::machines::link::plain(&format!(
                "{name}, from {from}"
            )));
        }
    };
    for rule in direct
        .iter()
        .filter(|rule| open(rule, &rule["allowed"], "IPProtocol"))
    {
        say(&rule["name"], rule, "sourceRanges");
    }
    for policy in all(&rules["firewallPolicys"]) {
        for rule in all(&policy["rules"]) {
            // What a rule looks into it lets in too.
            let lets = matches!(
                rule["action"].as_str(),
                Some("allow" | "apply_security_profile_group")
            );
            if lets && open(&rule, &rule["match"]["layer4Configs"], "ipProtocol") {
                let name = [&rule["ruleName"], &policy["shortName"], &policy["name"]];
                let name = name.into_iter().find(|name| name.is_string());
                say(name.unwrap_or(&Value::Null), &rule["match"], "srcIpRanges");
            }
        }
    }
    Some(found)
}

/// Whether a protocol and its ports, all when there are none, hold SSH's.
fn ssh(protocol: &Value, ports: &Value) -> bool {
    let ports = ports.as_array().map(Vec::as_slice).unwrap_or_default();
    let holds = |port: &Value| {
        let text = port.as_str().unwrap_or_default();
        let (from, to) = text.split_once('-').unwrap_or((text, text));
        matches!((from.parse::<u32>(), to.parse::<u32>()), (Ok(from), Ok(to)) if from <= 22 && 22 <= to)
    };
    matches!(protocol.as_str(), Some("all" | "tcp" | "6"))
        && (ports.is_empty() || ports.iter().any(holds))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_rules_that_let_others_reach_ssh_are_named() {
        let ours = json!({"name": "mesa-1", "direction": "INGRESS", "sourceRanges": [GATEWAY],
            "allowed": [{"IPProtocol": "tcp", "ports": ["22"]}]});
        let of = |policy: Value| json!({"firewalls": [ours], "firewallPolicys": [{"shortName": "reef", "rules": [policy]}]});
        let rule = |action: &str, protocol: &str, ports: Value, from: &str| {
            json!({"action": action, "direction": "INGRESS",
                "match": {"srcIpRanges": [from], "layer4Configs": [{"ipProtocol": protocol, "ports": ports}]}})
        };
        let said = |policy: Value| others(&of(policy), "mesa-1").unwrap();
        assert_eq!(
            said(rule("allow", "tcp", json!(["20-30"]), "0.0.0.0/0")),
            ["reef, from 0.0.0.0/0"]
        );
        assert_eq!(
            said(rule("allow", "all", Value::Null, "10.0.0.0/8")).len(),
            1
        );
        for fine in [
            rule("allow", "tcp", json!(["443"]), "0.0.0.0/0"),
            rule("allow", "udp", Value::Null, "0.0.0.0/0"),
            rule("goto_next", "all", Value::Null, "0.0.0.0/0"),
            rule("allow", "tcp", json!(["22"]), GATEWAY),
        ] {
            assert!(said(fine).is_empty());
        }
        assert_eq!(others(&json!([of(Value::Null)]), "mesa-1"), Some(vec![]));
        let mut tagged = rule("allow", "tcp", json!(["22"]), GATEWAY);
        tagged["match"]["srcSecureTags"] = json!([{"name": "tagValues/1"}]);
        assert_eq!(said(tagged), ["reef, from others"]);
        // What is not the rules in effect is not read as closed.
        for unread in [json!({}), json!([]), json!({"firewalls": []})] {
            assert_eq!(others(&unread, "mesa-1"), None);
        }
    }
}
