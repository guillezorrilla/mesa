//! import-service.ts `refresh` and import.ts `importLinks`: a project's items (the ids given, else
//! all) fetched again through connectors.ts, a new snapshot each, then, with Write notes on, their
//! notes written by import-notes runs (sources/imports/notes.rs) in batches of 50; a changed-only refresh
//! skips an unchanged revision and retries the notes still owed (sources/imports/pending_notes.rs). Kept in a
//! receipt; for `mesa import refresh`, `mesa open --from` and the automations' refresh action.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::receipts::write::Action;
use crate::sources::fetch::{Got, Sources};
use crate::sources::imports::notes::Snap;
use crate::sources::items::links::{Item, ItemRef};

/// `NOTES_MAX_ITEMS`.
const NOTES_MAX: usize = 50;

/// `RefreshOptions`.
#[derive(Default)]
pub struct Options {
    pub changed_only: bool,
    pub agent: Option<String>,
    pub yes: Option<bool>,
    pub automation: Option<Value>,
}

/// A refresh done: its `ImportResult`, its receipt and warning, and the CLI's text.
pub struct Refreshed {
    pub result: Value,
    pub recorded: (Value, Option<String>),
    pub text: String,
}

/// `mesa import refresh`, and `mesa import <links...>` (import-service.ts `add`).
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // --project is required: cli/checks.rs says so before any command runs.
    let project = call.values.value("project").unwrap_or_default();
    if let Err(code) = crate::profile::config::loaded(call) {
        return Some(code);
    }
    let options = Options {
        changed_only: call.values.given("changed-only"),
        ..Options::default()
    };
    let notes = !call.values.given("no-notes");
    let ran = if call.name == "import" {
        add(call, project, call.rest("links"), notes)
    } else {
        run(call, project, call.rest("ids"), notes, &options)
    };
    let ran = ran.unwrap_or_else(|| {
        Err(Failure::internal(format!(
            "the import into {project} did not finish"
        )))
    });
    Some(match ran {
        Err(failure) => failure.answer(json),
        Ok(done) => {
            // `imported`: exits 1 when the notes were not written.
            let failed = done.result["notes"]["ok"] == false;
            let code =
                crate::receipts::write::recorded(json, done.result, &done.text, done.recorded);
            if failed { ExitCode::from(1) } else { code }
        }
    })
}

/// import-service.ts `prepare`: the project, then log.md, then the vault's folder; the vault.
fn prepare(call: &Call, project: &str) -> Option<Result<String, Failure>> {
    if let Err(f) = crate::projects::registry::registered_failure(call, project) {
        return Some(Err(f));
    }
    let vault = crate::profile::config::open(call)?.ok()?["vault"]
        .as_str()?
        .to_owned();
    if let Err(f) = crate::vault::daily::log_failure(Path::new(&vault)) {
        return Some(Err(f));
    }
    if let Err(f) = crate::vault::scope::folder_failure(&vault) {
        return Some(Err(f));
    }
    Some(Ok(vault))
}

/// `add(project, links, notes)`: `links` imported into `project`'s vault.
fn add(
    call: &Call,
    project: &str,
    links: &[String],
    notes: bool,
) -> Option<Result<Refreshed, Failure>> {
    if links.is_empty() {
        return Some(Err(Failure::new(
            "usage",
            "give one link or more to import",
        )));
    }
    let vault = match prepare(call, project)? {
        Ok(vault) => vault,
        Err(f) => return Some(Err(f)),
    };
    tracked(call, &vault, project, links, notes, &Options::default())
}

/// `refresh(project, ids, notes, options)`: checked, then the import tracked as the project's
/// running one; its result, or core's refusal.
pub fn run(
    call: &Call,
    project: &str,
    ids: &[String],
    notes: bool,
    o: &Options,
) -> Option<Result<Refreshed, Failure>> {
    let refuse = |f: Failure| Some(Err(f));
    if o.agent
        .as_deref()
        .is_some_and(|a| a != "claude" && a != "codex")
    {
        let message = "changed-only refresh uses claude or codex for notes";
        return refuse(Failure::new("usage", message));
    }
    // prepare: the project, then log.md, then the items.
    let vault = match prepare(call, project)? {
        Ok(vault) => vault,
        Err(f) => return refuse(f),
    };
    let rows = crate::sources::imports::snapshots::list(&vault, project)?;
    use super::snapshots::selected;
    if ids.iter().any(|id| {
        rows.iter()
            .any(|r| r["id"] == id.as_str() && r.get("selector").is_some())
    }) {
        return refuse(Failure::usage(
            "This item id is ambiguous. Use its selector from mesa import list.",
        ));
    }
    let unknown: Vec<&str> = ids
        .iter()
        .filter(|id| !rows.iter().any(|r| selected(r, id)))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        let message = format!(
            "{project} imported no {}; see mesa import list --project {project}",
            unknown.join(", ")
        );
        return refuse(Failure::new("not_found", message));
    }
    let urls: Vec<String> = rows
        .iter()
        .filter(|r| ids.is_empty() || ids.iter().any(|id| selected(r, id)))
        .map(|r| r["url"].as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    if urls.is_empty() {
        return refuse(Failure::new(
            "usage",
            format!("{project} has imported nothing yet"),
        ));
    }
    tracked(call, &vault, project, &urls, notes, o)
}

/// import-service.ts `run`: progress.track (refused while another import runs) around the
/// recorded import of `urls`.
pub fn tracked(
    call: &Call,
    vault: &str,
    project: &str,
    urls: &[String],
    notes: bool,
    o: &Options,
) -> Option<Result<Refreshed, Failure>> {
    let dir = crate::profile::context::path(call, "importProgress")?;
    let dir = Path::new(&dir);
    if crate::sources::imports::progress::read(dir, project)?.is_some() {
        let message = format!(
            "an import into {project} is running; wait for it (mesa import status --project {project})"
        );
        return Some(Err(Failure::new("locked", message)));
    }
    let started = crate::shared::state::now_iso();
    crate::sources::imports::progress::write(dir, project, &started, "fetching", 0, 0)?;
    let done = import(
        call,
        vault,
        project,
        urls,
        notes,
        o,
        |phase, done, total| {
            crate::sources::imports::progress::write(dir, project, &started, phase, done, total)
        },
    );
    crate::sources::imports::progress::clear(dir, project);
    done
}

/// The recorded import: `importLinks` over `urls`, its snapshots and notes, and its receipt.
fn import(
    call: &Call,
    vault: &str,
    project: &str,
    urls: &[String],
    notes: bool,
    o: &Options,
    step: impl Fn(&str, usize, usize) -> Option<()>,
) -> Option<Result<Refreshed, Failure>> {
    let changed = o.changed_only;
    // A failed batch can still establish which earlier fetches matched their snapshots.
    let mut revisions = std::collections::HashMap::new();
    if changed || (urls.len() > 1 && (call.name == "import refresh" || o.automation.is_some())) {
        for row in crate::sources::imports::snapshots::list(vault, project)? {
            let fields =
                crate::sources::imports::snapshots::frontmatter(vault, row["snapshot"].as_str()?)?;
            if let (Some(key), Some(revision)) = (
                super::snapshots::identity(&row),
                fields["revision"].as_str(),
            ) {
                revisions.insert(key, (revision.to_owned(), row["snapshot"].clone()));
            }
        }
    }
    let src = Sources::of(call)?;
    // Keep the last failed check separate from the last successful snapshot.
    let publish = |action| {
        crate::vault::lock::with_vault_lock(Path::new(vault), || {
            Some(crate::receipts::write::kept(
                Ok(vault.into()),
                &crate::profile::context::current(call),
                &crate::cli::dispatch::argv()?,
                action,
            ))
        })
    };
    let unavailable = |urls: &[String], checked: &[Value], mut failure: Failure| {
        if call.name == "import refresh" || o.automation.is_some() {
            // A newer snapshot supersedes this failure as soon as it lands, even while notes run.
            let mut last = serde_json::Map::new();
            for row in super::snapshots::rows(vault, project).unwrap_or_default() {
                if let Some(url) = row["url"].as_str()
                    && urls.iter().any(|u| u == url)
                {
                    last.insert(url.to_owned(), json!(super::snapshots::order(&row)));
                }
            }
            let recorded = publish(Action {
                kind_type: "action",
                kind: "refresh",
                status: "failed",
                summary: format!("Could not check imported sources in {project}"),
                project: Some(project.to_owned()),
                inputs: json!({}),
                outputs: json!({"unavailable":urls,"checkedItems":checked,"lastSeen":last}),
                ..Default::default()
            });
            if !matches!(recorded, Ok(Some((ref receipt, _))) if !receipt.is_null()) {
                failure.message.push_str(
                    " The failed check could not be recorded. Source reviews may be out of date.",
                );
            }
        }
        Some(Err(failure))
    };
    let sites = match crate::sources::items::links::reached(&src)? {
        Ok(sites) => sites,
        Err(f) => return unavailable(urls, &[], f),
    };
    let mut refs: Vec<ItemRef> = Vec::new();
    let mut disconnected = Vec::new();
    let mut first_failure = None;
    for url in urls {
        match crate::sources::items::links::resolve(url, &sites)? {
            Err(f) => {
                disconnected.push(url.clone());
                first_failure.get_or_insert(f);
            }
            Ok(r) if !refs.iter().any(|seen| seen.url == r.url) => refs.push(r),
            Ok(_) => {}
        }
    }
    if let Some(failure) = first_failure {
        return unavailable(&disconnected, &[], failure);
    }
    if !changed && notes && refs.len() > NOTES_MAX {
        let message = format!(
            "Write notes takes at most {NOTES_MAX} items in one import, and this one has {}: import them in batches, or with Write notes off (--no-notes)",
            refs.len()
        );
        return Some(Err(Failure::new("usage", message)));
    }
    step("fetching", 0, refs.len())?;
    let mut items: Vec<(&ItemRef, Item)> = Vec::new();
    let mut skipped: Vec<&str> = Vec::new();
    let mut unchanged = Vec::new();
    for (at, r) in refs.iter().enumerate() {
        let key = super::snapshots::identity(&super::snapshots::reference(r))?;
        let previous = revisions.get(&key);
        let checked = |(revision, path): &(String, Value)| {
            let mut checked = super::snapshots::reference(r);
            checked["snapshot"] = path.clone();
            checked["revision"] = json!(revision);
            checked
        };
        match fetch(
            &src,
            r,
            previous
                .filter(|_| changed)
                .map(|(revision, _)| revision.as_str()),
        )
        .unwrap_or_else(|| Err(Failure::internal("Could not read the imported source")))
        {
            Err(f) => {
                // No new snapshots have been published. Only unchanged checks are conclusive.
                let mut unresolved: Vec<_> = items
                    .iter()
                    .filter(|(item, _)| !unchanged.iter().any(|v: &Value| v["url"] == item.url))
                    .map(|(item, _)| item.url.clone())
                    .collect();
                unresolved.push(r.url.clone());
                return unavailable(&unresolved, &unchanged, f);
            }
            Ok(Some(item)) => {
                if let Some(version) = previous
                    && item.revision.as_ref() == Some(&version.0)
                {
                    unchanged.push(checked(version));
                }
                items.push((r, item));
            }
            Ok(None) => {
                skipped.push(&r.id);
                unchanged.push(checked(previous?));
            }
        }
        step("fetching", at + 1, refs.len())?;
    }
    // The notes a changed-only refresh still owes, read before this one's are added.
    let owed = changed && notes;
    let ledger = crate::profile::context::path(call, "pendingImportNotes")?;
    let ledger = Path::new(&ledger);
    let pending = match owed {
        true => match crate::sources::imports::pending_notes::list(ledger, project) {
            Ok(pending) => pending,
            Err(f) => return Some(Err(f)),
        },
        false => Vec::new(),
    };
    if owed {
        let fetched: Vec<String> = items.iter().map(|(r, _)| r.url.clone()).collect();
        if let Err(f) =
            crate::sources::imports::pending_notes::change(ledger, project, &fetched, true)
        {
            return Some(Err(f));
        }
    }
    // Publish under the review lock, outside network fetches and agent calls.
    let mut snaps: Vec<Snap> = Vec::new();
    let published = crate::vault::lock::with_vault_lock(Path::new(vault), || {
        for (r, item) in &items {
            let snapshot = crate::sources::imports::snapshots::write(
                vault,
                project,
                r,
                item,
                crate::shared::state::now_ms(),
            )?;
            snaps.push(Snap {
                source: r.source.to_owned(),
                id: r.id.clone(),
                title: item.title.clone(),
                url: r.url.clone(),
                snapshot,
            });
        }
        Some(())
    });
    if !matches!(published, Ok(Some(()))) {
        let failure = published
            .err()
            .unwrap_or_else(|| Failure::internal("Could not write the imported snapshot"));
        let remaining: Vec<_> = items[snaps.len()..]
            .iter()
            .map(|(r, _)| r.url.clone())
            .collect();
        return unavailable(&remaining, &unchanged, failure);
    }
    let fetched = snaps.len();
    let mut retried: Vec<String> = Vec::new();
    if owed {
        for row in crate::sources::imports::snapshots::rows(vault, project)? {
            let url = row["url"].as_str()?;
            if pending.iter().any(|p| p == url)
                && refs.iter().any(|r| r.url == url)
                && !items.iter().any(|(r, _)| r.url == url)
            {
                retried.push(row["id"].as_str()?.to_owned());
                let text = |k: &str| row[k].as_str().map(str::to_owned);
                snaps.push(Snap {
                    source: text("source")?,
                    id: text("id")?,
                    title: text("title")?,
                    url: url.to_owned(),
                    snapshot: text("snapshot")?,
                });
            }
        }
    }
    // The Write notes runs, a batch of at most NOTES_MAX at a time, stopped by the first failure.
    let mut written: Vec<(String, String)> = Vec::new();
    let mut runs: Vec<Value> = Vec::new();
    let mut locked: Vec<String> = Vec::new();
    if notes {
        for (at, batch) in snaps.chunks(NOTES_MAX).enumerate() {
            step("notes", at * NOTES_MAX, snaps.len())?;
            let agent = changed.then(|| o.agent.as_deref().unwrap_or("claude"));
            let yes = !changed || o.yes.unwrap_or(true);
            let automation = o.automation.clone().filter(|_| changed);
            let done = crate::sources::imports::notes::write_notes(
                call, vault, project, batch, agent, yes, automation,
            )?;
            let ok = done.notes["ok"] == true;
            runs.push(done.notes);
            locked.extend(done.locked);
            if !ok {
                break;
            }
            if changed {
                let urls: Vec<String> = done.written.iter().map(|(u, _)| u.clone()).collect();
                if let Err(f) =
                    crate::sources::imports::pending_notes::change(ledger, project, &urls, false)
                {
                    return Some(Err(f));
                }
            }
            written.extend(done.written);
        }
    }
    let imported: Vec<Value> = snaps
        .iter()
        .map(|s| {
            let mut item = json!({"source": s.source, "id": s.id, "title": s.title, "url": s.url, "snapshot": s.snapshot});
            if let Some((_, note)) = written.iter().find(|(u, _)| *u == s.url) {
                item["note"] = json!(note);
            }
            item
        })
        .collect();
    let checked: Vec<&str> = refs.iter().map(|r| r.id.as_str()).collect();
    let refreshed: Vec<&str> = snaps[..fetched].iter().map(|s| s.id.as_str()).collect();
    let summary_notes = runs
        .iter()
        .find(|r| r["ok"] != true)
        .or(runs.first())
        .cloned();
    let mut result = json!({"project": project});
    if changed {
        result["checked"] = json!(checked);
        result["skipped"] = json!(skipped);
        result["refreshed"] = json!(refreshed);
    }
    if !retried.is_empty() {
        result["notesRetried"] = json!(retried);
    }
    result["items"] = json!(imported);
    if let Some(n) = &summary_notes {
        result["notes"] = n.clone();
    }
    if runs.len() > 1 {
        result["notesRuns"] = json!(runs);
    }
    if !locked.is_empty() {
        result["locked"] = json!(locked);
    }
    let mut inputs = json!({"project": project, "notes": notes});
    let mut outputs = json!({"items": imported});
    if let Some(n) = &summary_notes {
        outputs["notes"] = n.clone();
        if changed {
            let count = imported.iter().filter(|i| i.get("note").is_some()).count();
            outputs["notesWritten"] = json!(count);
        }
    }
    if runs.len() > 1 {
        outputs["notesRuns"] = json!(runs);
    }
    if !retried.is_empty() {
        outputs["notesRetried"] = json!(retried);
    }
    let summary = if changed {
        inputs["changedOnly"] = json!(true);
        inputs["agent"] = json!(o.agent.as_deref().unwrap_or("claude"));
        outputs["checked"] = json!(checked);
        outputs["checkedItems"] = json!(unchanged);
        outputs["skipped"] = json!(skipped);
        outputs["refreshed"] = json!(refreshed);
        format!(
            "Checked {}, skipped {}, refreshed {} in {project}",
            checked.len(),
            skipped.len(),
            refreshed.len()
        )
    } else {
        let ids: Vec<&str> = snaps.iter().map(|s| s.id.as_str()).collect();
        format!("Imported {} into {project}", ids.join(", "))
    };
    if let Some(first) = imported.first() {
        outputs["target"] = first.get("note").unwrap_or(&first["snapshot"]).clone();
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
    let recorded = match publish(action) {
        Ok(result) => result?,
        Err(f) => (Value::Null, Some(format!("no receipt: {}", f.message))),
    };
    // `imported`: a line per item, then how Write notes went.
    let cells: Vec<Vec<&str>> = imported
        .iter()
        .map(|i| {
            let f = |k: &str| i[k].as_str().unwrap_or_default();
            vec![f("source"), f("id"), f("title"), f("snapshot"), f("note")]
        })
        .collect();
    let mut lines = crate::cli::columns::columns(&cells);
    if let Some(n) = &summary_notes {
        lines.push(match n["reason"].as_str() {
            None if n["ok"] == true => "notes written".to_owned(),
            reason => format!("notes not written ({})", reason.unwrap_or("undefined")),
        });
    }
    if !locked.is_empty() {
        lines.push(format!("locked, left as they are: {}", locked.join(", ")));
    }
    if changed {
        lines.push(format!(
            "checked {}, skipped {}, refreshed {}",
            checked.len(),
            skipped.len(),
            refreshed.len()
        ));
    }
    if (call.name == "import refresh" || o.automation.is_some())
        && let Ok(reviews) = crate::vault::tidy::reviews(vault, Some(project))
        && !reviews.is_empty()
    {
        lines.push(format!(
            "{} to review in Tidy up",
            crate::impact::report::counted(reviews.len(), "source")
        ));
        result["reviews"] = json!(reviews);
    }
    Some(Ok(Refreshed {
        result,
        recorded,
        text: lines.join("\n"),
    }))
}

/// connectors.ts `CONNECTORS`: each kind of item's fetch, over its source's connection.
fn fetch(src: &Sources, r: &ItemRef, previous: Option<&str>) -> Got<Option<Item>> {
    match r.source {
        "jira" => crate::tickets::jira::item(src, r, previous),
        "github" => crate::tickets::github::item(src, r, previous),
        "linear" => crate::tickets::linear::item(src, r, previous),
        "clickup" => crate::tickets::clickup::item(src, r, previous),
        "notion" => crate::sources::items::notion::page(src, r, previous),
        "confluence" => crate::sources::items::confluence::page(src, r, previous),
        "web" => crate::sources::items::web_page::page(r, previous),
        _ => None,
    }
}
