//! `vault save summary` (session-writes.ts `saveSummary`): a session's own summary lands at
//! `wiki/sessions/<id>.md` as skills/landing.ts `landOutput` lands one with no run: the
//! person's note refused, a changed text written with one vault-change receipt, the same text
//! settled (its lost log line back, or the entry an interrupted save left out).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::vault_save::{Redactor, existing, record_change, refuse_foreign, saved, write_note};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let piped = crate::vault_save::given_text(call);
    if let Err(code) = crate::vault_save::writable(json) {
        return Some(code);
    }
    let whom = match crate::vault_save::save_scope(call, None, call.values.value("session"))? {
        Ok(whom) => whom,
        Err(code) => return Some(code),
    };
    let Some(about) = whom.session_id() else {
        let message = "pass --session, or save it from that session";
        return Some(crate::output::usage_error(json, message));
    };
    // configIfAny: the key values to redact, none when the profile has no config yet.
    let file = crate::profile::path_of(call, "config");
    let r = Redactor::of(&crate::config::load(Path::new(&file))?.unwrap_or(Value::Null));
    let text =
        crate::vault_save::text_of(call, piped.as_deref(), "summary", whom.actor.as_ref(), &r)?;
    let (summary, argv) = match text {
        Ok(text) => text,
        Err(code) => return Some(code),
    };
    let config = match crate::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let vault = Path::new(config["vault"].as_str()?);
    if let Err(code) = crate::daily::require_log(json, vault)? {
        return Some(code);
    }
    let profile = crate::profile::current(call);
    let path = format!("wiki/sessions/{about}.md");
    crate::vault_save::scope(vault.to_str()?, &path)?.ok()?;
    crate::daily::under_lock(vault, || {
        let previous = existing(vault, &path)?;
        if let Some((fields, _)) = &previous
            && let Err(failure) = refuse_foreign(&vault.join(&path), fields)
        {
            return Some(failure.answer(json));
        }
        let body = format!("{}\n", crate::schema::js_trim(&summary));
        let changed = previous.as_ref().is_none_or(|(_, b)| *b != body);
        let now = crate::state::now_ms();
        if changed {
            let mut fields = Map::new();
            fields.insert("type".into(), json!("session-summary"));
            fields.insert("session".into(), json!(about));
            if let Some(project) = &whom.project {
                fields.insert("project".into(), json!(project));
            }
            write_note(
                vault,
                &path,
                previous.as_ref().map(|(f, _)| f),
                fields,
                &body,
                now,
            )?;
        }
        let link = format!("[[wiki/sessions/{about}]]");
        let on = whom
            .project
            .as_ref()
            .map_or(String::new(), |p| format!(" on {p}"));
        let action = crate::receipt_write::Action {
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
            if let Some(latest) = crate::receipts::list(vault)?
                .into_iter()
                .find(|r| r.outputs.get("target") == Some(&json!(path)))
            {
                crate::receipt_write::restore_log_line(vault, &latest.summary, &latest.path, now)?;
                return Some(saved(json, &path, (Value::Null, None), false));
            }
        }
        let recorded = record_change(vault, &profile, &argv, action, now)?;
        Some(saved(json, &path, recorded, true))
    })
}
