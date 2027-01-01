//! Where a bot can be asked now and by whom, as `mesa bots show` says it.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::bots::asks::seen::Keys;
use crate::bots::asks::settings::{self, PLACES, askers_in, is_on, name_of};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// Sources of imports with nothing on them that asks, and why.
const NO_ASKS: &[(&str, &str, &str)] = &[
    (
        "notion",
        "Notion",
        "Notion has no comments Mesa can read, so nobody can ask from it.",
    ),
    (
        "confluence",
        "Confluence",
        "Mesa reads only the pages of Confluence, so nobody can ask from it.",
    ),
];
const READY: &str = "ready";

/// What the bot's project uses: its tracker, the providers of the views it follows, where its imports
/// are from, and its forge.
struct Uses {
    tracker: Option<String>,
    /// Whether any of its tracker's views is read.
    views: bool,
    sources: Vec<String>,
    forge: Option<&'static str>,
}

impl Uses {
    fn has(&self, source: &str) -> bool {
        self.sources.iter().any(|s| s == source)
    }
}

fn uses(call: &Call, project: &str) -> Result<Uses, Failure> {
    let tickets = crate::tickets::views::loaded(call)?;
    let (tracker, read) = crate::tickets::views::read_views(&tickets, project);
    let mut sources: Vec<String> = tracker.iter().cloned().collect();
    let views = crate::tickets::views::followed(&tickets, project);
    let followed = views.iter().filter_map(|v| v["provider"].as_str());
    let config = crate::profile::config::opened(call)?;
    let imports = config["vault"]
        .as_str()
        .and_then(|vault| crate::sources::imports::snapshots::rows(vault, project))
        .unwrap_or_default();
    let imported = imports.iter().filter_map(|r| r["source"].as_str());
    for source in followed.chain(imported) {
        if !sources.iter().any(|s| s == source) {
            sources.push(source.to_owned());
        }
    }
    let registry = crate::projects::registry::registry(Path::new(
        &crate::profile::context::path_of(call, "registry"),
    ))
    .unwrap_or_default();
    let path = registry.iter().find(|e| e["name"] == project);
    let forge =
        path.and_then(|e| crate::automations::triggers::forges::forge_of(e["path"].as_str()));
    Ok(Uses {
        tracker,
        views: !read.is_empty(),
        sources,
        forge: forge.map(|(provider, _)| provider),
    })
}

/// How the tickets of `place` stand for `project`: ready, or why not and what connects it.
fn tickets(call: &Call, place: &str, project: &str, uses: &Uses) -> Value {
    let source = crate::tickets::service::source_of(place);
    let name = name_of(place);
    let profile = crate::profile::context::current(call);
    let status = match crate::sources::connection::read(&profile, source) {
        Some(Ok(Some(connection))) => connection["status"].as_str().map(str::to_owned),
        Some(Ok(None)) => Some("not-connected".into()),
        _ => None,
    };
    match status.as_deref() {
        Some("connected") => {}
        Some("needs-reconnect") => {
            return json!({"state": "needs-reconnect", "reason": format!("{name} needs a reconnect"), "connect": source});
        }
        Some(_) => {
            return json!({"state": "not-connected", "reason": format!("{name} is not connected"), "connect": source});
        }
        None => {
            return json!({"state": "unavailable", "reason": crate::shared::keychain::said("The Keychain does not answer")});
        }
    }
    if uses.tracker.as_deref() != Some(place) || !uses.views {
        let reason = format!("{project} follows no {name} view, so its tickets are not looked at");
        return json!({"state": "not-followed", "reason": reason});
    }
    json!({"state": READY})
}

/// How the pull requests on `place` stand: its CLI as `mesa prs setup` finds it.
fn pull_requests(place: &str) -> Value {
    let (cli, _, install, sign_in) = crate::prs::reach::provider::cli_of(place);
    let state = crate::prs::reach::provider::probe(place);
    match state["state"].as_str() {
        Some("ready") => json!({"state": READY}),
        Some("missing") => {
            json!({"state": "not-installed", "reason": format!("{cli} is not installed"), "next": install})
        }
        Some("unauthenticated") => {
            json!({"state": "not-connected", "reason": format!("{cli} is not signed in"), "next": sign_in})
        }
        _ => {
            json!({"state": "unavailable", "reason": format!("{cli} does not answer"), "next": format!("{cli} --version")})
        }
    }
}

/// What a place the project does not use needs first, so a person sees every place there is.
fn unused(call: &Call, place: &str, project: &str, uses: &Uses) -> (&'static str, Value) {
    if place != "bitbucket" {
        return ("tickets", tickets(call, place, project, uses));
    }
    let reason = format!("{project} has no remote on {}", name_of(place));
    (
        "pull-requests",
        json!({"state": "unavailable", "reason": reason}),
    )
}

/// What of `project` asks `bot`: a row for each place it uses, and one for each of the others.
fn places(
    call: &Call,
    bot: &Value,
    project: &str,
    ledger: &Map<String, Value>,
) -> Result<(Vec<Value>, Vec<Value>), Failure> {
    let uses = uses(call, project)?;
    let (mut places, mut others) = (Vec::new(), Vec::new());
    for (place, name) in PLACES {
        let from_tickets = uses.has(place);
        let from_forge = uses.forge == Some(*place);
        let mut parts = Vec::new();
        if from_tickets {
            parts.push(("tickets", tickets(call, place, project, &uses)));
        }
        if from_forge {
            parts.push(("pull-requests", pull_requests(place)));
        }
        let used = !parts.is_empty();
        if !used {
            parts.push(unused(call, place, project, &uses));
        }
        let ready = |p: &(&str, Value)| p.1["state"] == READY;
        let mut row = json!({"place": place, "name": name, "on": is_on(bot, place),
            "asks": parts.iter().filter(|p| ready(p)).map(|p| p.0).collect::<Vec<_>>()});
        let gap = parts.iter().find(|p| !ready(p)).map(|p| p.1.clone());
        if parts.iter().any(ready) {
            row["state"] = json!(READY);
            // One of the two is enough to ask on; what the other needs is still said.
            if let Some(gap) = gap {
                row["gap"] = gap;
            }
        } else if let Some(Value::Object(gap)) = gap {
            row.as_object_mut()
                .into_iter()
                .for_each(|row| row.extend(gap.clone()));
        }
        row["askers"] = json!(askers_in(bot, place));
        if *place == "clickup" {
            row["note"] = json!(format!(
                "ClickUp does not say who tags a task, so a tag asks only with {} among who can ask.",
                settings::TAGS
            ));
        }
        // Of one ticket, or of the whole place: its views or its pull requests did not read.
        let problem = Keys::of(bot, place, Some(project)).problem();
        let whole = ["trackers", "forges"].into_iter().find_map(|read| {
            let state = ledger.get(read)?.get(project)?;
            let failed = state["provider"] == *place && state["state"] == "unavailable";
            state.get("reason").filter(|_| failed)
        });
        if let Some(problem) = whole.or(ledger["observations"].get(&problem)) {
            row["problem"] = problem.clone();
        }
        if used {
            places.push(row);
        } else {
            others.push(row);
        }
    }
    for (source, name, reason) in NO_ASKS {
        if uses.has(source) {
            others.push(
                json!({"place": source, "name": name, "on": false, "asks": [],
                "state": "cannot", "reason": reason, "askers": []}),
            );
        }
    }
    Ok((places, others))
}

/// The `asks` of `bot`: the words that ask it, who may, and every place, those its project uses first.
pub(crate) fn block(call: &Call, bot: &Value) -> Result<Value, Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let askers = bot.get("askers").cloned().unwrap_or(json!([]));
    let mut block = json!({"on": is_on(bot, "all"), "label": format!("bot:{name}"),
        "mention": format!("@mesa {name}"), "askers": askers, "places": []});
    let Some(project) = bot["project"].as_str() else {
        block["reason"] = json!(format!(
            "{name} has no project, so it is asked only in its chat"
        ));
        return Ok(block);
    };
    let file = crate::profile::context::path_of(call, "automationState");
    let ledger = crate::automations::scheduler::ledger(Path::new(&file))?;
    if ledger["installed"] != true {
        let reason =
            "The scheduler looks for asks, and it is not installed: mesa automations install";
        block["reason"] = json!(reason);
    }
    let (mut places, others) = self::places(call, bot, project, &ledger)?;
    places.extend(others);
    block["places"] = json!(places);
    let others = crate::bots::projects::others(bot);
    if !others.is_empty() {
        let used = |project: &&str| {
            let (used, _) = self::places(call, bot, project, &ledger)?;
            Ok(json!({"project": project, "places": used}))
        };
        block["others"] = json!(
            others
                .iter()
                .map(used)
                .collect::<Result<Vec<_>, Failure>>()?
        );
    }
    Ok(block)
}
