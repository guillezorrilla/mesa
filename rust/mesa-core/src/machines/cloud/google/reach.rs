//! The way to a machine at Google: SSH through Google's gateway, which only the account's sign-in opens, and the
//! key the machine answers with, as Google itself has it from the machine.

use serde_json::Value;

use super::gcloud::{Gcloud, tunnel};
use super::refused;
use crate::machines::cloud::made::Made;
use crate::machines::cloud::reach::HostKey;
use crate::machines::cloud::refused::Refused;
use crate::shared::process::shell_word;

/// The option of `ssh` that goes through the gateway. A shell reads it, and `ssh` reads each `%`.
pub fn gateway(name: &str, made: &Made) -> String {
    let words: Vec<String> = tunnel(name, made)
        .iter()
        .map(|word| shell_word(word))
        .collect();
    format!("ProxyCommand=exec {}", words.join(" ").replace('%', "%%"))
}

/// The gateway's own no: signed out, or closed to this account.
pub fn no(said: &str, made: &Made) -> Option<Refused> {
    let refused = refused::of(said, &[]);
    if refused.why == "signed-out" {
        return Some(refused);
    }
    let closed = said.contains("4033") || said.contains("not authorized");
    closed.then(|| {
        let message = format!(
            "This Google account may not use Google's gateway in the project {}. Whoever runs the project can give it the role IAP-secured Tunnel User. Mesa does not change who has access.",
            made.project
        );
        Refused::new("gateway", message)
    })
}

/// The keys the machine told Google that it answers with.
pub fn published(name: &str, made: &Made) -> Result<Vec<HostKey>, Refused> {
    let said = Gcloud::of(&made.account).json(&[
        "compute",
        "instances",
        "get-guest-attributes",
        name,
        "--query-path=hostkeys/",
        &format!("--zone={}", made.zone),
        &format!("--project={}", made.project),
    ])?;
    let mut found = Vec::new();
    keys(&said, &mut found);
    Ok(found)
}

/// Each `{"key": <type>, "value": <key>}` in it, wherever `gcloud` puts them, which it does not document.
fn keys(said: &Value, found: &mut Vec<HostKey>) {
    match said {
        Value::Array(all) => all.iter().for_each(|each| keys(each, found)),
        Value::Object(map) => {
            let text = |key: &str| map.get(key).and_then(Value::as_str).unwrap_or_default();
            match HostKey::read(text("key"), text("value").trim()) {
                Some(key) => found.push(key),
                None => map.values().for_each(|each| keys(each, found)),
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
    fn a_key_is_found_wherever_it_is() {
        let items = json!([
            {"namespace": "hostkeys", "key": "ssh-ed25519", "value": "AAAA+/="},
            {"namespace": "hostkeys", "key": "ssh-rsa", "value": "AAAA\nreef ssh-rsa BBBB"},
            {"namespace": "hostkeys", "key": "low", "value": "AAAA"},
        ]);
        for said in [items.clone(), json!({"queryValue": {"items": items}})] {
            let mut found = Vec::new();
            keys(&said, &mut found);
            assert_eq!(found.len(), 1);
        }
    }
}
