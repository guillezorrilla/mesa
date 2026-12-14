//! import-service.ts `refresh` with Write notes off: a project's items (the ids given, else all)
//! fetched again through import.ts `importLinks` and connectors.ts, a new snapshot each, with its
//! receipt. With Write notes on, the import-notes Skill run is a headless agent session, the
//! original's; so are web pages (Defuddle with its default cleanup and scoring), and a Jira issue
//! or Confluence page whose HTML the converter does not vouch for (html_markdown.rs).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::item_links::{Item, ItemRef};
use crate::output::{fail, usage_error};
use crate::receipt_write::Action;
use crate::source_fetch::{Got, Sources};
use crate::tickets::or_code;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.values.value("project")?;
    let ids = call.rest("ids");
    // prepare: the project, then log.md, then the items.
    or_code!(crate::projects::opened(call, project));
    let vault = crate::config::open(call)?.ok()?["vault"]
        .as_str()?
        .to_owned();
    or_code!(crate::daily::require_log(json, Path::new(&vault)));
    if let Err(code) = crate::vault_scope::require_folder(json, &vault) {
        return Some(code);
    }
    let rows = crate::snapshots::list(&vault, project)?;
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
        return Some(fail(json, "not_found", &message));
    }
    let chosen: Vec<&Value> = rows
        .iter()
        .filter(|r| ids.is_empty() || ids.iter().any(|id| r["id"] == id.as_str()))
        .collect();
    if chosen.is_empty() {
        return Some(usage_error(
            json,
            &format!("{project} has imported nothing yet"),
        ));
    }
    if !call.values.given("no-notes") {
        return None;
    }
    let urls: Vec<String> = chosen
        .iter()
        .map(|r| r["url"].as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    let changed = call.values.given("changed-only");
    let (result, text, kept) = or_code!(tracked(call, &vault, project, &urls, changed));
    Some(crate::receipt_write::recorded(json, result, &text, kept))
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
    let dir = crate::profile::path(call, "importProgress")?;
    let dir = Path::new(&dir);
    if crate::import_progress::read(dir, project)?.is_some() {
        let message = format!(
            "an import into {project} is running; wait for it (mesa import status --project {project})"
        );
        return Some(Err(fail(call.json, "locked", &message)));
    }
    let started = crate::state::now_iso();
    crate::import_progress::write(dir, project, &started, 0, 0)?;
    let answered = run(call, vault, project, urls, changed, |done, total| {
        crate::import_progress::write(dir, project, &started, done, total)
    });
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
    step: impl Fn(usize, usize) -> Option<()>,
) -> Option<Result<Imported, ExitCode>> {
    let json = call.json;
    let answer = |f: crate::output::Failure| Some(Err(f.answer(json)));
    // A changed-only refresh compares each item's latest snapshot revision.
    let mut revisions: Vec<(String, String)> = Vec::new();
    if changed {
        for row in crate::snapshots::list(vault, project)? {
            let fields = crate::snapshots::frontmatter(vault, row["snapshot"].as_str()?)?;
            if let (Some(url), Some(revision)) = (row["url"].as_str(), fields["revision"].as_str())
            {
                revisions.push((url.to_owned(), revision.to_owned()));
            }
        }
    }
    let src = Sources::of(call)?;
    let sites = match crate::item_links::reached(&src)? {
        Ok(sites) => sites,
        Err(f) => return answer(f),
    };
    let mut refs: Vec<ItemRef> = Vec::new();
    for url in urls {
        match crate::item_links::resolve(url, &sites)? {
            Err(f) => return answer(f),
            Ok(r) if !refs.iter().any(|seen| seen.url == r.url) => refs.push(r),
            Ok(_) => {}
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
        match fetch(&src, r, previous.filter(|_| changed))? {
            Err(f) => return answer(f),
            Ok(Some(item)) => items.push((r, item)),
            Ok(None) => skipped.push(&r.id),
        }
        step(at + 1, refs.len())?;
    }
    let mut imported = Vec::new();
    for (r, item) in &items {
        let snapshot = crate::snapshots::write(vault, project, r, item, crate::state::now_ms())?;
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
    let kept = crate::receipt_write::record(call, action)?;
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
    Some(Ok((result, lines.join("\n"), kept)))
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
        // A web page goes through Defuddle's default cleanup and content scoring, the original's.
        _ => None,
    }
}
