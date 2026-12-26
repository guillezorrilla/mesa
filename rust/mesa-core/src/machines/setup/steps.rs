//! The steps that make a machine ready, and the state of each as the machine shows it.

use serde_json::{Value, json};

use super::seen::Seen;
use crate::agents::sign_in::ways::way;
use crate::machines::store::Machine;
use crate::machines::vault_copy::Copy;
use crate::shared::programs::install;
use crate::shared::system::System;

/// The programs Mesa and its agents use on a machine, by Debian's and Ubuntu's names.
const TOOLS: &str = "sudo apt-get update && sudo apt-get install -y tmux git curl ca-certificates python3 rsync make dbus-user-session bubblewrap";

const STAY: &str = "sudo loginctl enable-linger \"$USER\"";

/// The steps in their order: each may need the ones before it. The last word is whether it can be
/// left out.
pub(super) const STEPS: [(&str, &str, bool); 12] = [
    ("mesa", "Mesa", false),
    ("tools", "tmux and git", false),
    ("stay", "Keep working after you sign out", false),
    ("vault", "The vault", false),
    ("restart", "Sessions come back after a restart", true),
    ("claude", "Claude Code", true),
    ("antigravity", "Antigravity", true),
    ("codex", "Codex", true),
    ("trust", "Your projects' folders", false),
    ("project", "A project", true),
    ("copy", "The vault on this Mac", true),
    ("phone", "Your phone", true),
];

pub(super) struct Step {
    pub id: &'static str,
    pub title: &'static str,
    can_skip: bool,
    /// `done`, `todo`, `waits` for a step before it, or `skipped`.
    pub state: &'static str,
    pub line: String,
    /// What a person runs in a terminal on the machine.
    pub commands: Vec<String>,
    /// Whether the machine is not ready without it.
    pub needed: bool,
    /// An agent that is signed in, and still has pages of its own for the person.
    pub asks: bool,
}

impl Step {
    pub fn json(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "state": self.state,
            "line": self.line,
            "commands": self.commands,
            "canSkip": self.can_skip,
            "needed": self.needed,
            "asks": self.asks,
        })
    }
}

/// Whether `a` is an older version than `b`; not when either is none.
fn older(a: &str, b: &str) -> bool {
    use crate::release::semver::{compare, parse};
    match (parse(a), parse(b)) {
        (Some(a), Some(b)) => compare(&a, &b).is_lt(),
        _ => false,
    }
}

/// The first step: Mesa there, and of this Mac's version.
fn mesa(there: Option<&str>, here: &str) -> (bool, String, Vec<String>) {
    match there {
        Some(there) if there == here => (true, format!("Mesa {here} is there."), vec![]),
        Some(there) if older(here, there) => (
            false,
            format!("The machine has Mesa {there} and this Mac {here}. Update Mesa on this Mac."),
            vec![],
        ),
        Some(there) => (
            false,
            format!("The machine has Mesa {there} and this Mac {here}. They must be the same."),
            vec!["mesa update install".to_owned()],
        ),
        None => (
            false,
            "This puts Mesa in ~/.local/bin and lets SSH find it, on a machine that is yours alone.".to_owned(),
            vec![
                format!("curl -fsSL https://github.com/guillezorrilla/mesa/releases/download/v{here}/install.sh | sh"),
                // Not when the download failed, as its shell then ended well with nothing.
                "~/.local/bin/mesa --version && sudo ln -sf ~/.local/bin/mesa /usr/local/bin/mesa".to_owned(),
            ],
        ),
    }
}

/// What a person still has to run on a machine before Mesa works there, in one go. Mesa comes last, as SSH
/// finding it says that all before it is done. What cannot be mended there is said instead.
pub(in crate::machines) fn to_install(seen: Option<&Seen>) -> Result<Vec<String>, String> {
    let here = &crate::cli::table::table().version;
    let (done, line, commands) = mesa(seen.map(|seen| seen.version.as_str()), here);
    if seen.is_some() && !done {
        return if commands.is_empty() {
            Err(line)
        } else {
            Ok(commands)
        };
    }
    let fine = |name: &str| seen.is_some_and(|seen| seen.check(name).0);
    let tools = (!fine("tmux") || !fine("git")).then(|| TOOLS.to_owned());
    let stay = (!fine("lingering")).then(|| STAY.to_owned());
    Ok(tools.into_iter().chain(stay).chain(commands).collect())
}

/// A step's state as the machine shows it: done, its line, and its commands.
fn look(id: &str, machine: &Machine, seen: &Seen) -> (bool, String, Vec<String>) {
    let of_profile = |words: &str| match machine.profile.as_str() {
        "default" => format!("mesa {words}"),
        profile => format!("mesa --profile {profile} {words}"),
    };
    match id {
        "tools" => {
            let done = seen.check("tmux").0 && seen.check("git").0;
            let line = "Sessions run in tmux, and the rest is what agents use. This needs sudo, so you run it.";
            (done, line.to_owned(), vec![TOOLS.to_owned()])
        }
        "stay" => {
            let (done, _) = seen.check("lingering");
            let line = "Linux ends your programs when you sign out. This keeps them, with nobody signed in.";
            (done, line.to_owned(), vec![STAY.to_owned()])
        }
        "vault" => {
            let (done, _) = seen.check("vault");
            let line = "The notes of this machine's sessions. It lives on the machine: start a new one, or copy this Mac's.";
            (done, line.to_owned(), vec![])
        }
        "restart" => {
            let (done, _) = seen.check("restart");
            let line = "If the machine restarts, your sessions open again and automations go on. Mesa adds itself to the machine's startup services.";
            (
                done,
                line.to_owned(),
                vec![of_profile("automations install")],
            )
        }
        "project" => {
            let some = seen.projects.as_array().is_some_and(|all| !all.is_empty());
            let line = "Give its git address. The machine clones it itself, so a private one needs a key or a sign-in there first.";
            (some, line.to_owned(), vec![])
        }
        "trust" => {
            let all = seen.agents.as_array();
            let answered = all.is_some_and(|all| all.iter().any(|one| one["trust"].is_string()));
            let line = "An agent asks before it runs in a folder it has not seen. Answer once for all your projects there. Agents can make mistakes and run code, so say yes only for code you trust.";
            (answered, line.to_owned(), vec![])
        }
        "copy" => {
            let copy = Copy::read(&machine.name);
            let stopped = copy.as_ref().filter(|copy| copy.stopped());
            let line = "A copy of its notes and attachments to read here, also while the machine is off. It follows the machine over the same SSH connection.";
            (
                stopped.is_none() && copy.as_ref().is_some_and(|copy| copy.at.is_some()),
                stopped.map_or(line.to_owned(), |copy| copy.words()),
                vec![],
            )
        }
        "phone" => {
            let done = seen.phone["paired"] == true;
            let line = "This adds the machine to your phone beside this Mac. Nothing is unpaired.";
            (done, line.to_owned(), vec![of_profile("phone pair")])
        }
        agent => {
            let all = seen.agents.as_array();
            let one = all.and_then(|all| all.iter().find(|a| a["agent"] == agent));
            let is = |key: &str| one.is_some_and(|one| one[key] == true);
            if asks(seen, agent) {
                let line = "It is signed in, and has questions of its own, such as its terms.";
                return (false, line.to_owned(), vec![]);
            }
            let line = match is("installed") {
                true => "It is there, and not signed in.",
                false => "It is not there yet: signing in installs it first.",
            };
            let way = way(agent);
            let install = crate::agents::command::binary(agent)
                .filter(|_| !is("installed"))
                // A machine is a Linux computer, whatever this one is.
                .map(|(program, _)| install::on(System::Linux, program).to_owned());
            let commands = install
                .into_iter()
                .chain(way.map(|way| way.command_there()))
                .collect();
            (is("signedIn"), line.to_owned(), commands)
        }
    }
}

/// Whether `agent` is signed in and still has pages of its own to show.
fn asks(seen: &Seen, agent: &str) -> bool {
    let all = seen.agents.as_array();
    all.is_some_and(|all| {
        all.iter()
            .any(|one| one["agent"] == agent && one["asks"] == true)
    })
}

/// The step that must be done before `id` can be.
fn needs(id: &str) -> Option<&'static str> {
    match id {
        "mesa" => None,
        "restart" | "project" | "copy" | "phone" => Some("vault"),
        _ => Some("mesa"),
    }
}

pub(super) fn steps(machine: &Machine, seen: Option<&Seen>, here: &str) -> Vec<Step> {
    let version = seen.map(|seen| seen.version.as_str());
    let mut all: Vec<Step> = Vec::new();
    for (id, title, can_skip) in STEPS {
        let ready = needs(id).is_none_or(|need| {
            all.iter()
                .any(|step| step.id == need && step.state == "done")
        });
        let (done, line, commands) = match (id, seen) {
            ("mesa", _) => mesa(version, here),
            (_, Some(seen)) if ready => look(id, machine, seen),
            _ => (false, String::new(), vec![]),
        };
        let skipped = can_skip && machine.skipped.iter().any(|s| s == id);
        let state = match (done, skipped, ready) {
            (true, ..) => "done",
            (_, true, _) => "skipped",
            (_, _, true) => "todo",
            _ => "waits",
        };
        all.push(Step {
            id,
            title,
            can_skip,
            state,
            line,
            commands: if state == "done" { vec![] } else { commands },
            // The phone is a person's choice, and an agent can ask of a folder itself.
            needed: !["done", "skipped"].contains(&state) && !["phone", "trust"].contains(&id),
            asks: state == "todo" && seen.is_some_and(|seen| asks(seen, id)),
        });
    }
    // One signed-in agent is enough.
    let is_agent = |step: &Step| way(step.id).is_some();
    if all.iter().any(|s| is_agent(s) && s.state == "done") {
        for step in all.iter_mut().filter(|step| is_agent(step)) {
            step.needed = false;
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_ahead_of_the_mac_is_not_told_to_go_back() {
        assert!(mesa(Some("1.2.0"), "1.2.0").0);
        assert_eq!(mesa(Some("1.1.0"), "1.2.0").2, ["mesa update install"]);
        assert!(mesa(Some("1.3.0"), "1.2.0").2.is_empty());
        assert!(mesa(None, "1.2.0").2[0].contains("/v1.2.0/install.sh"));
    }
}
