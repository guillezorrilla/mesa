//! The one place that writes an `ssh` command line. What varies in it is the alias and the profile,
//! both checked (store.rs), and for a terminal the machine's own tmux arguments, each quoted.

use std::process::Command;

use super::store::Machine;

const SSH: &str = "/usr/bin/ssh";

/// Nothing asks, nothing is forwarded, and a lost network ends it within 15 s. The person's config
/// may set the rest (address, user, key, gateway); a connection it shares, or a command it runs, is
/// not for this. 20 s, as a cloud's gateway can take long to open.
const OPTIONS: [&str; 12] = [
    "BatchMode=yes",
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

fn line(tty: &str, machine: &Machine, remote: String) -> Vec<String> {
    let mut words = vec![crate::shared::process::program(SSH), tty.to_owned()];
    for option in OPTIONS {
        words.extend(["-o".to_owned(), option.to_owned()]);
    }
    words.extend(["--".to_owned(), machine.alias.clone(), remote]);
    words
}

/// `mesa serve` on the machine, on this command's stdin and stdout.
pub fn serve(machine: &Machine) -> Vec<String> {
    line(
        "-T",
        machine,
        format!("mesa --profile {} serve", machine.profile),
    )
}

/// `argv` in a terminal on the machine, whose shell splits the line again: each word is quoted.
pub fn terminal(machine: &Machine, argv: &[String]) -> Vec<String> {
    let words: Vec<String> = argv
        .iter()
        .map(|word| crate::shared::process::shell_word(word))
        .collect();
    line("-tt", machine, format!("exec {}", words.join(" ")))
}

/// The `ssh` git runs to reach a machine's vault, as its GIT_SSH_COMMAND: git adds the alias and its own
/// command, and a shell splits the line.
pub fn for_git() -> String {
    let mut words = vec![crate::shared::process::program(SSH), "-T".to_owned()];
    for option in OPTIONS {
        words.extend(["-o".to_owned(), option.to_owned()]);
    }
    let words: Vec<String> = words
        .iter()
        .map(|word| crate::shared::process::shell_word(word))
        .collect();
    words.join(" ")
}

pub fn command(argv: &[String]) -> Command {
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tide() -> Machine {
        Machine::checked("tide", "tide-pool", "shore").unwrap()
    }

    #[test]
    fn a_machines_serve_is_one_fixed_command() {
        let line = serve(&tide()).join(" ");
        let options = OPTIONS.map(|o| format!("-o {o}")).join(" ");
        assert!(
            line.ends_with(&format!(
                "ssh -T {options} -- tide-pool mesa --profile shore serve"
            )),
            "{line}"
        );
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
