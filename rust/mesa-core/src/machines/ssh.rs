//! The one place that writes an `ssh` command line. What varies in it is where to and the profile, both
//! checked (store.rs), and for a terminal the machine's own tmux arguments, each quoted.
//!
//! A machine added by a name goes by the person's SSH config. One that Mesa keeps itself (ADR-0055) goes
//! by nothing but what is written here: no config is read, and a config file is never made.

use std::path::Path;

use super::own::address::Address;
use super::own::askpass::Asks;
use super::own::key;
use super::store::{Machine, Way};
use crate::shared::process::{program, shell_word};

const SSH: &str = "/usr/bin/ssh";

/// Nothing is forwarded, and a lost network ends it within 15 s. For a name, the person's config
/// may set the rest (address, user, key, gateway); a connection it shares, or a command it runs, is
/// not for this. 20 s, as a cloud's gateway can take long to open.
const OPTIONS: [&str; 11] = [
    "ConnectTimeout=20",
    "ServerAliveInterval=5",
    "ServerAliveCountMax=3",
    "ForwardAgent=no",
    "ForwardX11=no",
    "ClearAllForwardings=yes",
    "Tunnel=no",
    "PermitLocalCommand=no",
    "RemoteCommand=none",
    "ControlPath=none",
    "EscapeChar=none",
];

/// Nothing asks.
const SILENT: &str = "BatchMode=yes";

/// Only a key signs in. Not `BatchMode`, with which `ssh` would not ask Mesa for the key's passphrase: what
/// it asks goes to Mesa alone, so it never waits for a person either.
const KEPT: [&str; 7] = [
    "BatchMode=no",
    "PreferredAuthentications=publickey",
    "PasswordAuthentication=no",
    "KbdInteractiveAuthentication=no",
    "NumberOfPasswordPrompts=1",
    "IdentitiesOnly=yes",
    "IdentityAgent=none",
];

/// Only the password signs in, asked for once in `ssh`'s own words. What the machine itself would ask
/// (keyboard-interactive) is off.
const PASSWORD: [&str; 5] = [
    "BatchMode=no",
    "PreferredAuthentications=password",
    "PubkeyAuthentication=no",
    "KbdInteractiveAuthentication=no",
    "NumberOfPasswordPrompts=1",
];

/// Who signs in on a machine Mesa has no way in to yet.
#[derive(Clone, Copy, PartialEq)]
pub enum First {
    /// The keys and the agent `ssh` finds by itself.
    Keys,
    /// The person, whose password is on the run's stdin.
    Password,
}

/// `option` with a file's path, as `ssh` reads it.
fn path_option(option: &str, path: &Path) -> String {
    let path = path.to_string_lossy();
    let path = path.replace('\\', "\\\\").replace('"', "\\\"");
    format!("{option}=\"{}\"", path.replace('%', "%%"))
}

fn line(
    env: &[(&str, String)],
    first: &[&str],
    options: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let mut words = Vec::new();
    if !env.is_empty() {
        words.push(program("/usr/bin/env"));
        words.extend(env.iter().map(|(name, value)| format!("{name}={value}")));
    }
    words.push(program(SSH));
    words.extend(first.iter().map(|word| (*word).to_owned()));
    for option in options.into_iter().chain(OPTIONS.map(str::to_owned)) {
        words.extend(["-o".to_owned(), option]);
    }
    words
}

/// The program and its options for a machine Mesa keeps itself, which must answer with a key in `known`.
/// `gateway` is the option for one that is reached through a command of Mesa's (google/reach.rs).
fn own(
    tty: &[&str],
    address: &Address,
    gateway: Option<String>,
    asks: Option<&Asks>,
    known: &Path,
    options: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let first = [&["-F", "/dev/null"], tty].concat();
    let env = asks.map(Asks::env).unwrap_or_default();
    let mut all: Vec<String> = options.into_iter().chain(gateway).collect();
    all.push(format!("Port={}", address.port));
    all.push(path_option("UserKnownHostsFile", known));
    all.extend(["UpdateHostKeys=no", "HashKnownHosts=no"].map(str::to_owned));
    line(&env, &first, all)
}

/// The program and its options, before where to.
fn ssh(tty: &str, machine: &Machine) -> Vec<String> {
    let address = match &machine.way {
        Way::Alias(_) => return line(&[], &[tty], [SILENT.to_owned()]),
        Way::Own(address) => address,
    };
    let mut options: Vec<String> = KEPT.map(str::to_owned).into();
    options.extend([
        path_option("IdentityFile", &key::file(address)),
        "StrictHostKeyChecking=yes".to_owned(),
        "GlobalKnownHostsFile=/dev/null".to_owned(),
    ]);
    let known = key::known_hosts(address);
    own(
        &[tty],
        address,
        machine.gateway(),
        Some(&Asks::Key(address)),
        &known,
        options,
    )
}

/// `words` as one line that a shell splits again.
fn quoted(words: &[String]) -> String {
    let words: Vec<String> = words.iter().map(|word| shell_word(word)).collect();
    words.join(" ")
}

/// `remote` on the machine: a fixed command, never a person's words.
pub fn run(tty: &str, machine: &Machine, remote: &str) -> Vec<String> {
    let mut words = ssh(tty, machine);
    let to = match &machine.way {
        Way::Alias(alias) => alias.clone(),
        Way::Own(address) => address.target(),
    };
    words.extend(["--".to_owned(), to, remote.to_owned()]);
    words
}

/// `mesa serve` on the machine, on this command's stdin and stdout.
pub fn serve(machine: &Machine) -> Vec<String> {
    let remote = format!("mesa --profile {} serve", machine.profile);
    run("-T", machine, &remote)
}

/// `argv` in a terminal on the machine, whose shell splits the line again: each word is quoted.
pub fn terminal(machine: &Machine, argv: &[String]) -> Vec<String> {
    run("-tt", machine, &format!("exec {}", quoted(argv)))
}

/// The `ssh` git runs to reach a machine's vault, as its GIT_SSH_COMMAND: git adds where to and its own
/// command, and a shell splits the line.
pub fn for_git(machine: &Machine) -> String {
    quoted(&ssh("-T", machine))
}

/// Asks a computer for its key and signs in with nothing. The key goes to the file `found` when `theirs`, the
/// person's own `known_hosts`, does not have it; `ssh` refuses one that is not the one in there.
pub fn look(machine: &Machine, address: &Address, found: &Path, theirs: &Path) -> Vec<String> {
    let options = [
        SILENT.to_owned(),
        "PreferredAuthentications=none".to_owned(),
        "StrictHostKeyChecking=accept-new".to_owned(),
        path_option("GlobalKnownHostsFile", theirs),
    ];
    let mut words = own(&["-T"], address, machine.gateway(), None, found, options);
    words.extend(["--".to_owned(), address.target(), "true".to_owned()]);
    words
}

/// `remote` on a computer Mesa has no key on yet, which must answer with a key in the file `known`.
pub fn first(address: &Address, known: &Path, who: First, remote: &str) -> Vec<String> {
    let strict = [
        "StrictHostKeyChecking=yes",
        "GlobalKnownHostsFile=/dev/null",
    ];
    let asks = Asks::Password(address);
    // `-n`: a password that was not asked for is not sent on to the command there.
    let mut words = match who {
        First::Keys => {
            let options = [SILENT, "PreferredAuthentications=publickey"];
            let options = options.into_iter().chain(strict).map(str::to_owned);
            own(&["-T", "-n"], address, None, None, known, options)
        }
        First::Password => {
            let options = PASSWORD.into_iter().chain(strict).map(str::to_owned);
            own(&["-T", "-n"], address, None, Some(&asks), known, options)
        }
    };
    words.extend(["--".to_owned(), address.target(), remote.to_owned()]);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tide() -> Machine {
        Machine::checked("tide", Way::Alias("tide-pool".into()), "shore").unwrap()
    }

    fn kept() -> Machine {
        let address = Address::read("tide@tide.example:2222").unwrap();
        Machine::checked("tide", Way::Own(address), "shore").unwrap()
    }

    #[test]
    fn a_machines_serve_is_one_fixed_command() {
        let line = serve(&tide()).join(" ");
        let options = OPTIONS.map(|o| format!("-o {o}")).join(" ");
        assert!(
            line.ends_with(&format!(
                "ssh -T -o BatchMode=yes {options} -- tide-pool mesa --profile shore serve"
            )),
            "{line}"
        );
    }

    #[test]
    fn a_kept_machine_goes_by_no_config_and_only_its_own_key_and_file() {
        let words = serve(&kept());
        let line = words.join(" ");
        assert!(line.contains(" SSH_ASKPASS_REQUIRE=force "), "{line}");
        assert!(
            line.contains("ssh -F /dev/null -T -o BatchMode=no "),
            "{line}"
        );
        for option in [
            "PasswordAuthentication=no",
            "KbdInteractiveAuthentication=no",
            "StrictHostKeyChecking=yes",
            "GlobalKnownHostsFile=/dev/null",
            "Port=2222",
        ] {
            assert!(words.iter().any(|word| word == option), "{option}: {line}");
        }
        assert!(
            line.contains(".mesa/.machine-keys/tide@tide.example:2222/key\""),
            "{line}"
        );
        assert!(!line.contains(".ssh/"), "{line}");
        assert!(line.ends_with(" -- tide@tide.example mesa --profile shore serve"));
        assert!(for_git(&kept()).contains("'Port=2222'"));
    }

    #[test]
    fn a_path_is_one_word_for_ssh() {
        let option = path_option("IdentityFile", Path::new("/a b/50%/key"));
        assert_eq!(option, "IdentityFile=\"/a b/50%%/key\"");
    }

    #[test]
    fn a_terminals_words_reach_the_machines_shell_quoted() {
        let argv = ["tmux", "attach", "it's; touch /tmp/x"].map(str::to_owned);
        let line = terminal(&tide(), &argv);
        assert_eq!(
            line.last().unwrap(),
            r"exec 'tmux' 'attach' 'it'\''s; touch /tmp/x'"
        );
    }
}
