//! sources/import-service.ts and item-session.ts over a project's imported items: `mesa import
//! list`, `import status` and `import goal`, and the goal `mesa open --from` starts with for an
//! item, imported first with `--no-notes` when it is not yet (sources/imports/refresh.rs `tracked`).

pub mod notes;
pub mod pending_notes;
pub mod progress;
pub mod refresh;
pub mod snapshots;

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::sources::fetch::Sources;
use crate::sources::items::links::ItemRef;
use crate::tickets::service::or_code;
use crate::tickets::start::{Brief, MAX_GOAL_CONDITION, TICKET_STARTS};

/// `PROVIDER_IDS`.
const PROVIDER_IDS: [&str; 4] = ["jira", "github", "clickup", "linear"];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // --project is required: the prelude has refused a call without it.
    let project = call.values.value("project").unwrap_or_default();
    match call.name.as_str() {
        "import list" => {
            let rows = or_code!(listed(call, project));
            let cells: Vec<Vec<&str>> = rows
                .iter()
                .map(|r| {
                    let f = |k: &str| r[k].as_str().unwrap_or("-");
                    vec![
                        f("source"),
                        r["selector"].as_str().unwrap_or_else(|| f("id")),
                        f("title"),
                        f("fetched"),
                        f("note"),
                    ]
                })
                .collect();
            let text = crate::cli::columns::columns(&cells).join("\n");
            Some(say_data(json, &json!({"items": rows}), &text))
        }
        "import status" => {
            or_code!(Some(crate::projects::registry::open_project(call, project)));
            let dir = crate::profile::context::path_of(call, "importProgress");
            let progress = crate::sources::imports::progress::read(Path::new(&dir), project)?;
            let text = match &progress {
                None => format!("no import running in {project}"),
                Some(p) if p["phase"] == "fetching" => format!(
                    "fetching {} of {} items, since {}",
                    p["done"],
                    p["total"],
                    s(&p["startedAt"])
                ),
                Some(p) => format!(
                    "writing notes for {} items, since {}",
                    p["total"],
                    s(&p["startedAt"])
                ),
            };
            let data = json!({"project": project, "progress": progress});
            Some(say_data(json, &data, &text))
        }
        // import goal, the last command that comes here.
        _ => {
            if call.values.given("prompt") && call.values.given("no-prompt") {
                return Some(usage_error(json, "pass --prompt or --no-prompt, not both"));
            }
            let kind = or_code!(kind_of(call));
            let from = call.arg("item");
            let found = match or_code!(find(call, project, from)) {
                Found::Item(row) => row,
                Found::Import(_) => {
                    let message = format!(
                        "{project} imported no {from}; see mesa import list --project {project}"
                    );
                    return Some(fail(json, "not_found", &message));
                }
            };
            let prompt = if call.values.given("no-prompt") {
                Some(None)
            } else {
                call.values.value("prompt").map(Some)
            };
            let goal = or_code!(goal_for(call, project, &found, None, prompt, kind));
            let mut data = json!({"source": found["source"], "id": found["id"], "title": found["title"], "goal": goal});
            if let Some(selector) = found.get("selector") {
                data["selector"] = selector.clone();
            }
            Some(say_data(json, &data, &goal))
        }
    }
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The CLI's `ticketStartOf(flags.as)`.
pub fn kind_of(call: &Call) -> Option<Result<Option<&str>, ExitCode>> {
    Some(match call.values.value("as") {
        None => Ok(None),
        Some(kind) if TICKET_STARTS.contains(&kind) => Ok(Some(kind)),
        Some(_) => Err(usage_error(
            call.json,
            &format!("--as must be {}", TICKET_STARTS.join(", ")),
        )),
    })
}

/// `findProject(ctx.open(), project)`, then `list(project)`: the project's items, each with its
/// latest snapshot and its note.
fn listed(call: &Call, project: &str) -> Option<Result<Vec<Value>, ExitCode>> {
    if let Err(code) = crate::projects::registry::open_project(call, project) {
        return Some(Err(code));
    }
    let vault = match vault_of(call) {
        Ok(vault) => vault,
        Err(code) => return Some(Err(code)),
    };
    if let Err(code) = crate::vault::scope::require_folder(call.json, &vault) {
        return Some(Err(code));
    }
    crate::sources::imports::snapshots::list(&vault, project).map(Ok)
}

/// The profile's vault (ConfigSchema requires one), or the config's refusal.
fn vault_of(call: &Call) -> Result<String, ExitCode> {
    let config = crate::profile::config::loaded(call)?;
    Ok(config["vault"].as_str().unwrap_or_default().to_owned())
}

/// What `from` names in a project: an item it imported, or one it has not, to import first.
pub enum Found {
    Item(Value),
    Import(ItemRef),
}

/// imports.item without its import: the item whose id `from` is, else the one its link (or key)
/// resolves to; or the link resolved, when the project has not imported it.
fn find(call: &Call, project: &str, from: &str) -> Option<Result<Found, ExitCode>> {
    let rows = match listed(call, project)? {
        Ok(rows) => rows,
        Err(code) => return Some(Err(code)),
    };
    let id = crate::shared::formats::schema::js_trim(from);
    if let Some(row) = rows.iter().find(|r| snapshots::selected(r, id)) {
        return Some(Ok(Found::Item(row.clone())));
    }
    if rows.iter().any(|r| r["id"] == id) {
        return Some(Err(usage_error(
            call.json,
            "This item id is ambiguous. Choose its snapshot from mesa import list.",
        )));
    }
    let src = Sources::of(call)?;
    let resolved = match crate::sources::items::links::reached(&src)? {
        Ok(sites) => crate::sources::items::links::resolve(from, &sites)?,
        Err(f) => Err(f),
    };
    let item = match resolved {
        Ok(item) => item,
        Err(f) => return Some(Err(f.answer(call.json))),
    };
    let key = snapshots::identity(&snapshots::reference(&item))?;
    Some(Ok(
        match rows
            .into_iter()
            .find(|r| snapshots::identity(r).as_ref() == Some(&key))
        {
            Some(row) => Found::Item(row),
            None => Found::Import(item),
        },
    ))
}

/// `isTicketItem`: an item of a ticket provider, and for ClickUp and Linear a task or an issue.
pub(crate) fn is_ticket(source: &str, id: &str) -> bool {
    match source {
        "jira" | "github" => true,
        "clickup" => crate::sources::items::links::is_clickup_id(id),
        "linear" => crate::tickets::linear::is_identifier(id),
        _ => false,
    }
}

/// tickets' `promptFor`: the Saved prompt `override` names (none for `Some(None)`), else the
/// project's ticket prompt, else the profile's.
fn ticket_prompt(
    call: &Call,
    project: &str,
    over: Option<Option<&str>>,
) -> Option<Result<Option<String>, ExitCode>> {
    let saved = || {
        crate::profile::prompts::list(Path::new(&crate::profile::context::path_of(
            call, "prompts",
        )))
    };
    let find = |all: &[Value], name: &str| {
        all.iter()
            .find(|p| crate::tickets::views::same(s(&p["name"]), name))
            .map(|p| s(&p["text"]).to_owned())
    };
    let name = match over {
        Some(named) => named.map(str::to_owned),
        None => {
            let file = match crate::tickets::views::read(call)? {
                Ok(file) => file,
                Err(code) => return Some(Err(code)),
            };
            let name = file["prompts"].get(project).or(file.get("prompt"));
            name.and_then(Value::as_str)
                .filter(|n| !n.is_empty())
                .map(str::to_owned)
        }
    };
    let Some(name) = name else {
        return Some(Ok(name));
    };
    let text = find(&saved()?, &name);
    // A prompt the person named that is not saved is not_found; the profile's is let go.
    if text.is_none() && over.is_some() {
        let message = format!("no saved prompt {name}; see mesa prompts");
        return Some(Err(fail(call.json, "not_found", &message)));
    }
    Some(Ok(text))
}

/// item-session.ts `goalFor`: the item's goal, after the ticket prompt for a ticket; or, with
/// `kind`, that Ticket start's prompt, the ticket prompt as its rules. Then `goal`.
fn goal_for(
    call: &Call,
    project: &str,
    found: &Value,
    goal: Option<&str>,
    over: Option<Option<&str>>,
    kind: Option<&str>,
) -> Option<Result<String, ExitCode>> {
    let json = call.json;
    let (source, id) = (s(&found["source"]), s(&found["id"]));
    let ticket = is_ticket(source, id);
    if kind.is_some() && !ticket {
        let message = format!(
            "--as starts a ticket ({}); {id} is a {source} item",
            PROVIDER_IDS.join(", ")
        );
        return Some(Err(usage_error(json, &message)));
    }
    let mut prompt = None;
    if ticket {
        prompt = match ticket_prompt(call, project, over)? {
            Err(code) => return Some(Err(code)),
            Ok(p) => p.map(|p| crate::shared::formats::schema::js_trim(&p).to_owned()),
        };
    }
    let brief = Brief {
        project,
        key: id,
        title: s(&found["title"]),
        url: s(&found["url"]),
        snapshot: s(&found["snapshot"]),
        note: found["note"].as_str(),
    };
    if let Some(kind) = kind {
        let built = crate::tickets::start::prompt(kind, &brief, prompt.as_deref(), goal)?;
        if let Some(condition) = crate::tickets::start::goal_condition(&built) {
            let units = condition.encode_utf16().count();
            if units > MAX_GOAL_CONDITION {
                let message = format!(
                    "the {kind} prompt is {units} characters with Your rules, over the {MAX_GOAL_CONDITION} /goal takes: shorten Your rules"
                );
                return Some(Err(usage_error(json, &message)));
            }
        }
        return Some(Ok(built));
    }
    let base = crate::tickets::start::item_goal(&brief, source, goal);
    Some(Ok(match prompt.filter(|p| !p.is_empty()) {
        Some(p) => format!("{p}\n\n{base}"),
        None => base,
    }))
}

/// A start from an item: its goal, the item as its record keeps it, and a notes run's warning.
pub type FromItem = (Option<String>, Value, Option<String>);

/// itemSessions.open's goal for `mesa open --from`, after the CLI's and its own flag checks: the
/// item's goal (or `--goal` alone with `--exact-goal`), the item as the record keeps it (`from`),
/// and the warning a failed Write notes run gives when the item was imported first (with notes
/// unless `--no-notes`); or a refusal.
pub fn open_goal(call: &Call) -> Option<Result<FromItem, ExitCode>> {
    // sessions/start/open_command.rs comes here only with --from and a project.
    let v = &call.values;
    let (from, exact) = (v.value("from").unwrap_or_default(), v.given("exact-goal"));
    let notes = !v.given("no-notes");
    from_item(
        call,
        call.arg("project"),
        from,
        v.value("goal"),
        v.value("as"),
        exact,
        notes,
    )
}

/// `open_goal` for `from` in `project` with `goal` after it, as `--as kind`, `--exact-goal` and
/// notes on import (unless `--no-notes`) ask; an automation's ticket run starts here too.
pub fn from_item(
    call: &Call,
    project: &str,
    from: &str,
    goal: Option<&str>,
    kind: Option<&str>,
    exact: bool,
    notes: bool,
) -> Option<Result<FromItem, ExitCode>> {
    let json = call.json;
    let mut warning = None;
    let found = match find(call, project, from)? {
        Err(code) => return Some(Err(code)),
        Ok(Found::Item(row)) => row,
        Ok(Found::Import(item)) => {
            if kind.is_some() && !PROVIDER_IDS.contains(&item.source) {
                let message = format!(
                    "{from} is a {} item, not {}",
                    item.source,
                    PROVIDER_IDS.join(" or ")
                );
                return Some(Err(usage_error(json, &message)));
            }
            // prepare: the project, then log.md; then the recorded import of the item alone.
            let vault = match vault_of(call) {
                Ok(vault) => vault,
                Err(code) => return Some(Err(code)),
            };
            if let Err(code) = crate::vault::daily::require_log(json, Path::new(&vault))? {
                return Some(Err(code));
            }
            let urls = [item.url.clone()];
            let options = crate::sources::imports::refresh::Options::default();
            let imported = crate::sources::imports::refresh::tracked(
                call, &vault, project, &urls, notes, &options,
            )?;
            let done = match imported {
                Ok(done) => done,
                Err(failure) => return Some(Err(failure.answer(json))),
            };
            let run = &done.result["notes"];
            if run["ok"] == false {
                let reason = run["reason"].as_str().unwrap_or("undefined");
                warning = Some(format!("notes not written for {} ({reason})", item.id));
            }
            let listed = crate::sources::imports::snapshots::list(&vault, project)?;
            let key = snapshots::identity(&snapshots::reference(&item))?;
            let found = listed
                .into_iter()
                .find(|r| snapshots::identity(r).as_ref() == Some(&key));
            match found {
                Some(row) => row,
                None => {
                    let message = format!("{from} was imported but is not listed");
                    return Some(Err(fail(json, "internal", &message)));
                }
            }
        }
    };
    let mut item = json!({"source": found["source"], "id": found["id"]});
    if let Some(title) = found["title"].as_str() {
        item["title"] = json!(title);
    }
    if exact {
        return Some(Ok((goal.map(str::to_owned), item, warning)));
    }
    Some(goal_for(call, project, &found, goal, None, kind)?.map(|g| (Some(g), item, warning)))
}
