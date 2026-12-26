//! What the Managed config forbids, asked by the owner of each act at the moment of it, so a hook, a
//! launchd job and a process that lives long meet the same answer a command does. An act a rule
//! forbids is `managed_blocked`; while the file is broken every one of them is `managed_invalid`.

use serde_json::json;

use super::{Managed, current};
use crate::cli::output::Failure;

/// The code of an act the company's rules forbid.
pub(crate) const BLOCKED: &str = "managed_blocked";

/// Refuses an act the company's rules forbid, said as `what` with the `key` that forbids it. Every
/// `managed_blocked` there is comes from here, so a record of refusals is kept from here; what the
/// file itself became is known to `super::current`.
pub fn blocked(key: &str, what: &str) -> Failure {
    let message = format!("{what} by your company");
    super::receipt::note(key, &message);
    Failure::new(BLOCKED, message).with(json!({"key": key}))
}

/// Refuses an act that `key` governs: turned off by the company, or the managed config is broken.
pub fn on(key: &str) -> Result<(), Failure> {
    match current()? {
        Some(managed) if turned_off(&managed, key) => {
            let (name, verb) = named(key).unwrap_or((key, "is"));
            Err(blocked(key, &format!("{name} {verb} turned off")))
        }
        _ => Ok(()),
    }
}

/// Whether `key` lets nothing happen now, for one that only looks: `on` is for an act asked for.
pub fn off(key: &str) -> bool {
    current().map_or(true, |managed| managed.is_some_and(|m| turned_off(&m, key)))
}

/// Why a process that lives long is to end: `refused` by a rule. None while the file is broken, as it
/// may be mended, and what the process sends is stopped meanwhile.
pub fn ends(refused: Result<(), Failure>) -> Option<Failure> {
    refused.err().filter(|why| why.code == BLOCKED)
}

/// A switch only the managed file has, or one of the profile's that it sets.
fn turned_off(managed: &Managed, key: &str) -> bool {
    debug_assert!(super::keys::known(key), "{key} is no managed key");
    let set = managed.profile(key).unwrap_or(managed.only(key));
    *set == false || *set == "off"
}

/// What `managed` turns off, by the names people know it by.
pub(crate) fn turned_off_in(managed: &Managed) -> Vec<&str> {
    let off = managed.each().map(|(key, _)| key);
    let off = off.filter(|key| turned_off(managed, key));
    off.filter_map(named).map(|(name, _)| name).collect()
}

/// What a switch governs, and its verb.
fn named(key: &str) -> Option<(&'static str, &'static str)> {
    Some(match key {
        "bots.enabled" => ("Bots", "are"),
        "decisions.models" => ("Decision models", "are"),
        "feedback" => ("Feedback", "is"),
        "forges.enabled" => ("Mesa's use of gh and twg", "is"),
        "headless.enabled" => ("Starting an agent by itself", "is"),
        "installs" => ("The anonymous install count", "is"),
        "library.enabled" => ("The company library", "is"),
        "logs.cloud" => ("Cloud Logs", "is"),
        "phone.pairing" => ("The phone", "is"),
        "sessions.autoName" => ("Naming sessions automatically", "is"),
        "sharing.enabled" => ("Sharing", "is"),
        "slack.enabled" => ("Slack", "is"),
        "tools.install" => ("Installing tools", "is"),
        "update.check" => ("Checking for updates", "is"),
        "usage.limits.antigravity" => ("Reading Antigravity's limits", "is"),
        "usage.polling.claude" => ("Reading Claude's limits", "is"),
        "usage.polling.codex" => ("Reading Codex's account", "is"),
        _ => return None,
    })
}

/// Refuses `source`, a source by its id or `web` for a page, that is not one the company allows.
pub fn source(source: &str) -> Result<(), Failure> {
    let key = "sources.allowed";
    let Some(managed) = current()? else {
        return Ok(());
    };
    let allowed = managed.only(key).as_array();
    match allowed.is_some_and(|names| !names.iter().any(|name| name == source)) {
        true if source == super::keys::WEB => {
            Err(blocked(key, "Reading a web page is not allowed"))
        }
        true => {
            let label = crate::sources::connection::label(source);
            Err(blocked(key, &format!("{label} is not allowed")))
        }
        false => Ok(()),
    }
}

/// Refuses `url`, at a Broker, when the company has another.
pub fn broker(url: &str) -> Result<(), Failure> {
    let key = "broker.url";
    let Some(managed) = current()? else {
        return Ok(());
    };
    let Some(theirs) = managed.only(key).as_str() else {
        return Ok(());
    };
    // Its socket has another scheme.
    let place = |url: &str| {
        let url = url.split_once("://").map_or(url, |(_, rest)| rest);
        url.split('/').next().unwrap_or_default().to_owned()
    };
    match place(url) == place(theirs) {
        true => Ok(()),
        false => Err(blocked(
            key,
            &format!("The broker {} is not allowed", place(url)),
        )),
    }
}

/// Refuses a `program` that would send something off this Mac: one whose use is turned off, and any
/// while the managed config is broken.
pub fn program(program: &str, args: &[&str]) -> Result<(), Failure> {
    let name = program.rsplit('/').next().unwrap_or(program);
    match name {
        // A version is asked of the tool alone.
        "gh" | "twg" | "gcloud" | "brew" if args == ["--version"] => Ok(()),
        "gh" | "twg" => on("forges.enabled"),
        "gcloud" => on("logs.cloud"),
        "brew" => on("tools.install"),
        "git" => {
            let verbs = ["fetch", "pull", "push", "clone", "ls-remote"];
            match args.iter().any(|word| verbs.contains(word)) {
                true => current().map(drop),
                false => Ok(()),
            }
        }
        _ => Ok(()),
    }
}
