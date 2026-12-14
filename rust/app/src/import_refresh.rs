//! import-service.ts `refresh` with Write notes off: a project's items (the ids given, else all)
//! fetched again through import.ts `importLinks` and connectors.ts, a new snapshot each, with its
//! receipt. With Write notes on, the import-notes Skill run is a headless agent session, the
//! original's; so are a web page the Defuddle port does not vouch for (web_page.rs), and a Jira
//! issue or Confluence page whose HTML the converter does not vouch for (html_markdown.rs).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::item_links::{Item, ItemRef};
use crate::output::{fail, usage_error};
use crate::receipt_write::Action;
use crate::source_fetch::{Got, Sources};

pub fn answer(call: &Call) -> Option<ExitCode> {
    match refresh(call) {
        Ok(Some(code)) | Err(code) => Some(code),
        // Write notes runs the import-notes Skill as a headless agent session: the original's.
        Ok(None) => None,
    }
}

/// An internal failure naming the step the shared import helpers could not take.
fn lost(json: bool, what: &str) -> ExitCode {
    fail(
        json,
        "internal",
        &format!("could not refresh the import: {what}"),
    )
}

/// import-service.ts `refresh`: the answer (none with Write notes on), or the error that ends it.
fn refresh(call: &Call) -> Result<Option<ExitCode>, ExitCode> {
    let json = call.json;
    let project = call.values.value("project").unwrap_or_default();
    let ids = call.rest("ids");
    // prepare: the project, then log.md, then the items.
    crate::projects::opened(call, project).ok_or_else(|| {
        let file = crate::profile::path_of(call, "registry");
        let message = format!("{file} does not read as the project registry");
        fail(json, "invalid_config", &message)
    })??;
    let config = crate::config::loaded(call)?;
    let vault = config["vault"].as_str().unwrap_or_default().to_owned();
    // requireLog asks only that log.md exists.
    if let Some(Err(code)) = crate::daily::require_log(json, Path::new(&vault)) {
        return Err(code);
    }
    crate::vault_scope::require_folder(json, &vault)?;
    let rows = crate::snapshots::list(&vault, project)
        .ok_or_else(|| lost(json, "its snapshots do not read"))?;
    let unknown: Vec<&str> = ids
        .iter()
        .filter(|id| !rows.iter().any(|r| r["id"] == id.as_str()))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        let message = format!(
            "{project} imported no {}; see mesa import list --project {project}",
            unknown.join(", ")
        );
        return Err(fail(json, "not_found", &message));
    }
    let chosen: Vec<&Value> = rows
        .iter()
        .filter(|r| ids.is_empty() || ids.iter().any(|id| r["id"] == id.as_str()))
        .collect();
    if chosen.is_empty() {
        return Err(usage_error(
            json,
            &format!("{project} has imported nothing yet"),
        ));
    }
    if !call.values.given("no-notes") {
        return Ok(None);
    }
    let urls: Vec<String> = chosen
        .iter()
        .map(|r| r["url"].as_str().unwrap_or_default().to_owned())
        .collect();
    let changed = call.values.given("changed-only");
    let (result, text, kept) = tracking(call, &vault, project, &urls, changed)?;
    Ok(Some(crate::receipt_write::recorded(
        json, result, &text, kept,
    )))
}

/// An import's result, its text and its receipt.
pub type Imported = (Value, String, (Value, Option<String>));

/// import-service.ts `run` with Write notes off: progress.track (refused while another import
/// runs) around the recorded import of `urls`.
pub fn tracked(
    call: &Call,
    vault: &str,
    project: &str,
    urls: &[String],
    changed: bool,
) -> Option<Result<Imported, ExitCode>> {
    Some(tracking(call, vault, project, urls, changed))
}

/// `tracked`, or the error that ends it.
fn tracking(
    call: &Call,
    vault: &str,
    project: &str,
    urls: &[String],
    changed: bool,
) -> Result<Imported, ExitCode> {
    let json = call.json;
    let dir = crate::profile::path_of(call, "importProgress");
    let dir = Path::new(&dir);
    // read gives none for a file that does not read (removing it).
    if crate::import_progress::read(dir, project)
        .flatten()
        .is_some()
    {
        let message = format!(
            "an import into {project} is running; wait for it (mesa import status --project {project})"
        );
        return Err(fail(json, "locked", &message));
    }
    let started = crate::state::now_iso();
    let step = |done, total| {
        crate::import_progress::write(dir, project, &started, done, total)
            .ok_or_else(|| lost(json, "its progress was not written"))
    };
    step(0, 0)?;
    let answered = run(call, vault, project, urls, changed, step);
    crate::import_progress::clear(dir, project);
    answered
}

/// The recorded import: `importLinks` over `urls`, its snapshots, its receipt and its output.
fn run(
    call: &Call,
    vault: &str,
    project: &str,
    urls: &[String],
    changed: bool,
    step: impl Fn(usize, usize) -> Result<(), ExitCode>,
) -> Result<Imported, ExitCode> {
    let json = call.json;
    let answer = |f: crate::output::Failure| f.answer(json);
    // A changed-only refresh compares each item's latest snapshot revision.
    let mut revisions: Vec<(String, String)> = Vec::new();
    if changed {
        let rows = crate::snapshots::list(vault, project)
            .ok_or_else(|| lost(json, "its snapshots do not read"))?;
        for row in rows {
            let snapshot = row["snapshot"].as_str().unwrap_or_default();
            let fields = crate::snapshots::frontmatter(vault, snapshot)
                .ok_or_else(|| lost(json, &format!("{snapshot} does not read")))?;
            if let (Some(url), Some(revision)) = (row["url"].as_str(), fields["revision"].as_str())
            {
                revisions.push((url.to_owned(), revision.to_owned()));
            }
        }
    }
    let src = Sources::of(call).ok_or_else(|| lost(json, "its sources do not read"))?;
    let sites = crate::item_links::reached(&src)
        .ok_or_else(|| lost(json, "its connections do not read"))?
        .map_err(answer)?;
    let mut refs: Vec<ItemRef> = Vec::new();
    for url in urls {
        let r = crate::item_links::resolve(url, &sites)
            .ok_or_else(|| lost(json, &format!("{url} does not resolve to an item")))?
            .map_err(answer)?;
        if !refs.iter().any(|seen| seen.url == r.url) {
            refs.push(r);
        }
    }
    step(0, refs.len())?;
    let mut items: Vec<(&ItemRef, Item)> = Vec::new();
    let mut skipped: Vec<&str> = Vec::new();
    for (at, r) in refs.iter().enumerate() {
        let previous = revisions
            .iter()
            .find(|(u, _)| *u == r.url)
            .map(|(_, v)| v.as_str());
        let fetched = fetch(&src, r, previous.filter(|_| changed))
            .ok_or_else(|| lost(json, &format!("{} was not fetched", r.url)))?
            .map_err(answer)?;
        match fetched {
            Some(item) => items.push((r, item)),
            None => skipped.push(&r.id),
        }
        step(at + 1, refs.len())?;
    }
    let mut imported = Vec::new();
    for (r, item) in &items {
        let snapshot = crate::snapshots::write(vault, project, r, item, crate::state::now_ms())
            .ok_or_else(|| lost(json, &format!("{}'s snapshot was not written", r.id)))?;
        imported.push(json!({"source": r.source, "id": r.id, "title": item.title, "url": r.url, "snapshot": snapshot}));
    }
    let mut result = json!({"project": project});
    let checked: Vec<&str> = refs.iter().map(|r| r.id.as_str()).collect();
    let refreshed: Vec<&str> = items.iter().map(|(r, _)| r.id.as_str()).collect();
    if changed {
        result["checked"] = json!(checked);
        result["skipped"] = json!(skipped);
        result["refreshed"] = json!(refreshed);
    }
    result["items"] = json!(imported);
    let mut inputs = json!({"project": project, "notes": false});
    let mut outputs = json!({"items": imported});
    let summary = if changed {
        inputs["changedOnly"] = json!(true);
        inputs["agent"] = json!("claude");
        outputs["checked"] = json!(checked);
        outputs["skipped"] = json!(skipped);
        outputs["refreshed"] = json!(refreshed);
        format!(
            "Checked {}, skipped {}, refreshed {} in {project}",
            checked.len(),
            skipped.len(),
            refreshed.len()
        )
    } else {
        format!("Imported {} into {project}", refreshed.join(", "))
    };
    if let Some(first) = imported.first() {
        outputs["target"] = first["snapshot"].clone();
    }
    let action = Action {
        kind_type: "action",
        kind: if changed { "refresh" } else { "vault-change" },
        summary,
        project: Some(project.to_owned()),
        inputs,
        outputs,
        ..Default::default()
    };
    let kept = crate::receipt_write::record(call, action)
        .ok_or_else(|| lost(json, "its receipt was not written"))?;
    let cells: Vec<Vec<&str>> = imported
        .iter()
        .map(|i| {
            let f = |k: &str| i[k].as_str().unwrap_or_default();
            vec![f("source"), f("id"), f("title"), f("snapshot"), ""]
        })
        .collect();
    let mut lines = crate::columns::columns(&cells);
    if changed {
        lines.push(format!(
            "checked {}, skipped {}, refreshed {}",
            checked.len(),
            skipped.len(),
            refreshed.len()
        ));
    }
    Ok((result, lines.join("\n"), kept))
}

/// connectors.ts `CONNECTORS`: each kind of item's fetch, over its source's connection.
fn fetch(src: &Sources, r: &ItemRef, previous: Option<&str>) -> Got<Option<Item>> {
    match r.source {
        "jira" => crate::jira::item(src, r, previous),
        "github" => crate::github_tickets::item(src, r, previous),
        "linear" => crate::linear::item(src, r, previous),
        "clickup" => crate::clickup::item(src, r, previous),
        "notion" => crate::notion::page(src, r, previous),
        "confluence" => crate::confluence::page(src, r, previous),
        // web, the one other source resolveLink gives.
        _ => crate::web_page::page(r, previous),
    }
}
