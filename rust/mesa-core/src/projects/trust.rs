//! `mesa projects trust` (projects/trust.ts, `trustProject` in projects/projects.ts): approval of
//! the exact setup, teardown and check a project's mesa.yaml names, by their fingerprints, kept in
//! the profile's registry with a guardrail receipt.

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

/// `TRUSTED_SCRIPTS`.
const SCRIPTS: [&str; 3] = ["setup", "teardown", "check"];

/// trust.ts `APPROVAL_FROM_SESSION`.
const FROM_SESSION: &str = "worktree scripts and checks can only be approved from the Mesa app or a terminal outside a Mesa session";

/// `scriptArgv`: a worktree script's own argv, the check as the shell line it runs in.
pub fn argv(project: &Value, script: &str) -> Option<Vec<String>> {
    let words = |v: &Value| -> Option<Vec<String>> {
        v.as_array()?
            .iter()
            .map(|w| w.as_str().map(str::to_owned))
            .collect()
    };
    if script == "check" {
        let check = project["check"].as_str().filter(|c| !c.is_empty())?;
        return Some(vec!["/bin/sh".into(), "-c".into(), check.into()]);
    }
    words(&project["worktrees"][script])
}

/// `scriptFingerprint`: the sha256 of the argv as JSON.
pub fn fingerprint(argv: &[String]) -> String {
    let text = serde_json::to_string(argv).unwrap_or_default();
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `unapprovedScripts`: each script with an argv whose fingerprint the entry has not approved.
fn pending(project: &Value, entry: &Value) -> Vec<(&'static str, Vec<String>, String)> {
    SCRIPTS
        .iter()
        .filter_map(|script| {
            let argv = argv(project, script).filter(|a| !a.is_empty())?;
            let print = fingerprint(&argv);
            (entry["approved"][*script] != print.as_str()).then_some((*script, argv, print))
        })
        .collect()
}

/// `approveScripts` of one script: its fingerprint approved in the project's registry entry, or
/// any approval dropped when `argv` runs nothing (or is not given); `approved` then goes last,
/// or goes when empty. A project the registry does not hold is left as it is.
pub fn approve(
    call: &Call,
    name: &str,
    script: &str,
    argv: Option<Vec<String>>,
) -> Result<(), crate::cli::output::Failure> {
    let registry = crate::profile::context::path_of(call, "registry");
    crate::projects::registry::change_registry(Path::new(&registry), |entries| {
        for entry in entries.iter_mut().filter(|e| e["name"] == name) {
            let mut approved = entry["approved"].as_object().cloned().unwrap_or_default();
            match argv.as_ref().filter(|a| !a.is_empty()) {
                Some(argv) => approved.insert(script.to_owned(), json!(fingerprint(argv))),
                None => approved.shift_remove(script),
            };
            // RegistrySchema keeps each entry an object.
            if let Some(map) = entry.as_object_mut() {
                map.shift_remove("approved");
                if !approved.is_empty() {
                    map.insert("approved".into(), Value::Object(approved));
                }
            }
        }
        Ok::<(), crate::cli::output::Failure>(())
    })?
}

/// `describePending`.
fn describe(pending: &[(&str, Vec<String>, String)]) -> String {
    let each = pending.iter().map(|(script, argv, print)| {
        format!(
            "{script} {} ({print})",
            serde_json::to_string(argv).unwrap_or_default()
        )
    });
    each.collect::<Vec<_>>().join(", ")
}

/// `trustCommand`.
fn command(name: &str, pending: &[(&str, Vec<String>, String)]) -> String {
    let expects: Vec<String> = pending
        .iter()
        .map(|p| format!("--expect {}", p.2))
        .collect();
    format!("mesa projects trust {name} {}", expects.join(" "))
}

/// The scripts as the receipt and `--json` show them: `{setup?: argv, teardown?: argv, check?: argv}`.
fn scripts_of(pending: &[(&str, Vec<String>, String)]) -> Map<String, Value> {
    pending
        .iter()
        .map(|(s, argv, _)| ((*s).to_owned(), json!(argv)))
        .collect()
}

/// script-hint.ts `oneStringHint`: why an argv whose program is a whole command line fails.
pub fn one_string_hint(argv: &[&str]) -> Option<String> {
    let program = crate::shared::formats::schema::js_trim(argv.first()?);
    if !program
        .chars()
        .any(crate::shared::formats::schema::is_js_space)
    {
        return None;
    }
    let mut split: Vec<&str> = program
        .split(crate::shared::formats::schema::is_js_space)
        .filter(|w| !w.is_empty())
        .collect();
    split.extend(&argv[1..]);
    let quoted = serde_json::to_string(program).ok()?;
    Some(format!(
        "the list is argv, run without a shell, so {quoted} is one program name; write it as [{}]",
        split.join(", ")
    ))
}

/// settings.ts `worktreeScript`'s refusal: the project's own `script` this profile has not
/// approved, as `needsApproval` words it; `None` when it is approved or runs nothing.
pub fn unapproved(
    project: &Value,
    entry: &Value,
    script: &str,
) -> Option<crate::cli::output::Failure> {
    let name = entry["name"].as_str()?;
    let waiting: Vec<_> = pending(project, entry)
        .into_iter()
        .filter(|p| p.0 == script)
        .collect();
    if waiting.is_empty() {
        return None;
    }
    let message = format!(
        "{name}'s mesa.yaml runs {}, which this profile has not approved: review it, then run {}",
        describe(&waiting),
        command(name, &waiting)
    );
    let details = json!({"project": name, "scripts": pending_data(&waiting)});
    Some(crate::cli::output::Failure::new("needs_approval", message).with(details))
}

/// script-hint.ts `scriptHints`: a setup or teardown whose program is a whole command line.
pub fn hints(scripts: &Map<String, Value>) -> Option<String> {
    let found: Vec<String> = ["setup", "teardown"]
        .iter()
        .filter_map(|kind| {
            let argv: Vec<&str> = scripts
                .get(*kind)?
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .collect();
            Some(format!("worktrees.{kind}: {}", one_string_hint(&argv)?))
        })
        .collect();
    (!found.is_empty()).then(|| found.join("; "))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let name = call.arg("project");
    let mut expected: Vec<String> = call
        .values
        .values("expect")
        .into_iter()
        .map(str::to_owned)
        .collect();
    if let Err(code) = crate::profile::config::loaded(call) {
        return Some(code);
    }
    // trustProject: a person approves, never an agent inside a Mesa window.
    let in_window = crate::profile::context::window_id().is_some();
    if in_window && !expected.is_empty() {
        return Some(usage_error(json, FROM_SESSION));
    }
    if let Err(code) = crate::projects::registry::registered(call, name) {
        return Some(code);
    }
    let registry_file = crate::profile::context::path_of(call, "registry");
    let registry = match crate::receipts::record_scope::registry(call) {
        Ok(registry) => registry,
        Err(failure) => return Some(failure.answer(json)),
    };
    // registered has found it.
    let entry = registry
        .into_iter()
        .find(|e| e["name"] == name)
        .unwrap_or_default();
    let dir = entry["path"].as_str().unwrap_or_default().to_owned();
    // readProjectFile: a missing mesa.yaml is its not_found.
    let read = || crate::projects::registry::project_full(&dir).map_err(|f| f.answer(json));
    if expected.is_empty() {
        let project = match read() {
            Ok(project) => project,
            Err(code) => return Some(code),
        };
        let waiting = pending(&project, &entry);
        if waiting.is_empty() {
            let text =
                format!("{name}'s mesa.yaml has no setup, teardown or check waiting for approval");
            return Some(say_data(json, &json!({"project": name}), &text));
        }
        let described = describe(&waiting);
        // Only a terminal has a person to ask (mesa.ts), and never with --json (cli.ts).
        if json || !std::io::stdin().is_terminal() {
            let message = format!(
                "review {name}'s {described}, then run {}, or run mesa projects trust {name} in a terminal to confirm",
                command(name, &waiting)
            );
            return Some(usage_error(json, &message));
        }
        let question = format!(
            "{name}'s mesa.yaml runs {described} on this machine, a setup or teardown without a shell. Approve?"
        );
        if !crate::decisions::guardrail::gate::confirm(&question) {
            return Some(usage_error(json, "nothing was approved"));
        }
        expected = waiting.into_iter().map(|p| p.2).collect();
    }
    if in_window {
        return Some(usage_error(json, FROM_SESSION));
    }
    crate::receipts::write::ready(call)?;
    let changed = crate::projects::registry::change_registry(
        Path::new(&registry_file),
        |entries| {
            let Some(entry) = entries.iter_mut().find(|e| e["name"] == name) else {
                let message = format!("no project named {name}; see mesa projects");
                return Err(fail(json, "not_found", &message));
            };
            let project = read()?;
            let chosen: Vec<(&str, Vec<String>, String)> = SCRIPTS
                .iter()
                .filter_map(|s| {
                    argv(&project, s)
                        .filter(|a| !a.is_empty())
                        .map(|argv| (*s, fingerprint(&argv), argv))
                })
                .filter(|(_, print, _)| expected.contains(print))
                .map(|(s, print, argv)| (s, argv, print))
                .collect();
            if !expected.iter().all(|e| chosen.iter().any(|c| &c.2 == e)) {
                let waiting = pending(&project, entry);
                let described = describe(&waiting);
                let now = if described.is_empty() {
                    "nothing that waits for approval".to_owned()
                } else {
                    described
                };
                let message = format!(
                    "{name}'s mesa.yaml changed since its scripts were reviewed; nothing was approved. It now runs {now}"
                );
                let data = json!({"project": name, "scripts": pending_data(&waiting)});
                let failure = crate::cli::output::Failure::new("usage", message).with(data);
                return Err(failure.answer(json));
            }
            // approveScripts: each approved fingerprint set, after those already there.
            let mut approved = entry["approved"].as_object().cloned().unwrap_or_default();
            for (script, _, print) in &chosen {
                approved.insert((*script).to_owned(), json!(print));
            }
            if let Some(map) = entry.as_object_mut() {
                map.shift_remove("approved");
                map.insert("approved".into(), Value::Object(approved));
            }
            Ok(scripts_of(&chosen))
        },
    );
    let scripts = match changed {
        Ok(Ok(scripts)) => scripts,
        Ok(Err(code)) => return Some(code),
        Err(failure) => return Some(failure.answer(json)),
    };
    let mut outputs = Map::new();
    outputs.insert("override".into(), json!("trusted"));
    outputs.extend(scripts.clone());
    let outputs = Value::Object(outputs);
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "guardrail",
        summary: format!("Approved scripts in {name}"),
        project: Some(name.to_owned()),
        inputs: json!({"name": name, "expected": expected}),
        outputs,
        ..Default::default()
    };
    let (receipt, warning) = crate::receipts::write::record(call, action)?;
    // joinWarnings: the action's own hint first, then the receipt's.
    let warning = [hints(&scripts), warning]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("; ");
    let approved: Vec<String> = scripts
        .iter()
        .map(|(s, argv)| format!("{s} {}", serde_json::to_string(argv).unwrap_or_default()))
        .collect();
    let text = format!("approved {} for {name}", approved.join(" and "));
    let mut data = Map::new();
    data.insert("project".into(), json!(name));
    data.extend(scripts);
    Some(crate::receipts::write::recorded(
        json,
        Value::Object(data),
        &text,
        (receipt, (!warning.is_empty()).then_some(warning)),
    ))
}

/// `PendingScripts` as needs_approval's details hold it: `{script: {argv, fingerprint}}`.
fn pending_data(pending: &[(&str, Vec<String>, String)]) -> Value {
    let map: Map<String, Value> = pending
        .iter()
        .map(|(s, argv, print)| ((*s).to_owned(), json!({"argv": argv, "fingerprint": print})))
        .collect();
    Value::Object(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprints_and_hints_as_core_words_them() {
        let argv = vec!["pnpm".to_owned(), "install".to_owned()];
        // sha256 of ["pnpm","install"]
        assert_eq!(fingerprint(&argv).len(), 64);
        let scripts: Map<String, Value> = [("setup".to_owned(), json!(["pnpm  install", "-x"]))]
            .into_iter()
            .collect();
        assert_eq!(
            hints(&scripts).as_deref(),
            Some(
                "worktrees.setup: the list is argv, run without a shell, so \"pnpm  install\" is one program name; write it as [pnpm, install, -x]"
            )
        );
        assert!(
            hints(
                &json!({"setup": argv})
                    .as_object()
                    .cloned()
                    .unwrap_or_default()
            )
            .is_none()
        );
    }
}
