//! The projects of this machine, the host each has its code at, and whether git here gets to it: tried by
//! a read alone.

use serde_json::{Value, json};

use super::hosts::{Host, of};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::git::remote::{is_host, one_name, ssh_host, written};

const SECONDS: u64 = 15;

/// What came of a read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tried {
    Reached,
    /// Nothing to sign in with.
    Unsigned,
    /// What there was to sign in with is not taken.
    Refused,
    /// The host has no such repository, or none for this account.
    Unseen,
    NoSuchHost,
    NoAnswer,
}

pub struct Project {
    pub name: String,
    /// As far as this machine can tell.
    pub host: String,
    /// The name its remote has for the host, when that is one of an SSH config.
    pub alias: Option<String>,
    pub tried: Tried,
}

impl Project {
    pub fn button(&self) -> Option<&'static Host> {
        of(&self.host)
    }

    /// Why git did not get to it, for one whose host's sign-in `works`, or does not.
    fn why(&self, works: bool) -> Option<&'static str> {
        let unknown = self.alias.as_ref() == Some(&self.host);
        Some(match self.tried {
            Tried::Reached => return None,
            Tried::NoSuchHost if self.alias.is_some() => "alias",
            _ if unknown => "alias",
            Tried::NoSuchHost | Tried::NoAnswer => "no-answer",
            _ if self.button().is_none() => "no-button",
            Tried::Unseen if works || self.alias.is_some() => "no-access",
            // A key of the alias, or an address or rule of the person's: signing in changes nothing for it.
            _ if works || self.alias.is_some() => "own-way",
            Tried::Refused => "ended",
            _ => "not-signed-in",
        })
    }

    pub fn json(&self, works: bool) -> Value {
        let why = self.why(works);
        json!({"name": self.name, "host": self.host, "alias": self.alias, "ok": why.is_none(), "why": why})
    }
}

/// The projects with a remote, each tried, all at once.
pub fn all(call: &Call) -> Result<Vec<Project>, Failure> {
    let registry = crate::receipts::record_scope::registry(call)?;
    Ok(std::thread::scope(|scope| {
        let asked: Vec<_> = registry
            .iter()
            .map(|entry| scope.spawn(|| one(entry)))
            .collect();
        let each = asked.into_iter().filter_map(|one| one.join().ok());
        each.flatten().collect()
    }))
}

/// The folder of a project whose code is at `host`, by the host's own name.
pub fn folder_at(call: &Call, host: &Host) -> Option<String> {
    let registry = crate::receipts::record_scope::registry(call).ok()?;
    registry.iter().find_map(|entry| {
        let path = entry["path"].as_str()?;
        let (at, alias) = place(path)?;
        (at == host.host && alias.is_none()).then(|| path.to_owned())
    })
}

/// The host of the project at `path`, and the alias its remote has for it.
fn place(path: &str) -> Option<(String, Option<String>)> {
    // Not `git remote get-url`, which gives it as git's own rules rewrite it.
    host_of(&crate::git::command::git(path, &["config", "--get", "remote.origin.url"])?.ok()?)
}

/// The host of `remote`, and the alias it has for it.
pub fn host_of(remote: &str) -> Option<(String, Option<String>)> {
    let remote = written(remote)?;
    let real = remote.ssh.then(|| ssh_host(&remote.host)).flatten();
    let real = one_name(real.as_deref().unwrap_or(&remote.host)).to_owned();
    let alias = remote.ssh && (real != one_name(&remote.host) || !is_host(&remote.host));
    Some((real, alias.then_some(remote.host)))
}

fn one(entry: &Value) -> Option<Project> {
    let path = entry["path"].as_str()?;
    let (host, alias) = place(path)?;
    Some(Project {
        name: entry["name"].as_str()?.to_owned(),
        host,
        alias,
        tried: tried(path, &[], &[]),
    })
}

/// Reads the main branch's name of `path`'s remote with `settings` and `env` added; nothing is asked and
/// nothing changes.
pub fn tried(path: &str, settings: &[&str], env: &[(&str, &str)]) -> Tried {
    let own = crate::git::command::git(path, &["config", "--get", "core.sshCommand"]);
    let ssh = own.and_then(Result::ok).unwrap_or_else(|| "ssh".to_owned());
    let ssh = format!("{} -o BatchMode=yes", ssh.trim());
    let quiet = [
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_ASKPASS", "/bin/false"),
        ("GIT_SSH_COMMAND", ssh.as_str()),
        ("GIT_ALLOW_PROTOCOL", "https:http:ssh"),
        ("LC_ALL", "C"),
    ];
    let args = [
        &["-C", path],
        settings,
        &["ls-remote", "-q", "origin", "HEAD"],
    ]
    .concat();
    let env = [&quiet, env].concat();
    match crate::shared::process::run_input_env("git", &args, SECONDS, b"", &env) {
        None => Tried::NoAnswer,
        Some(ran) if ran.ok => Tried::Reached,
        Some(ran) => read(&ran.stderr),
    }
}

/// What git's words for a failed read say.
fn read(said: &str) -> Tried {
    let said = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|words| said.contains(words));
    if has(&[
        "could not read username",
        "could not read password",
        "permission denied (",
        "host key verification failed",
    ]) {
        Tried::Unsigned
    } else if has(&[
        "authentication failed",
        "invalid username or token",
        "returned error: 401",
    ]) {
        Tried::Refused
    } else if has(&[
        "repository not found",
        "may not have access",
        "returned error: 403",
        "not found",
    ]) {
        Tried::Unseen
    } else if has(&["could not resolve host"]) {
        Tried::NoSuchHost
    } else {
        Tried::NoAnswer
    }
}
