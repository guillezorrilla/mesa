//! The refusals core gives from inside a state file's lock when the thing named is not there: an
//! automation run, a queued phone message. With no file there is nothing to find;
//! a file that is there, or a lock someone holds, goes to the original.

use std::path::Path;
use std::process::ExitCode;

use crate::dispatch::Call;
use crate::output::{fail, usage_error};
use crate::state::{Change, change_json};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    match call.name.as_str() {
        "automations approve" | "automations cancel" => {
            let file = crate::profile::path(call, "automationState")?;
            let file = Path::new(&file);
            let root = file.parent()?;
            if !root.exists() {
                // changeYaml makes no folder: the lock's temp file cannot be created.
                let temp = crate::state::lock_temp(file)?;
                let message = format!(
                    "ENOENT: no such file or directory, open '{}'",
                    temp.to_str()?
                );
                return Some(fail(json, "internal", &message));
            }
            let id = call.one("id")?;
            // With no file the state is its default: not installed, no runs.
            let answer = crate::state::locked(file, || !file.exists())?;
            if !answer {
                return None;
            }
            Some(if call.name == "automations approve" {
                usage_error(json, "scheduler is not installed")
            } else {
                fail(json, "not_found", &format!("no automation run {id}"))
            })
        }
        // automationRules' update: the profile, then the rules file under its lock.
        "automations remove" | "automations enable" | "automations disable" => {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let name = call.one("name")?;
            let file = crate::profile::path(call, "automations")?;
            let file = Path::new(&file);
            if !crate::state::locked(file, || !file.exists())? {
                return None;
            }
            Some(fail(json, "not_found", &format!("no automation {name}")))
        }
        "queue remove" => {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let id = call.one("id")?;
            let root = crate::profile::path(call, "root")?;
            let file = Path::new(&root).join("phone-queue.json");
            let none = change_json::<(), ()>(&file, |current| match current {
                None => Change::Fail(()),
                Some(_) => Change::Original,
            })?;
            none.err()?;
            let message = format!(
                "queued message {id} is no longer queued: the listener typed it, or it was removed"
            );
            Some(fail(json, "not_found", &message))
        }
        _ => None,
    }
}
