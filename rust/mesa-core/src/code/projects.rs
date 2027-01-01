//! The projects of this machine, the host each has its code at, and whether git here gets to it: tried by
//! a read alone.

use std::time::Duration;

use serde_json::{Value, json};

use super::github::choice::{Stuck, repository};
use super::hosts::{HOSTS, Host, of};
use super::notes::Notes;
use super::settings;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::git::remote::{is_host, one_name, ssh_host, written};
use crate::shared::at_once::at_once;
use crate::shared::process::Ran;

pub const READ: Duration = Duration::from_secs(15);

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
    path: String,
    /// As far as this machine can tell.
    pub host: String,
    /// `owner/name`, at a host with a sign-in.
    pub repo: Option<String>,
    /// The name its address has for the person there.
    pub user: Option<String>,
    /// The name its remote has for the host, when that is one of this machine's SSH config, or of none.
    pub alias: Option<String>,
    /// The same of the Mac's, which git's rules send to the host.
    pub mac_alias: Option<String>,
    pub tried: Tried,
    /// The account it uses, where there is a choice.
    pub account: Option<String>,
    /// Why it has none.
    pub stuck: Option<Stuck>,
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
            _ if self.stuck == Some(Stuck::Silent) => "no-answer",
            Tried::NoSuchHost if self.alias.is_some() => "alias",
            // The Mac's name for the host is known to git here once Mesa's rules are.
            Tried::NoSuchHost if self.mac_alias.is_some() && !works => "not-signed-in",
            _ if unknown => "alias",
            Tried::NoSuchHost | Tried::NoAnswer => "no-answer",
            _ if self.button().is_none() => "no-button",
            Tried::Unseen if works || self.alias.is_some() => "no-access",
            Tried::Refused if self.account.is_some() => "ended",
            // A key of the alias, or an address or rule of the person's: signing in changes nothing for it.
            _ if works || self.alias.is_some() => "own-way",
            Tried::Refused => "ended",
            _ => "not-signed-in",
        })
    }

    pub fn json(&self, works: bool) -> Value {
        let why = self.why(works);
        json!({"name": self.name, "host": self.host, "alias": self.alias, "account": self.account, "ok": why.is_none(), "why": why})
    }

    /// Reads it with plain git.
    pub fn read(&mut self) {
        let ran = ls_remote(&self.path, &[], &["origin", "HEAD"], &[], READ);
        self.tried = tried(ran.as_ref());
    }
}

/// The projects with a remote, none of them tried yet. `aliases` are the Mac's names for a host, with the host.
pub fn listed(call: &Call, aliases: &[(String, String)]) -> Result<Vec<Project>, Failure> {
    let registry = crate::receipts::record_scope::registry(call)?;
    let mut aliases = aliases.to_vec();
    for host in &HOSTS {
        let notes = Notes::of(host);
        let its = notes.each("mesa.alias");
        aliases.extend(its.map(|alias| (alias.to_owned(), host.host.to_owned())));
    }
    // Each may ask ssh for a name.
    let all = at_once(registry.iter(), |entry| one(entry, &aliases));
    Ok(all.into_iter().flatten().collect())
}

/// Not `git remote get-url`, which gives it as git's own rules rewrite it.
fn origin(path: &str) -> Option<String> {
    crate::git::command::git(path, &["config", "--get", "remote.origin.url"])?.ok()
}

fn one(entry: &Value, aliases: &[(String, String)]) -> Option<Project> {
    let path = entry["path"].as_str()?;
    let remote = origin(path)?;
    let (mut host, mut alias) = host_of(&remote)?;
    let mut mac_alias = None;
    if of(&host).is_none()
        && let Some((_, real)) = aliases.iter().find(|(name, _)| *name == host)
    {
        (host, mac_alias, alias) = (real.clone(), Some(host), None);
    }
    let written = written(&remote)?;
    // Git's rules go by the very letters of an address.
    if written.ssh && alias.is_none() && written.name != written.host && mac_alias.is_none() {
        mac_alias = of(&host).map(|_| written.name.clone());
    }
    let at_a_host = of(&host).is_some();
    Some(Project {
        name: entry["name"].as_str()?.to_owned(),
        path: path.to_owned(),
        repo: at_a_host.then(|| repository(&written.path)).flatten(),
        user: (!written.ssh)
            .then(|| url::Url::parse(remote.trim()).ok())
            .flatten()
            .map(|url| url.username().to_owned())
            .filter(|user| !user.is_empty()),
        host,
        alias,
        mac_alias,
        tried: Tried::NoAnswer,
        account: None,
        stuck: None,
    })
}

/// The repository in the folder `cwd`, as git's own rules rewrite its address.
pub fn repo_at(cwd: &str) -> Option<String> {
    let url = crate::git::command::git(cwd, &["remote", "get-url", "origin"])?.ok()?;
    let (provider, repo) = crate::prs::reach::provider::provider_of(&url)?;
    (provider == "github").then_some(repo)
}

/// A repository of a project whose code is at `host`, by the host's own name.
pub fn any_at(call: &Call, host: &Host) -> Option<String> {
    let all = listed(call, &[]).ok()?;
    let mut its = all.into_iter().filter(|project| project.host == host.host);
    its.find(|project| project.alias.is_none())?.repo
}

/// The host of `remote`, and the alias it has for it.
pub fn host_of(remote: &str) -> Option<(String, Option<String>)> {
    let remote = written(remote)?;
    let real = remote.ssh.then(|| ssh_host(&remote.name)).flatten();
    let mut real = one_name(real.as_deref().unwrap_or(&remote.host)).to_owned();
    let alias = remote.ssh && (real != one_name(&remote.host) || !is_host(&remote.host));
    if real == remote.host && of(&real).is_none() {
        // As it is written, for a Mac whose SSH config has the name: ssh reads one in its very letters.
        real.clone_from(&remote.name);
    }
    Some((real, alias.then_some(remote.name)))
}

/// Reads `repo` of `host` as `user` with `token`, whatever else git would sign in with here.
pub fn reads(host: &Host, repo: &str, user: &str, token: &str, limit: Duration) -> Tried {
    let url = format!("https://{}/{repo}.git", host.host);
    let say = "!printf 'username=%s\\npassword=%s\\n' \"$MESA_CODE_USER\" \"$MESA_CODE_TOKEN\" #";
    let rules = settings::for_once(host, &url, say);
    let rules: Vec<String> = rules.map(|(key, value)| format!("{key}={value}")).collect();
    let with: Vec<&str> = rules.iter().flat_map(|rule| ["-c", rule]).collect();
    let env = [("MESA_CODE_USER", user), ("MESA_CODE_TOKEN", token)];
    let home = crate::profile::context::home();
    tried(ls_remote(&home, &with, &[&url, "HEAD"], &env, limit).as_ref())
}

/// The names of every tag on the origin of the project at `path`, with the git access the person has.
/// None when git does not answer or may not read it.
pub(crate) fn tags(path: &str) -> Option<Vec<String>> {
    let ran = ls_remote(path, &[], &["--tags", "--refs", "origin"], &[], READ)?;
    let names = ran.stdout.lines();
    let names = names.filter_map(|line| line.split_once("\trefs/tags/"));
    ran.ok
        .then(|| names.map(|(_, name)| name.trim().to_owned()).collect())
}

/// Runs `git ls-remote` on `what`, from the folder `path`, with `settings` and `env` added; nothing
/// is asked and nothing changes.
fn ls_remote(
    path: &str,
    settings: &[&str],
    what: &[&str],
    env: &[(&str, &str)],
    limit: Duration,
) -> Option<Ran> {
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
    let args = [&["-C", path], settings, &["ls-remote", "-q"], what].concat();
    let env = [&quiet, env].concat();
    crate::shared::process::run_input_env("git", &args, limit.as_secs(), b"", &env)
}

fn tried(ran: Option<&Ran>) -> Tried {
    match ran {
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
        // No account of the machine's reads it, or which one is not chosen (credential.rs).
        "told us to quit",
    ]) {
        Tried::Unseen
    } else if has(&["could not resolve host"]) {
        Tried::NoSuchHost
    } else {
        Tried::NoAnswer
    }
}
