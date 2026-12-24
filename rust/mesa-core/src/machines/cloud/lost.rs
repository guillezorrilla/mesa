//! What goes with a machine when it is deleted: said before the yes.

use serde_json::{Value, json};

use super::made::Made;
use crate::machines::link::{self, Link, plain};
use crate::machines::store::Machine;
use crate::machines::vault_copy::Copy;

/// What is on the machine and nowhere else for all Mesa knows.
pub fn lost(machine: &Machine, made: &Made) -> (Value, String) {
    let name = &machine.name;
    let mut text = format!(
        "This deletes {name} and its disk at {}, with everything on it. It then costs nothing more.",
        made.cloud().words().short
    );
    text.push_str(&made.cloud().takes(made));
    if made.at.is_some() {
        // Nobody worked on it yet.
        return (asks(name, &text), text);
    }
    let there = Link::open(machine).ok().and_then(|mut link| {
        let mut ask = |args: &[&str]| -> Option<Vec<Value>> {
            let reply = link.ask(args, String::new).ok()??;
            match link::read(&reply) {
                Ok(said) => Some(said.as_array()?.clone()),
                // One without a profile yet has nothing.
                Err(failure) => (failure.details?["code"] == "not_found").then(Vec::new),
            }
        };
        Some((ask(&["projects"])?, ask(&["sessions"])?))
    });
    let copied = Copy::read(name).is_some_and(|copy| copy.at.is_some() && !copy.stopped());
    let notes = if copied {
        "Its notes are in the copy on this Mac, as they were when it was last in step."
    } else {
        "Its notes are lost too: this Mac has no copy of them."
    };
    match there {
        None => text.push_str(" Mesa could not look at what is on it: work there that you did not bring back is lost."),
        Some((projects, sessions)) => {
            let names = projects.iter().filter_map(|project| project["name"].as_str());
            let names: Vec<String> = names.map(plain).collect();
            if !names.is_empty() {
                text.push_str(&format!(
                    " Lost, unless you pushed or brought it back: work in {}.",
                    names.join(", ")
                ));
            }
            text.push_str(&format!(" Sessions there: {}.", sessions.len()));
        }
    }
    text.push_str(&format!(" {notes}"));
    (asks(name, &text), text)
}

fn asks(name: &str, text: &str) -> Value {
    json!({"name": name, "state": "asks", "message": text})
}
