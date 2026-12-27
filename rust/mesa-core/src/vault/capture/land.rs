//! vault/capture/land.ts `landCapture`: a vault-capture run's items (vault/capture/items.rs) saved for
//! the session it is about, each in the note that covers it (cover.ts `coveringNote`) or a new
//! one, all or none under the vault lock, the session's record `done` or `failed` with its mark
//! moved, under one `capture` receipt. `ready` settles before the run starts that this port reads
//! the vault the landing will.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::sessions::start::launch::Ctx;
use crate::vault::capture::items::Item;

type Record = Map<String, Value>;

/// Whether this port reads everything a capture's landing in `vault` will: a laid-out vault that
/// takes Mesa's writes, its inventory and its receipts.
pub fn ready(vault: &str) -> Option<()> {
    crate::skills::landing::vault_ready(vault)?;
    crate::vault::reading::list::inventory(vault).map(|_| ())
}

/// One item ready to land: its title, note, covering note and name before any `-2`.
struct Planned {
    item: Item,
    title: String,
    fields: Map<String, Value>,
    body: String,
    covering: Coverage,
    name: String,
}

/// The settled mark: `capture` with `through` moved to the claim's `upTo` when run `landed` holds
/// the claim (or one with no run yet), else kept (land.ts `settle`).
fn settle(
    ctx: &Ctx,
    id: &str,
    mut capture: Map<String, Value>,
    landed: Option<&str>,
    versions: &[(String, String)],
) -> Option<()> {
    crate::sessions::record::store::edit(Path::new(&ctx.sessions), id, |r| {
        let current = r.get("capture").cloned().unwrap_or(Value::Null);
        if current["state"] == "running"
            && current.get("run").is_some()
            && current["run"] != capture["run"]
        {
            return true;
        }
        let claim = (current["state"] == "running").then_some(&current);
        let ours = landed
            .is_some_and(|run| claim.is_some_and(|c| c.get("run").is_none() || c["run"] == run));
        let up_to = claim
            .and_then(|c| c.get("upTo"))
            .filter(|_| ours)
            .filter(|u| *u != "");
        if let Some(through) = up_to.or(current.get("through")).filter(|t| *t != "") {
            capture.insert("through".into(), through.clone());
            let key = if up_to.is_some() {
                "upToCount"
            } else {
                "throughCount"
            };
            if let Some(n) = current.get(key) {
                capture.insert("throughCount".into(), n.clone());
            }
        }
        if ours && current["run"] == capture["run"] {
            super::source::remember(r, &current, versions);
        }
        r.insert("capture".into(), ordered(&capture));
        true
    })
    .map(|_| ())
}

/// A record's `capture` in the order its schema writes it.
pub fn ordered(capture: &Map<String, Value>) -> Value {
    let keys = [
        "run",
        "at",
        "state",
        "notes",
        "receipt",
        "reason",
        "through",
        "throughCount",
        "upTo",
        "upToCount",
        "spanSize",
        "spanHash",
    ];
    Value::Object(
        keys.iter()
            .filter_map(|k| capture.get(*k).map(|v| (k.to_string(), v.clone())))
            .collect(),
    )
}

/// Whether `r`'s capture was settled by run `run`.
fn settled(r: &Record, run: &str) -> bool {
    r.get("capture")
        .is_some_and(|c| c["run"] == run && c["state"] != "running")
}

/// `updatable`: Mesa's, unlocked, the item's type, and not superseded.
fn updatable(vault: &str, f: &Map<String, Value>, decision: bool) -> bool {
    let kind = if decision { "decision" } else { "note" };
    f.get("source") == Some(&json!("mesa"))
        && !f.get("locked").is_some_and(truthy)
        && f.get("type") == Some(&json!(kind))
        && crate::vault::tidy::supersede::replaced_by(vault, &Value::Object(f.clone())).is_none()
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

enum Coverage {
    Duplicate(String),
    Save(Option<String>),
}

/// Only this session's notes can be rewritten. Another session's exact replay
/// needs no write, and a title alone never grants ownership.
fn covering(
    vault: &Path,
    project: &str,
    item: &Item,
    title: &str,
    session: &str,
    incoming: &str,
) -> Option<Coverage> {
    if let Some(path) = item.updates.as_deref() {
        let path = if path.ends_with(".md") {
            path.to_string()
        } else {
            format!("{path}.md")
        };
        if path.starts_with("wiki/") {
            let scoped = crate::vault::save::scope(vault.to_str()?, &path)?.is_ok();
            if scoped
                && let Some((f, _)) = crate::vault::save::existing(vault, &path)?
                && updatable(vault.to_str()?, &f, item.decision)
                && f.get("session") == Some(&json!(session))
                && f.get("project") == Some(&json!(project))
            {
                return Some(Coverage::Save(Some(path)));
            }
        }
    }
    let lower = title.to_lowercase();
    let words: Vec<String> = lower.split_whitespace().map(String::from).collect();
    let mut found: Vec<(bool, String, String)> = Vec::new();
    for listed in crate::vault::reading::list::inventory(vault.to_str()?)? {
        let path = listed["path"].as_str()?;
        if listed["kind"] != "markdown" || listed.get("project") != Some(&json!(project)) {
            continue;
        }
        if listed["kind"] != "wiki" && listed["category"] != "wiki" {
            continue;
        }
        let Some((f, body)) = crate::vault::save::existing(vault, path)? else {
            continue;
        };
        if !updatable(vault.to_str()?, &f, item.decision) {
            continue;
        }
        let name = path.rsplit('/').next()?;
        let name = if name.to_lowercase().ends_with(".md") {
            &name[..name.len() - 3]
        } else {
            name
        };
        let heading = body
            .split('\n')
            .find_map(|l| l.strip_prefix("# ").filter(|h| !h.is_empty()))
            .map(|h| crate::shared::formats::schema::js_trim(h).to_string())
            .unwrap_or_else(|| name.to_string());
        if heading.to_lowercase() != lower {
            continue;
        }
        if f.get("session").and_then(Value::as_str) != Some(session) {
            if body == incoming
                && f.get("probabilities").and_then(Value::as_object) == item.probabilities.as_ref()
                && f.get("confidence") == item.confidence.as_ref()
                && item.supersedes.as_deref().is_none_or(|older| {
                    crate::vault::tidy::supersede::linked(
                        vault,
                        path,
                        Some(&f),
                        f.clone(),
                        Some(older),
                    )
                    .is_ok_and(|(_, retire)| retire.is_none())
                })
            {
                return Some(Coverage::Duplicate(path.to_owned()));
            }
            continue;
        }
        let named = words
            .iter()
            .all(|w| path.to_lowercase().contains(w.as_str()));
        found.push((
            named,
            listed["modified"].as_str()?.to_string(),
            path.to_string(),
        ));
    }
    // Ranked as searchVault ranks them: a path-named one first, then the newest, then by path.
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    Some(Coverage::Save(found.into_iter().next().map(|f| f.2)))
}

/// `plan`: each item's note and covering note, matched under the vault lock; a failure's message.
fn plan(
    vault: &Path,
    about: &Record,
    items: Vec<Item>,
    ms: i64,
) -> Option<Result<Vec<Planned>, Failure>> {
    let project = about["project"].as_str()?;
    let session = about["id"].as_str()?;
    let day = crate::shared::local_time::at(ms)?.day();
    let mut planned = Vec::new();
    for item in items {
        let title = crate::shared::text::one_line::one_line(&item.title);
        let mut fields = Map::new();
        fields.insert(
            "type".into(),
            json!(if item.decision { "decision" } else { "note" }),
        );
        fields.insert("project".into(), json!(project));
        fields.insert("session".into(), json!(session));
        let body = if item.decision {
            if let Some(p) = &item.probabilities {
                fields.insert("probabilities".into(), Value::Object(p.clone()));
            }
            if let Some(c) = &item.confidence {
                fields.insert("confidence".into(), c.clone());
            }
            format!(
                "# {title}\n\n{}\n\n## Rationale\n\n{}\n\nProject: [[projects/{project}]]\n",
                item.text, item.rationale
            )
        } else if item.text.starts_with("# ") {
            format!("{}\n", item.text)
        } else {
            format!("# {title}\n\n{}\n", item.text)
        };
        let covering = covering(vault, project, &item, &title, session, &body)?;
        let slug = crate::shared::text::slug::word_slug(&title, 80)?;
        if slug.is_empty() {
            let message = format!("the title {title} has no letter or digit to name its note");
            return Some(Err(Failure::new("usage", message)));
        }
        let name = if item.decision {
            format!("wiki/decisions/{day}-{slug}")
        } else {
            format!("wiki/notes/{slug}")
        };
        planned.push(Planned {
            item,
            title,
            fields,
            body,
            covering,
            name,
        });
    }
    Some(Ok(planned))
}

/// A note at `path` kept as prepareKeep keeps it: `(path, body)`.
type Kept = (String, String);

fn prepare(vault: &Path, path: &str, p: &Planned) -> Option<Result<Kept, Failure>> {
    let previous = crate::vault::save::existing(vault, path)?;
    if let Some((f, _)) = &previous
        && let Err(failure) = crate::vault::save::refuse_foreign(&vault.join(path), f)
    {
        return Some(Err(failure));
    }
    let before = previous.as_ref().map_or("", |(_, b)| b.as_str());
    let body = match crate::skills::keep_sections::keep_sections(&p.body, before, path) {
        Ok(body) => body,
        Err(failure) => return Some(Err(failure)),
    };
    if let Err(failure) =
        crate::vault::tidy::citation::preserve(previous.as_ref(), &p.fields, &body)
    {
        return Some(Err(failure));
    }
    Some(Ok((path.to_string(), body)))
}

/// What a landing wrote: the changed notes and every item.
type Written = (Vec<(String, String)>, Vec<Value>);

/// `write`: every note's path settled before the first write, then each changed one written, a
/// new one indexed: the changed notes and every item. A decision whose `supersedes` is refused is
/// still saved, and its item says why: the earlier one stays as it was.
fn write(vault: &Path, planned: &[Planned], ms: i64) -> Option<Result<Written, Failure>> {
    let mut taken: Vec<String> = Vec::new();
    let mut kept: Vec<Kept> = Vec::new();
    // A note that one of them replaces is not the one to write another in.
    let replaced: Vec<String> = planned
        .iter()
        .filter_map(|p| p.item.supersedes.as_deref())
        .map(crate::vault::tidy::supersede::note_path)
        .collect();
    for p in planned {
        let mut found = match &p.covering {
            Coverage::Duplicate(path) => Some((path.clone(), p.body.clone())),
            Coverage::Save(Some(c)) if !taken.contains(c) && !replaced.contains(c) => {
                prepare(vault, c, p)?.ok()
            }
            _ => None,
        };
        let mut n = 1;
        while found.is_none() {
            let path = if n > 1 {
                format!("{}-{n}.md", p.name)
            } else {
                format!("{}.md", p.name)
            };
            n += 1;
            if taken.contains(&path) || crate::vault::save::existing(vault, &path)?.is_some() {
                continue;
            }
            match prepare(vault, &path, p)? {
                Ok(k) => found = Some(k),
                Err(failure) => return Some(Err(failure)),
            }
        }
        let k = found?;
        taken.push(k.0.clone());
        kept.push(k);
    }
    // Settle the shared link target before writing any part of the batch.
    if let Some(p) = planned.iter().find(|p| p.item.decision) {
        crate::vault::save::ProjectHub::new(p.fields["project"].as_str()?).create(vault, ms)?;
    }
    let mut items = Vec::new();
    let mut versions = Vec::new();
    for (p, (path, body)) in planned.iter().zip(&kept) {
        let previous = crate::vault::save::existing(vault, path)?;
        let before = previous.as_ref().map(|(f, _)| f);
        let linked = |older: Option<&str>| {
            crate::vault::tidy::supersede::linked(vault, path, before, p.fields.clone(), older)
        };
        let mut refused = None;
        let (fields, older) = match linked(p.item.supersedes.as_deref()) {
            Ok(linked) => linked,
            Err(failure) => {
                refused = Some(failure.message);
                linked(None).ok()?
            }
        };
        let same = matches!(p.covering, Coverage::Duplicate(_))
            || older.is_none()
                && previous
                    .as_ref()
                    .is_some_and(|(f, b)| b == body && crate::vault::save::own_fields(f) == fields);
        if !same {
            let text = crate::vault::save::write_note_text(vault, path, before, fields, body, ms)?;
            if let Some(older) = older {
                older.retire(vault, path, ms)?;
            }
            if before.is_none() {
                crate::vault::save::add_to_index(
                    vault,
                    &format!("[[{}]]", path.strip_suffix(".md")?),
                    &p.title,
                )?;
            }
            versions.push((path.clone(), crate::shared::hash::sha256(text.as_bytes())));
        }
        let mut item = Map::new();
        item.insert(
            "kind".into(),
            json!(if p.item.decision { "decision" } else { "note" }),
        );
        item.insert("title".into(), json!(p.title));
        item.insert("path".into(), json!(path));
        item.insert("changed".into(), json!(!same));
        if let Some(older) = &p.item.supersedes {
            let older = crate::vault::tidy::supersede::note_path(older);
            item.insert("supersedes".into(), json!(older));
        }
        if let Some(why) = refused {
            item.insert("refused".into(), json!(why));
        }
        if let Some(pr) = &p.item.probabilities {
            item.insert("probabilities".into(), Value::Object(pr.clone()));
        }
        if let Some(c) = &p.item.confidence {
            item.insert("confidence".into(), c.clone());
        }
        items.push(Value::Object(item));
    }
    Some(Ok((versions, items)))
}

/// `captureFailed` of a claim whose run never started: the record `failed` with why, and a
/// failed `capture` receipt.
pub fn failed(dir: &str, config: &Value, profile: &str, about: &Record, code: &str, message: &str) {
    let Some(id) = about["id"].as_str() else {
        return;
    };
    let ms = crate::shared::state::now_ms();
    let capture =
        json!({"at": crate::shared::state::iso(ms), "state": "failed", "reason": message});
    let ctx_dir = Path::new(dir);
    let _ = crate::sessions::record::store::edit(ctx_dir, id, |r| {
        let current = r.get("capture").cloned().unwrap_or(Value::Null);
        let mut capture = capture.as_object().cloned().unwrap_or_default();
        if let Some(t) = current.get("through").filter(|t| *t != "") {
            capture.insert("through".into(), t.clone());
            if let Some(n) = current.get("throughCount") {
                capture.insert("throughCount".into(), n.clone());
            }
        }
        r.insert("capture".into(), ordered(&capture));
        true
    });
    let project = about["project"].as_str().unwrap_or_default();
    let secrets = crate::decisions::guardrail::secrets(Some(config)).unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "capture",
        summary: format!("Could not capture session {id} on {project}"),
        project: Some(project.to_string()),
        session: Some(id.to_string()),
        agent: about["agent"]
            .as_str()
            .filter(|a| *a != "terminal")
            .map(String::from),
        status: if code == "guardrail_blocked" {
            "blocked"
        } else {
            "failed"
        },
        inputs: json!({"session": id}),
        outputs: json!({"error": {"code": code, "message": crate::shared::text::redact::whole(message, &home, &secrets)}}),
        ..Default::default()
    };
    let vault = crate::receipts::write::vault_of(Some(config))
        .unwrap_or_else(|| Err("no receipt: the receipt could not be written".into()));
    let _ = crate::receipts::write::kept(
        vault,
        profile,
        &crate::cli::dispatch::argv().unwrap_or_default(),
        action,
    );
}

/// `landCapture` of vault-capture run `run` with its result `read`, under the vault lock unless
/// the caller holds it: the receipt (none when it saved nothing) and a warning.
pub fn land(
    ctx: &Ctx,
    run: &Record,
    read: &Record,
    locked: bool,
) -> (Option<Value>, Option<String>) {
    let id = run["id"].as_str().unwrap_or_default();
    let Some(about_id) = run.get("about").and_then(Value::as_str) else {
        return (
            None,
            Some(format!("run {id} is about no session: nothing captured")),
        );
    };
    let dir = Path::new(&ctx.sessions);
    let Some(Ok(Some(about))) = crate::sessions::record::store::find(dir, about_id) else {
        return (
            None,
            Some(format!("run {id}'s session is gone: nothing captured")),
        );
    };
    if settled(&about, id) {
        return (None, None);
    }
    let Some(vault) = ctx.config["vault"].as_str().map(Path::new) else {
        return (
            None,
            Some(format!(
                "session {about_id}'s capture saved no note: no vault"
            )),
        );
    };
    let project = about["project"].as_str().unwrap_or_default().to_string();
    let agent = about["agent"]
        .as_str()
        .filter(|a| *a != "terminal")
        .map(String::from);
    let ms = crate::shared::state::now_ms();
    let secrets = crate::decisions::guardrail::secrets(Some(&ctx.config)).unwrap_or_default();
    let items = if read["ok"] != true {
        let reason = read["reason"]
            .as_str()
            .unwrap_or("the vault-capture run failed");
        Err(Failure::internal(reason))
    } else {
        let output = crate::shared::text::redact::whole(
            read["output"].as_str().unwrap_or_default(),
            &ctx.home,
            &secrets,
        );
        crate::vault::capture::items::items(&output).map_err(Failure::internal)
    };
    let at = crate::shared::state::iso(ms);
    let work = || -> Result<(Vec<String>, Vec<Value>, bool), Failure> {
        let now = match crate::sessions::record::store::find(dir, about_id) {
            Some(Ok(now)) => now,
            _ => None,
        };
        if now.is_none_or(|n| settled(&n, id)) {
            return Ok((Vec::new(), Vec::new(), true));
        }
        let failed = |failure: Failure| {
            let capture =
                json!({"run": id, "at": at, "state": "failed", "reason": failure.message});
            settle(
                ctx,
                about_id,
                capture.as_object().cloned().unwrap_or_default(),
                None,
                &[],
            );
            Err(failure)
        };
        let planned = match items.and_then(|items| {
            plan(vault, &about, items, ms)
                .unwrap_or_else(|| Err(Failure::internal("the vault could not be read")))
        }) {
            Ok(p) => p,
            Err(f) => return failed(f),
        };
        match write(vault, &planned, ms) {
            Some(Ok((versions, items))) => {
                let notes = versions
                    .iter()
                    .map(|(path, _)| path.clone())
                    .collect::<Vec<_>>();
                let capture = json!({"run": id, "at": at, "state": "done", "notes": notes});
                settle(
                    ctx,
                    about_id,
                    capture.as_object().cloned().unwrap_or_default(),
                    Some(id),
                    &versions,
                );
                Ok((notes, items, false))
            }
            Some(Err(f)) => failed(f),
            None => failed(Failure::internal("the vault could not be written")),
        }
    };
    let landed = if locked {
        Some(work())
    } else {
        crate::vault::lock::under_lock(vault, || Some(work()))
    };
    let argv = crate::cli::dispatch::argv().unwrap_or_default();
    let action =
        |status: &'static str, summary: String, outputs: Value| crate::receipts::write::Action {
            kind_type: "action",
            kind: "capture",
            summary,
            project: Some(project.clone()),
            session: Some(about_id.to_string()),
            agent: agent.clone(),
            actor: Some(id.to_string()),
            status,
            inputs: json!({"session": about_id, "run": id}),
            outputs,
            ..Default::default()
        };
    let vault_for = || {
        crate::receipts::write::vault_of(Some(&ctx.config))
            .unwrap_or_else(|| Err("no receipt: the receipt could not be written".into()))
    };
    match landed {
        Some(Ok((notes, items, again))) => {
            if again || notes.is_empty() {
                return (None, None);
            }
            let plural = if notes.len() == 1 { "" } else { "s" };
            let summary = format!(
                "Captured {} note{plural} from session {about_id} on {project}: {}",
                notes.len(),
                notes.join(", ")
            );
            let outputs = json!({"notes": notes, "items": items, "target": notes[0]});
            let (receipt, warning) = crate::receipts::write::kept(
                vault_for(),
                &ctx.profile,
                &argv,
                action("", summary, outputs),
            );
            if let Some(path) = receipt["path"].as_str() {
                let _ = crate::sessions::record::store::edit(dir, about_id, |r| {
                    if let Some(Value::Object(c)) = r.get_mut("capture")
                        && c.get("run") == Some(&json!(id))
                    {
                        c.insert("receipt".into(), json!(path));
                        *c = ordered(c).as_object().cloned().unwrap_or_default();
                    }
                    true
                });
            }
            ((!receipt.is_null()).then_some(receipt), warning)
        }
        Some(Err(failure)) => {
            let message = crate::shared::text::redact::whole(&failure.message, &ctx.home, &secrets);
            let outputs = json!({"error": {"code": failure.code, "message": message}});
            let summary = format!("Could not capture session {about_id} on {project}");
            let _ = crate::receipts::write::kept(
                vault_for(),
                &ctx.profile,
                &argv,
                action("failed", summary, outputs),
            );
            (
                None,
                Some(format!(
                    "session {about_id}'s capture saved no note: {}",
                    failure.message
                )),
            )
        }
        None => (
            None,
            Some(format!(
                "session {about_id}'s capture saved no note: the vault lock was not taken"
            )),
        ),
    }
}
