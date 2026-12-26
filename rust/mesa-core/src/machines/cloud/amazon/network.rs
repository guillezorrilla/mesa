//! The network of one machine at Amazon: a security group for it alone, with one rule that lets in SSH from this
//! Mac's address. So the groups and machines the account had are not touched.

use serde_json::Value;

use super::aws::Aws;
use crate::machines::cloud::made::Made;
use crate::machines::cloud::refused::Refused;
use crate::machines::cloud::this_mac;

fn found(aws: &Aws, made: &Made) -> Result<Option<Value>, Refused> {
    Ok(aws
        .marked("describe-security-groups", "SecurityGroups", made)?
        .into_iter()
        .next())
}

fn id(group: &Value) -> Result<String, Refused> {
    let id = group["GroupId"].as_str().map(str::to_owned);
    id.ok_or_else(|| Refused::unread("Amazon"))
}

/// Its id, for the machine that is made in it.
pub fn group(aws: &Aws, made: &Made) -> Result<String, Refused> {
    let missing = || {
        Refused::new(
            "missing",
            "Its network is not there any more. Choose again.",
        )
    };
    id(&found(aws, made)?.ok_or_else(missing)?)
}

/// Makes it when it is not there, and lets in this Mac's address of now alone.
pub fn close(aws: &Aws, made: &Made) -> Result<(), Refused> {
    let from = this_mac::only()?;
    let group = match found(aws, made)? {
        Some(group) => id(&group)?,
        None => make(aws, made)?,
    };
    let about = format!("Name=group-id,Values={group}");
    let said = aws.ec2(&["describe-security-group-rules", "--filters", &about])?;
    let rules = said["SecurityGroupRules"].as_array();
    let rules = rules.ok_or_else(|| Refused::unread("Amazon"))?;
    let (right, others): (Vec<&Value>, Vec<&Value>) = rules
        .iter()
        .filter(|rule| reaches_ssh(rule))
        .partition(|rule| {
            rule["CidrIpv4"] == from.as_str() && rule["FromPort"] == 22 && rule["ToPort"] == 22
        });
    // Every other one out first, also one a person added: at no time do two get in.
    if !others.is_empty() {
        let ids = others
            .iter()
            .map(|rule| rule["SecurityGroupRuleId"].as_str());
        let ids: Option<Vec<&str>> = ids.collect();
        let ids = ids.ok_or_else(|| Refused::unread("Amazon"))?;
        let out = ["revoke-security-group-ingress", "--group-id", &group];
        aws.ec2(&[&out[..], &["--security-group-rule-ids"], &ids].concat())?;
    }
    if !right.is_empty() {
        return Ok(());
    }
    let rule = ["--protocol", "tcp", "--port", "22", "--cidr", &from];
    let add = ["authorize-security-group-ingress", "--group-id", &group];
    match aws.ec2(&[&add[..], &rule].concat()) {
        Err(refused) if refused.why != "exists" => Err(refused),
        _ => Ok(()),
    }
}

fn make(aws: &Aws, made: &Made) -> Result<String, Refused> {
    let tags = format!(
        "ResourceType=security-group,Tags=[{{Key=mesa,Value={}}}]",
        made.mark
    );
    id(&aws.ec2(&[
        "create-security-group",
        "--group-name",
        &made.named(),
        "--description",
        "SSH for Mesa alone",
        "--tag-specifications",
        &tags,
    ])?)
}

/// Whether a rule lets somebody in to SSH: by its port, a range around it, or all traffic.
fn reaches_ssh(rule: &Value) -> bool {
    let port = |key: &str| rule[key].as_i64().unwrap_or(-1);
    let around = port("FromPort") <= 22 && 22 <= port("ToPort");
    let any = rule["IpProtocol"] == "-1";
    rule["IsEgress"] != true && (any || rule["IpProtocol"] == "tcp" && around)
}

/// Takes it away; one that is gone already is fine. While a machine is in it Amazon refuses.
pub fn open_up(aws: &Aws, made: &Made) -> Result<(), Refused> {
    let Some(group) = found(aws, made)? else {
        return Ok(());
    };
    match aws.ec2(&["delete-security-group", "--group-id", &id(&group)?]) {
        Err(refused) if refused.why != "missing" => Err(refused),
        _ => Ok(()),
    }
}
