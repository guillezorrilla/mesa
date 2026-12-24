//! The way to a machine at Google: SSH through Google's gateway, which only the account's sign-in opens, and the
//! key the machine answers with, as Google itself has it from the machine.

use serde_json::Value;

use super::gcloud::{Gcloud, pause, tunnel};
use super::made::Made;
use super::refused::Refused;
use crate::machines::connect::{Asked, met};
use crate::machines::own::address::Address;
use crate::machines::own::key;
use crate::machines::ssh;
use crate::machines::store::Machine;
use crate::machines::unreached::Cause;
use crate::shared::process::{run_line, shell_word};

/// How often a machine that starts is asked: about four minutes.
const TRIES: u32 = 24;
const TYPES: [&str; 3] = ["ssh-ed25519", "ecdsa-sha2-nistp256", "ssh-rsa"];

/// The option of `ssh` that goes through the gateway. A shell reads it, and `ssh` reads each `%`.
pub fn gateway(name: &str, made: &Made) -> String {
    let words: Vec<String> = tunnel(name, made)
        .iter()
        .map(|word| shell_word(word))
        .collect();
    format!("ProxyCommand=exec {}", words.join(" ").replace('%', "%%"))
}

/// Waits until it answers and lets Mesa in. The fingerprint to say yes to, when Google does not have its key.
pub fn arrive(
    google: &Gcloud,
    machine: &Machine,
    address: &Address,
    made: &Made,
    trust: Option<&str>,
) -> Result<Option<String>, Refused> {
    if !key::answers(address) {
        let lines = match trust {
            None => published(google, machine, address, made)?,
            Some(_) => None,
        };
        let lines = match lines {
            Some(lines) => lines,
            None => match met(machine, address, trust)? {
                Asked::Known(lines) => lines,
                Asked::Yes(fingerprint) => return Ok(Some(fingerprint)),
                Asked::Stopped(message) => return Err(Refused::new("no-answer", message)),
            },
        };
        key::answers_with(address, &lines)?;
    }
    let mut left = TRIES / 2;
    loop {
        let line = ssh::run("-T", machine, "true");
        let ran = run_line(&line, 60, b"").ok_or_else(Refused::slow)?;
        if ran.ok {
            return Ok(None);
        }
        let refused = Refused::of(&ran.stderr, &[]);
        if refused.why == "signed-out" {
            return Err(refused);
        }
        // The gateway's own no: it is closed to this account.
        if ran.stderr.contains("4033") || ran.stderr.contains("not authorized") {
            let message = format!(
                "This Google account may not use Google's gateway in the project {}. Whoever runs the project can give it the role IAP-secured Tunnel User. Mesa does not change who has access.",
                made.project
            );
            return Err(Refused::new("gateway", message));
        }
        let cause = Cause::of(ran.code, &ran.stderr);
        if left == 0 || matches!(cause, Cause::Changed | Cause::Unknown) {
            return Err(Refused::new("no-answer", cause.failure(machine).message));
        }
        left -= 1;
        pause();
    }
}

/// The keys the machine told Google that it answers with, as lines of a `known_hosts`; none when it did not in
/// time.
fn published(
    google: &Gcloud,
    machine: &Machine,
    address: &Address,
    made: &Made,
) -> Result<Option<String>, Refused> {
    let zone = format!("--zone={}", made.zone);
    let of = format!("--project={}", made.project);
    let args = [
        "compute",
        "instances",
        "get-guest-attributes",
        &machine.name,
        "--query-path=hostkeys/",
        &zone,
        &of,
    ];
    for _ in 0..TRIES {
        match google.json(&args) {
            Ok(said) => {
                let mut lines = String::new();
                keys(&said, &address.known_as(), &mut lines);
                if !lines.is_empty() {
                    return Ok(Some(lines));
                }
            }
            Err(refused) if refused.why == "signed-out" => return Err(refused),
            // It has none yet, or an organization keeps them from being read.
            Err(_) => {}
        }
        pause();
    }
    Ok(None)
}

/// Each `{"key": <type>, "value": <key>}` in it, wherever `gcloud` puts them, which it does not document.
fn keys(said: &Value, name: &str, lines: &mut String) {
    match said {
        Value::Array(all) => all.iter().for_each(|each| keys(each, name, lines)),
        Value::Object(map) => {
            let text = |key: &str| map.get(key).and_then(Value::as_str);
            if let (Some(kind), Some(value)) = (text("key"), text("value").map(str::trim))
                && TYPES.contains(&kind)
                && !value.is_empty()
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
            {
                lines.push_str(&format!("{name} {kind} {value}\n"));
            } else {
                map.values().for_each(|each| keys(each, name, lines));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_key_becomes_a_line_of_known_hosts() {
        let items = json!([
            {"namespace": "hostkeys", "key": "ssh-ed25519", "value": "AAAA+/="},
            {"namespace": "hostkeys", "key": "ssh-rsa", "value": "AAAA\nreef ssh-rsa BBBB"},
            {"namespace": "hostkeys", "key": "low", "value": "AAAA"},
        ]);
        for said in [items.clone(), json!({"queryValue": {"items": items}})] {
            let mut lines = String::new();
            keys(&said, "tide", &mut lines);
            assert_eq!(lines, "tide ssh-ed25519 AAAA+/=\n");
        }
    }
}
