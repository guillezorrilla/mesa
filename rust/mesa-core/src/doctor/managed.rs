//! `mesa doctor`'s `managed` check: whether this Mac has a Managed config (ADR-0042), what is wrong with
//! it, and the Project overrides it stands above.

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::profile::managed::{self, Managed, overrides};

/// The check, and whether what it found keeps Mesa from working as the company set it: a file that
/// cannot be used, or one delivered where Mesa does not read it.
pub(super) fn check(call: &Call) -> (Value, bool) {
    let row = |ok: bool, state: &str, hint: &str| json!({"name": "managed", "ok": ok, "state": state, "hint": hint});
    match managed::current() {
        Err(broken) => (row(false, "invalid", &broken.message), true),
        Ok(None) if managed::user_channel() => {
            let hint = "delivered to the user channel; deliver it to the device channel";
            (row(false, "absent", hint), true)
        }
        Ok(None) => (row(true, "absent", ""), false),
        Ok(Some(managed)) => {
            let over = overridden(call, &managed);
            let warned = warnings(call, &managed);
            let above = over.iter().map(|o| {
                let text = |key: &str| o[key].as_str().unwrap_or_default().to_owned();
                format!("{}'s {} is not applied", text("project"), text("key"))
            });
            let live = unallowed(call);
            let running = live.iter().map(|s| {
                let text = |key: &str| s[key].as_str().unwrap_or_default();
                format!("session {} goes on: {}", text("session"), text("why"))
            });
            let decides = managed.sets("sharing") || managed.sets("broker");
            let shares = match decides {
                true => crate::sessions::share::company::refused(call),
                false => Vec::new(),
            };
            let kept = shares.iter().map(|s| {
                let text = |key: &str| s[key].as_str().unwrap_or_default();
                format!("the share {} is still there: {}", text("id"), text("why"))
            });
            let all = warned.iter().cloned().chain(above).chain(running);
            let hint: Vec<String> = all.chain(kept).collect();
            let mut row = row(warned.is_empty(), "active", &hint.join("; "));
            row["keys"] = json!(managed.count());
            row["overrides"] = json!(over);
            row["sessions"] = json!(live);
            row["shares"] = json!(shares);
            (row, false)
        }
    }
}

/// Each registered project's overrides that do not apply.
fn overridden(call: &Call, managed: &Managed) -> Vec<Value> {
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry(Path::new(&registry)).unwrap_or_default();
    let mut found = Vec::new();
    for entry in registry {
        let file = Path::new(entry["path"].as_str().unwrap_or_default()).join("mesa.yaml");
        // One that does not read applies nothing, and says so where it is used.
        let Ok(project) = crate::projects::registry::own(&file, true) else {
            continue;
        };
        for key in overrides::of(managed, &project) {
            found.push(json!({"project": entry["name"], "key": key}));
        }
    }
    found
}

/// The sessions that go on though their agent could not be started now.
fn unallowed(call: &Call) -> Vec<Value> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let records = crate::sessions::record::store::readable(Path::new(&dir)).unwrap_or_default();
    let live = records
        .iter()
        .filter(|r| !crate::sessions::start::open::is_over(r));
    let refused = live.filter_map(|r| {
        let refused = managed::agents::session(r).err()?;
        Some(json!({"session": r.get("id"), "agent": r.get("agent"), "why": refused.message}))
    });
    refused.collect()
}

/// What holds but does not do what the administrator meant.
fn warnings(call: &Call, managed: &Managed) -> Vec<String> {
    let mut said = Vec::new();
    // A variable the device management did not fill in.
    let person = managed.only("org.person").as_str().unwrap_or_default();
    if person.starts_with('$') || person.contains("{{") {
        said.push("org.person was not filled in, so it names no person".to_owned());
    }
    // Keys whose form is known here and which nothing reads yet: a company must not believe otherwise.
    for (key, what) in [
        ("signIn.required", "company sign-in is not asked for"),
        ("audit.sink", "no records are sent"),
    ] {
        if managed.sets(key) {
            said.push(format!("{key} is not acted on by this version: {what}"));
        }
    }
    if managed.sets("sharing.audience") {
        let what =
            "this version makes no share at all, as it cannot seal one for the company alone";
        said.push(format!("sharing.audience: {what}"));
    }
    if let Some(profiles) = managed.only("audit.profiles").as_array() {
        let root = crate::profile::context::path_of(call, "root");
        let all = Path::new(&root).parent().unwrap_or(Path::new("/"));
        let here = |name: &str| all.join(name).join("config.yaml").exists();
        let names: Vec<&str> = profiles.iter().filter_map(Value::as_str).collect();
        if !names.iter().any(|name| here(name)) {
            let names = names.join(", ");
            said.push(format!(
                "the audit sink is for the profile {names}, and this Mac has none"
            ));
        }
    }
    said
}
