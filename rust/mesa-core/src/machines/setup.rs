//! `mesa machines setup`: what a machine still needs, step by step. Each step's state is read off the
//! machine each time, so the list can be asked for again at any time, and asking changes nothing there.
//! What needs a person (sudo, a scan) is a command to run in a terminal; Mesa never runs sudo.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::link::Link;
use super::store::{self, Machine};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::programs::install;
use crate::shared::system::System;

/// The programs Mesa and its agents use on a machine, by Debian's and Ubuntu's names.
const TOOLS: &str = "sudo apt-get update && sudo apt-get install -y tmux git curl ca-certificates python3 rsync make dbus-user-session bubblewrap";

/// The steps in their order: each may need the ones before it. The last word is whether it can be
/// left out.
const STEPS: [(&str, &str, bool); 11] = [
    ("mesa", "Mesa", false),
    ("tools", "tmux and git", false),
    ("stay", "Keep working after you sign out", false),
    ("vault", "The vault", false),
    ("restart", "Sessions come back after a restart", true),
    ("claude", "Claude Code", true),
    ("antigravity", "Antigravity", true),
    ("codex", "Codex", true),
    ("project", "A project", true),
    ("copy", "The vault on this Mac", true),
    ("phone", "Your phone", true),
];

struct Step {
    id: &'static str,
    title: &'static str,
    can_skip: bool,
    /// `done`, `todo`, `waits` for a step before it, or `skipped`.
    state: &'static str,
    line: String,
    /// What a person runs in a terminal on the machine.
    commands: Vec<String>,
    /// Whether the machine is not ready without it.
    needed: bool,
}

impl Step {
    fn json(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "state": self.state,
            "line": self.line,
            "commands": self.commands,
            "canSkip": self.can_skip,
            "needed": self.needed,
        })
    }
}

/// What the machine says of itself.
struct Seen {
    version: String,
    doctor: Value,
    agents: Value,
    projects: Value,
    phone: Value,
}

impl Seen {
    fn read(link: &mut Link) -> Result<Seen, Failure> {
        let mut ask = |args: &[&str]| -> Result<Value, Failure> {
            let args: Vec<String> = ["--json"]
                .iter()
                .chain(args)
                .map(|w| (*w).to_owned())
                .collect();
            let reply = link.call(&args, String::new)?.ok_or_else(|| {
                Failure::new("machine_away", "Mesa there is being replaced: try again")
            })?;
            // One it cannot answer yet, as with no profile, has nothing to show.
            Ok(super::link::read(&reply).unwrap_or(Value::Null))
        };
        Ok(Seen {
            doctor: ask(&["doctor"])?,
            agents: ask(&["agents", "accounts"])?,
            projects: ask(&["projects"])?,
            phone: ask(&["phone", "status"])?,
            version: link.version.clone(),
        })
    }

    /// Whether doctor's check `name` is fine, and what it says when not.
    fn check(&self, name: &str) -> (bool, String) {
        let checks = self.doctor["checks"].as_array();
        let found = checks.and_then(|all| all.iter().find(|c| c["name"] == name));
        found.map_or((false, String::new()), |c| {
            let hint = c["hint"].as_str().unwrap_or_default().to_owned();
            (c["ok"] == true, hint)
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
                "sudo ln -s ~/.local/bin/mesa /usr/local/bin/mesa".to_owned(),
            ],
        ),
    }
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
            let command = "sudo loginctl enable-linger \"$USER\"".to_owned();
            (done, line.to_owned(), vec![command])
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
        "copy" => {
            let copy = super::vault_copy::Copy::read(&machine.name);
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
            let line = match is("installed") {
                true => "It is there, and not signed in.",
                false => "It is not there yet: signing in installs it first.",
            };
            let way = crate::agents::sign_in::ways::way(agent);
            let install = crate::agents::command::binary(agent)
                .filter(|_| !is("installed"))
                // A machine is a Linux computer, whatever this one is.
                .map(|(program, _)| install::on(System::Linux, program).to_owned());
            let commands = install
                .into_iter()
                .chain(way.map(|way| way.command()))
                .collect();
            (is("signedIn"), line.to_owned(), commands)
        }
    }
}

/// The step that must be done before `id` can be.
fn needs(id: &str) -> Option<&'static str> {
    match id {
        "mesa" => None,
        "restart" | "project" | "copy" | "phone" => Some("vault"),
        _ => Some("mesa"),
    }
}

fn steps(machine: &Machine, seen: Option<&Seen>, here: &str) -> Vec<Step> {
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
            // The phone is a person's choice.
            needed: !["done", "skipped"].contains(&state) && id != "phone",
        });
    }
    // One signed-in agent is enough.
    let agents = ["claude", "antigravity", "codex"];
    let is_agent = |step: &Step| agents.contains(&step.id);
    if all.iter().any(|s| is_agent(s) && s.state == "done") {
        for step in all.iter_mut().filter(|step| is_agent(step)) {
            step.needed = false;
        }
    }
    all
}

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let mut machine = store::find(call.arg("name"))?;
    for (flag, out) in [("skip", true), ("unskip", false)] {
        let Some(id) = call.values.value(flag) else {
            continue;
        };
        let known = STEPS.into_iter();
        if !known.clone().any(|step| step.0 == id && step.2) {
            let can: Vec<&str> = known.filter(|step| step.2).map(|step| step.0).collect();
            let message = format!("no step {id} to leave out: {}", can.join(", "));
            return Err(Failure::usage(message));
        }
        machine = store::skip(&machine.name, id, out)?;
    }
    let here = &crate::cli::table::table().version;
    let seen = match Link::open(&machine) {
        Ok(mut link) if link.version == *here => Some(Seen::read(&mut link)?),
        // Another version may not know what is asked.
        Ok(link) => Some(Seen {
            version: link.version.clone(),
            doctor: Value::Null,
            agents: Value::Null,
            projects: Value::Null,
            phone: Value::Null,
        }),
        Err(failure) if failure.code == "machine_no_mesa" => None,
        Err(failure) => return Err(failure),
    };
    let all = steps(&machine, seen.as_ref(), here);
    let left = all.iter().filter(|step| step.needed).count();
    let terminal = format!("ssh -t {}", machine.alias);
    let data = json!({
        "name": machine.name,
        "terminal": terminal,
        "left": left,
        "steps": all.iter().map(Step::json).collect::<Vec<_>>(),
    });
    let mut text: Vec<String> = Vec::new();
    for step in &all {
        text.push(format!("{:<8}{}", step.state, step.title));
        if step.state == "todo" {
            text.push(format!("        {}", step.line));
            text.extend(step.commands.iter().map(|c| format!("          {c}")));
            text.extend(ours(step.id, &machine.name).map(|c| format!("        On this Mac: {c}")));
        }
    }
    if all.iter().any(|step| !step.commands.is_empty()) {
        text.push(format!("\nRun a machine's commands in {terminal}"));
    }
    Ok(say_data(call.json, &data, &text.join("\n")))
}

/// The command on this Mac that does a step.
fn ours(id: &str, name: &str) -> Option<String> {
    Some(match id {
        "vault" => format!("mesa machines vault new {name}, or mesa machines vault send {name}"),
        "restart" => format!("mesa --machine {name} automations install"),
        "project" => format!("mesa --machine {name} projects clone <address>"),
        "copy" => format!("mesa machines vault sync {name}"),
        "claude" | "antigravity" | "codex" => format!("mesa machines sign-in {name} {id}"),
        _ => return None,
    })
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
