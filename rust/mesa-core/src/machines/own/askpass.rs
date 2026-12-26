//! What `ssh` and `ssh-keygen` ask for on a machine Mesa keeps itself, answered by this binary as their
//! SSH_ASKPASS, so no secret is in an argument, the environment or a file. A run answers only the one
//! question it was started for, in OpenSSH's own words: never one that the machine wrote.

use std::io::Read;
use std::process::ExitCode;

use super::address::Address;
use super::key;

/// Which question this process answers, and nothing secret.
const FOR: &str = "MESA_ASKPASS";
const NEW_KEY: &str = "new-key";

/// The one question a run may be asked.
pub enum Asks<'a> {
    /// The passphrase of the key made for a machine, which is in the Keychain.
    Key(&'a Address),
    /// The person's password on a machine, the first line of the run's own stdin.
    Password(&'a Address),
    /// A new key's passphrase, twice, a line of the run's own stdin each.
    NewKey,
}

impl Asks<'_> {
    /// The environment that has `ssh` ask this binary, and no one else.
    pub fn env(&self) -> Vec<(&'static str, String)> {
        let what = match self {
            Asks::Key(address) => format!("key {address}"),
            Asks::Password(address) => format!("password {address}"),
            Asks::NewKey => NEW_KEY.to_owned(),
        };
        let me = crate::shared::self_path::exe().unwrap_or_default();
        vec![
            ("SSH_ASKPASS", me.to_string_lossy().into_owned()),
            ("SSH_ASKPASS_REQUIRE", "force".to_owned()),
            (FOR, what),
        ]
    }
}

/// The answer when this process is an askpass: `ssh` gives it the question alone.
pub fn answer() -> Option<ExitCode> {
    let what = std::env::var(FOR).ok()?;
    let mut args = std::env::args().skip(1);
    let (question, None) = (args.next()?, args.next()) else {
        return None;
    };
    let said = secret(&what, &question);
    if let Some(said) = &said {
        println!("{said}");
    }
    Some(ExitCode::from(u8::from(said.is_none())))
}

fn secret(what: &str, question: &str) -> Option<String> {
    if what == NEW_KEY {
        let asked = ["Enter passphrase", "Enter same passphrase"];
        return asked
            .iter()
            .any(|start| question.starts_with(start))
            .then(line)?;
    }
    let (kind, address) = what.split_once(' ')?;
    let address = Address::read(address)?;
    match kind {
        "key" if question == key_question(&address) => key::passphrase(&address).ok().flatten(),
        "password" if question == password_question(&address) => line(),
        _ => None,
    }
}

/// OpenSSH's own words, with the lengths it cuts them at.
fn key_question(address: &Address) -> String {
    let file = key::file(address);
    format!(
        "Enter passphrase for key '{:.100}': ",
        file.to_string_lossy()
    )
}

fn password_question(address: &Address) -> String {
    format!("{:.30}@{:.128}'s password: ", address.user, address.host)
}

/// One line of stdin, a byte at a time: what follows it is for the next question.
fn line() -> Option<String> {
    // SAFETY: this process's own stdin, which stays open; unbuffered, unlike `std::io::stdin`.
    let mut stdin = std::mem::ManuallyDrop::new(unsafe {
        <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(0)
    });
    let mut line = Vec::new();
    let mut byte = [0];
    while stdin.read(&mut byte).ok()? == 1 && byte[0] != b'\n' {
        line.push(byte[0]);
    }
    String::from_utf8(line).ok().filter(|line| !line.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_the_machine_wrote_gets_no_answer() {
        let address = Address::read("tide@tide.example").unwrap();
        assert_eq!(
            password_question(&address),
            "tide@tide.example's password: "
        );
        for (what, question) in [
            (
                "password tide@tide.example",
                "(tide@tide.example) Password: ",
            ),
            (
                "password tide@tide.example",
                "tide@reef.example's password: ",
            ),
            ("key tide@tide.example", "tide@tide.example's password: "),
            (
                "key tide@tide.example",
                "Enter passphrase for key '/tmp/other': ",
            ),
            ("new-key", "Password: "),
            ("", "Password: "),
        ] {
            assert_eq!(secret(what, question), None, "{what}: {question}");
        }
    }
}
