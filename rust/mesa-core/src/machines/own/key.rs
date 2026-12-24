//! The key made for one machine, in `~/.mesa/.machine-keys/`: a file only the person can read, its
//! passphrase in the Keychain, and beside it the key the machine answers with. Nothing in ~/.ssh is
//! written, ever.

use std::path::{Path, PathBuf};

use super::address::Address;
use super::askpass::Asks;
use crate::cli::output::Failure;
use crate::shared::formats::base64url;
use crate::shared::keychain;
use crate::shared::process::run_input_env;
use crate::vault::kept_git::private_folder;

const SERVICE: &str = "mesa.machine-key";

fn folder(address: &Address) -> PathBuf {
    Path::new(&crate::profile::context::home())
        .join(".mesa/.machine-keys")
        .join(address.to_string())
}

pub fn file(address: &Address) -> PathBuf {
    folder(address).join("key")
}

/// The key the machine answers with, as the person said yes to it.
pub fn known_hosts(address: &Address) -> PathBuf {
    folder(address).join("known_hosts")
}

pub fn passphrase(address: &Address) -> Result<Option<String>, Failure> {
    keychain::answered(keychain::get(SERVICE, &address.to_string())).map_err(Failure::internal)
}

/// Whether there is a key that can be used, as an earlier try leaves it.
pub fn is_there(address: &Address) -> Result<bool, Failure> {
    Ok(file(address).exists() && known_hosts(address).exists() && passphrase(address)?.is_some())
}

/// Makes the key, to be used with a machine that answers with `known`, the lines of a `known_hosts`.
pub fn make(address: &Address, known: &str) -> Result<(), Failure> {
    forget(address)?;
    let folder = folder(address);
    private_folder(&folder)?;
    let passphrase = base64url::encode(&crate::shared::random::bytes::<32>()?);
    let file = file(address);
    let file = file.to_string_lossy();
    let env = Asks::NewKey.env();
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let args = ["-q", "-t", "ed25519", "-C", "mesa", "-f", &file];
    let twice = format!("{passphrase}\n{passphrase}\n");
    let made = run_input_env("/usr/bin/ssh-keygen", &args, 30, twice.as_bytes(), &env);
    if !made.as_ref().is_some_and(|made| made.ok) {
        let _ = forget(address);
        let why = made.as_ref().and_then(|made| made.detail());
        return Err(Failure::internal(format!(
            "no key could be made: {}",
            why.unwrap_or("ssh-keygen did not run")
        )));
    }
    let kept = keychain::asked(keychain::set(SERVICE, &address.to_string(), &passphrase));
    let written = kept.and_then(|()| {
        std::fs::write(known_hosts(address), known)
            .map_err(|e| Failure::internal(format!("cannot write in {}: {e}", folder.display())))
    });
    written.inspect_err(|_| {
        let _ = forget(address);
    })
}

/// Whether Mesa knows the key the machine answers with. One it makes itself has none before it runs.
pub fn answers(address: &Address) -> bool {
    std::fs::metadata(known_hosts(address)).is_ok_and(|file| file.len() > 0)
}

/// Keeps the lines of a `known_hosts` that the machine must answer with from now on.
pub fn answers_with(address: &Address, known: &str) -> Result<(), Failure> {
    crate::shared::state::written(&known_hosts(address), known.as_bytes(), 0o600)
}

/// The public half of the key.
pub fn public(address: &Address) -> Result<String, Failure> {
    let path = file(address).with_extension("pub");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| Failure::internal(format!("cannot read {}: {e}", path.display())))?;
    Ok(text.trim().to_owned())
}

/// The line that lets the key in, for the machine's `authorized_keys`: a terminal and commands, and no
/// forwarding.
pub fn line(address: &Address) -> Result<String, Failure> {
    Ok(format!("restrict,pty {}", public(address)?))
}

/// Takes the key, its passphrase and the machine's own key off this Mac.
pub fn forget(address: &Address) -> Result<(), Failure> {
    let folder = folder(address);
    if !folder.exists() {
        return Ok(());
    }
    keychain::asked(keychain::delete(SERVICE, &address.to_string()))?;
    std::fs::remove_dir_all(&folder)
        .map_err(|e| Failure::internal(format!("cannot remove {}: {e}", folder.display())))
}

/// The person's own `known_hosts`: read, never written.
pub fn theirs() -> PathBuf {
    Path::new(&crate::profile::context::home()).join(".ssh/known_hosts")
}

/// The keys the person's own `known_hosts` has for `address`, as lines of one of Mesa's.
pub fn known_to_them(address: &Address, theirs: &Path) -> Option<String> {
    let name = address.known_as();
    // `ssh` takes the key it has of the host for one on another port of it too.
    listed(&name, &name, theirs).or_else(|| listed(&address.host, &name, theirs))
}

/// The keys `theirs` has under `host`, as lines that give them to `name`.
fn listed(host: &str, name: &str, theirs: &Path) -> Option<String> {
    let file = theirs.to_string_lossy();
    let args = ["-F", host, "-f", &file];
    let found = run_input_env("/usr/bin/ssh-keygen", &args, 30, b"", &[])?;
    let lines = found.stdout.lines();
    // A `#` line is ssh-keygen's own, and an `@` one revokes a key or names an authority's.
    let keys = lines.filter(|line| !line.starts_with(['#', '@']));
    let keys: String = keys
        .filter_map(|line| {
            let mut words = line.split(' ').skip(1);
            Some(format!("{name} {} {}\n", words.next()?, words.next()?))
        })
        .collect();
    (!keys.is_empty()).then_some(keys)
}

/// The fingerprint of the first key in the lines of a `known_hosts`, as OpenSSH shows it.
pub fn fingerprint(known: &str) -> Option<String> {
    let key = known.lines().next()?.split(' ').nth(2)?;
    let bytes = base64url::from_standard(key.trim())?;
    let print = ring::digest::digest(&ring::digest::SHA256, &bytes);
    let print = base64url::standard(print.as_ref());
    Some(format!("SHA256:{}", print.trim_end_matches('=')))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_fingerprint_is_the_one_openssh_shows() {
        let known = "tide.example ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f";
        assert_eq!(
            super::fingerprint(known).unwrap(),
            "SHA256:ZkAslGjFiUHdGf/WUL8rQvkib4PTvQatUV0OUQSncCA"
        );
        assert_eq!(super::fingerprint("tide.example ssh-ed25519"), None);
    }
}
