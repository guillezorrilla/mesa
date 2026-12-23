//! `vault save summary` (session-writes.ts `saveSummary`): a session's own summary lands at
//! `wiki/sessions/<id>.md` as skills/landing.ts `landOutput` lands one with no run: the
//! person's note refused, a changed text written with one vault-change receipt, the same text
//! settled (its lost log line back, or the entry an interrupted save left out).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::fail;
use crate::vault::save::{Redactor, existing, record_change, refuse_foreign, saved, write_note};

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(save(call).unwrap_or_else(|code| code))
}

/// `saveSummary`: the answer, or the error that ends it. What the shared save helpers leave
/// (`None`) is an internal error naming the step.
fn save(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let lost = |what: &str| {
        fail(
            json,
            "internal",
            &format!("could not save the summary: {what}"),
        )
    };
    let piped = crate::vault::save::given_text(call);
    crate::vault::save::writable(json)?;
    let whom = crate::vault::save::save_scope(call, None, call.values.value("session"))
        .ok_or_else(|| lost("its session does not read"))??;
    let Some(about) = whom.session_id() else {
        let message = "pass --session, or save it from that session";
        return Ok(crate::cli::output::usage_error(json, message));
    };
    // configIfAny: the key values to redact, none when the profile has no config yet.
    let file = crate::profile::context::path_of(call, "config");
    let config = crate::profile::config::read(Path::new(&file)).map_err(|f| f.answer(json))?;
    let r = Redactor::of(&config.unwrap_or(Value::Null));
    let (summary, argv) =
        crate::vault::save::text_of(call, piped.as_deref(), "summary", whom.actor.as_ref(), &r)
            .ok_or_else(|| lost("its text does not read"))??;
    let config = crate::profile::config::loaded(call)?;
    let vault = Path::new(config["vault"].as_str().unwrap_or_default());
    crate::vault::daily::require_log(json, vault)
        .ok_or_else(|| lost("log.md is not a plain file"))??;
    let profile = crate::profile::context::current(call);
    let path = format!("wiki/sessions/{about}.md");
    // vaultFile: a path out of the vault's scope is usage, saying why.
    match crate::vault::scope::out_of_scope(&vault.to_string_lossy(), &path) {
        Some((None, _)) => {}
        Some((Some(why), _)) => {
            return Err(fail(json, "usage", &format!("vault path {path} is {why}")));
        }
        None => return Err(lost("the vault's path does not resolve")),
    }
    let lock = vault.join(".mesa").join("lock");
    crate::vault::daily::under_lock(vault, || {
        Some((|| {
            let previous = existing(vault, &path).ok_or_else(|| lost("the note does not read"))?;
            if let Some((fields, _)) = &previous {
                refuse_foreign(&vault.join(&path), fields).map_err(|f| f.answer(json))?;
            }
            let body = format!("{}\n", crate::shared::formats::schema::js_trim(&summary));
            let changed = previous.as_ref().is_none_or(|(_, b)| *b != body);
            let now = crate::shared::state::now_ms();
            if changed {
                let mut fields = Map::new();
                fields.insert("type".into(), json!("session-summary"));
                fields.insert("session".into(), json!(about));
                if let Some(project) = &whom.project {
                    fields.insert("project".into(), json!(project));
                }
                let previous = previous.as_ref().map(|(f, _)| f);
                write_note(vault, &path, previous, fields, &body, now)
                    .ok_or_else(|| lost("the note was not written"))?;
            }
            let link = format!("[[wiki/sessions/{about}]]");
            let on = whom
                .project
                .as_ref()
                .map_or(String::new(), |p| format!(" on {p}"));
            let action = crate::receipts::write::Action {
                kind_type: "action",
                kind: "vault-change",
                summary: format!("Summarised session {about}{on} in {link}"),
                project: whom.project.clone(),
                session: Some(about.clone()),
                agent: whom.agent(),
                actor: whom.actor_id(),
                inputs: json!({"target": path}),
                outputs: json!({"target": path, "link": link}),
                ..Default::default()
            };
            if !changed {
                // settleUnchanged: the latest receipt naming the note gets its log line back.
                let receipts = crate::receipts::store::list(vault)
                    .ok_or_else(|| lost("its receipts do not read"))?;
                if let Some(latest) = receipts
                    .into_iter()
                    .find(|r| r.outputs.get("target") == Some(&json!(path)))
                {
                    crate::receipts::write::restore_log_line(
                        vault,
                        &latest.summary,
                        &latest.path,
                        now,
                    )
                    .ok_or_else(|| lost("log.md was not written"))?;
                    return Ok(saved(json, &path, (Value::Null, None), false));
                }
            }
            let recorded = record_change(vault, &profile, &argv, action, now)
                .ok_or_else(|| lost("its receipt was not written"))?;
            Ok(saved(json, &path, recorded, true))
        })())
    })
    .unwrap_or_else(|| {
        Err(crate::shared::state::locked_by("the vault", &lock, "vault").answer(json))
    })
}
