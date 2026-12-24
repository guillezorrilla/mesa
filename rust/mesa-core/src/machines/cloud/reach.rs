//! The way in to a machine Mesa just made: the key it answers with, as the cloud itself has it from the machine,
//! and a wait until it lets Mesa in.

use super::made::Made;
use super::pause;
use super::refused::Refused;
use crate::machines::connect::{Asked, met};
use crate::machines::own::address::Address;
use crate::machines::own::key;
use crate::machines::ssh;
use crate::machines::store::Machine;
use crate::machines::unreached::Cause;
use crate::shared::process::run_line;

/// How often a machine that starts is asked: about four minutes.
const TRIES: u32 = 24;
const TYPES: [&str; 3] = ["ssh-ed25519", "ecdsa-sha2-nistp256", "ssh-rsa"];

/// A key that a machine answers with: its type and itself.
#[derive(Debug, PartialEq)]
pub struct HostKey(String, String);

impl HostKey {
    /// None for anything that would be more than one key in a `known_hosts`.
    pub fn read(kind: &str, value: &str) -> Option<HostKey> {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"+/=".contains(&b);
        let fine = TYPES.contains(&kind) && !value.is_empty() && value.bytes().all(plain);
        fine.then(|| HostKey(kind.to_owned(), value.to_owned()))
    }

    /// Those in a text with one on a line, as in a `.pub` file.
    pub fn all(text: &str) -> Vec<HostKey> {
        let of = |line: &str| {
            let mut words = line.split_whitespace();
            HostKey::read(words.next()?, words.next()?)
        };
        text.lines().filter_map(of).collect()
    }
}

/// Waits until it answers and lets Mesa in. The fingerprint to say yes to, when the cloud does not have its key.
pub fn arrive(
    machine: &Machine,
    address: &Address,
    made: &Made,
    trust: Option<&str>,
) -> Result<Option<String>, Refused> {
    let cloud = made.cloud();
    if !key::answers(address) {
        let lines = match trust {
            None => published(&machine.name, address, made)?,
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
        let ran = run_line(&line, 60, b"").ok_or_else(|| Refused::slow(cloud.words().short))?;
        if ran.ok {
            return Ok(None);
        }
        if let Some(refused) = cloud.no(&ran.stderr, made) {
            return Err(refused);
        }
        let cause = Cause::of(ran.code, &ran.stderr);
        if left == 0 || matches!(cause, Cause::Changed | Cause::Unknown) {
            return Err(Refused::new("no-answer", cause.failure(machine).message));
        }
        left -= 1;
        pause();
    }
}

/// The keys the machine told the cloud that it answers with, as lines of a `known_hosts`; none when it did not in
/// time.
fn published(name: &str, address: &Address, made: &Made) -> Result<Option<String>, Refused> {
    for _ in 0..TRIES {
        match made.cloud().keys(name, made) {
            Ok(keys) if !keys.is_empty() => {
                let host = address.known_as();
                let lines = keys
                    .iter()
                    .map(|HostKey(kind, value)| format!("{host} {kind} {value}\n"));
                return Ok(Some(lines.collect()));
            }
            Err(refused) if refused.why == "signed-out" => return Err(refused),
            // Asking again could take as long each time.
            Err(refused) if refused.why == "slow" => break,
            // It has none yet, or an organization keeps them from being read.
            _ => pause(),
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_key_is_taken() {
        let text = "ssh-ed25519 AAAA+/= root@tide\nlow tide\nssh-rsa AA;AA\nssh-ed25519\n";
        let one = HostKey("ssh-ed25519".into(), "AAAA+/=".into());
        assert_eq!(HostKey::all(text), [one]);
        assert_eq!(HostKey::read("ssh-rsa", "AAAA\nreef ssh-rsa BBBB"), None);
    }
}
