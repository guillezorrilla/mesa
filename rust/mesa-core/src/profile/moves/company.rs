//! What a move means for the company whose managed config is on this Mac, and what the person signs in to
//! again: said before anything is copied.

use serde_json::{Value, json};

use super::item::Unit;
use super::side::Side;
use super::sort::Project;
use crate::cli::output::Failure;
use crate::profile::managed::{self, Managed, agents, overrides, rules};

/// `{sends, refused, locked}`: where the target's records go, which units would not run, and which
/// settings of a project the company stands above.
pub(super) fn said(to: &Side, projects: &[Project], goes: &[Unit]) -> Result<Value, Failure> {
    let sends = crate::audit::sending::sink::collects(&to.call)?;
    let Some(managed) = managed::current()? else {
        return Ok(json!({"sends": sends, "refused": [], "locked": []}));
    };
    let mut locked = Vec::new();
    let mut refused = Vec::new();
    for project in projects {
        let file = std::path::Path::new(&project.path).join("mesa.yaml");
        let Ok(own) = crate::projects::registry::own(&file, true) else {
            continue;
        };
        let keys = overrides::of(&managed, &own);
        if !keys.is_empty() {
            locked.push(json!({"project": project.name, "keys": keys}));
        }
        if let Some(why) = own["agent"].as_str().and_then(|a| forbidden(&managed, a)) {
            refused.push(json!({"key": format!("project:{}", project.name), "why": why}));
        }
    }
    for unit in goes
        .iter()
        .filter(|u| ["bot", "automation"].contains(&u.kind))
    {
        let next = unit.items[0].next.as_deref().unwrap_or_default();
        let own: Value = serde_json::from_slice(next).unwrap_or_default();
        let agent = own["agent"].as_str().unwrap_or_default();
        let mode = own["permissionMode"].as_str();
        let why = if unit.kind == "bot" && rules::off("bots.enabled") {
            Some("your company turned bots off (bots.enabled)".to_owned())
        } else {
            forbidden(&managed, agent).or_else(|| {
                let key = agents::over(&managed, agent, mode?)?;
                Some(format!(
                    "your company does not allow its permission mode ({key})"
                ))
            })
        };
        if let Some(why) = why {
            refused.push(json!({"key": unit.key(), "why": why}));
        }
    }
    Ok(json!({"sends": sends, "refused": refused, "locked": locked}))
}

fn forbidden(managed: &Managed, agent: &str) -> Option<String> {
    let label = crate::agents::command::label(agent);
    let off = !agent.is_empty() && !agents::allowed(managed, agent);
    off.then(|| format!("your company does not allow {label} (agents.allowed)"))
}

/// What `from` is signed in to and `to` is not. No key is copied.
pub(super) fn connect(from: &Side, to: &Side) -> Result<Vec<String>, Failure> {
    let signed_in =
        |name: &str| crate::profile::profiles::signed_in(name).map_err(Failure::internal);
    let there = signed_in(&to.name)?;
    let mut here = signed_in(&from.name)?;
    here.retain(|name| !there.contains(name));
    Ok(here)
}
