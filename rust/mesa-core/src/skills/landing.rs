//! skills/landing.ts `landOutput` for a skill run's output: the note a session-summary run about a
//! session, or a project-brief run, becomes, once per run, with one vault-change receipt for a
//! changed note. Callers hold the vault lock; `ready` settles before the run starts that this port
//! reads everything the landing will.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;

/// Whose output lands: the run, as finishRun's `landed` names it.
pub struct Landed<'a> {
    pub run: &'a str,
    pub project: Option<&'a str>,
    pub about: Option<&'a str>,
    pub agent: Option<&'a str>,
    pub ended_at: &'a str,
    /// project-brief's registered repo path.
    pub repo: Option<String>,
}

/// `landingOf`: the note's `type` and path, when the skill's output lands for this run.
pub fn landing_of(
    skill: &str,
    about: Option<&str>,
    project: Option<&str>,
) -> Option<(&'static str, String)> {
    match skill {
        "session-summary" => Some(("session-summary", format!("wiki/sessions/{}.md", about?))),
        "project-brief" => Some(("project", format!("projects/{}.md", project?))),
        _ => None,
    }
}

/// Whether the landing at `path` in `vault` is this port's to write: a laid-out vault taking
/// Mesa's writes, a path with no link on the way, a note there and receipts shared/formats/yaml.rs reads.
pub fn ready(vault: &str, path: &str) -> Option<()> {
    vault_ready(vault)?;
    crate::vault::save::scope(vault, path)?.ok()?;
    crate::vault::save::existing(Path::new(vault), path).map(|_| ())
}

/// A laid-out vault that takes Mesa's writes, its receipts read here.
pub fn vault_ready(vault: &str) -> Option<()> {
    let root = Path::new(vault);
    (root.join("log.md").is_file() && crate::receipts::write::accepts_mesa_writes(root)?)
        .then_some(())?;
    crate::receipts::store::list(root).map(|_| ())
}

/// What a landing wrote: its note, its receipt (or null), and a warning.
pub struct Note {
    pub path: String,
    pub receipt: Value,
    pub warning: Option<String>,
}

/// `landOutput` of run `l`'s redacted `output` under the vault lock, at `ms`; `None` when it lands
/// nowhere or this port cannot read what it would, a thrown error as `Err`.
pub fn land_output(
    vault: &Path,
    profile: &str,
    argv: &[String],
    skill: &str,
    l: &Landed,
    output: &str,
    ms: i64,
) -> Option<Result<Note, Failure>> {
    let (kind, path) = landing_of(skill, l.about, l.project)?;
    if skill == "project-brief" && l.repo.is_none() {
        let message = format!(
            "registered repo path missing for {}",
            l.project.unwrap_or("undefined")
        );
        return Some(Err(Failure::internal(message)));
    }
    let receipts: Vec<_> = crate::receipts::store::list(vault)?
        .into_iter()
        .filter(|r| {
            l.project
                .is_none_or(|p| r.fields.get("project") == Some(&json!(p)))
        })
        .filter(|r| r.outputs.get("target") == Some(&json!(path)))
        .collect();
    let prior = receipts.iter().find(|r| {
        r.kind.as_deref() == Some("vault-change") && r.fields["inputs"]["run"] == json!(l.run)
    });
    if let Some(prior) = prior {
        crate::receipts::write::restore_log_line(vault, &prior.summary, &prior.path, ms)?;
        let receipt = json!({"id": prior.id, "path": prior.path});
        return Some(Ok(Note {
            path,
            receipt,
            warning: None,
        }));
    }
    let previous = crate::vault::save::existing(vault, &path)?;
    let before = previous.as_ref().map(|(f, _)| f);
    let text = |f: &Map<String, Value>, k: &str| f.get(k).and_then(Value::as_str).map(String::from);
    // The completion time orders a run's retries, the run id equal ones.
    let newer = before.is_some_and(|f| match (text(f, "endedAt"), text(f, "run")) {
        (Some(e), Some(r)) => format!("{e}:{r}") > format!("{}:{}", l.ended_at, l.run),
        _ => false,
    });
    let old_body = previous.as_ref().map(|(_, b)| b.as_str());
    let body = if skill == "project-brief" {
        match crate::skills::keep_sections::keep_sections(
            output,
            old_body.unwrap_or_default(),
            &path,
        ) {
            Ok(body) => body,
            Err(failure) => return Some(Err(failure)),
        }
    } else {
        format!("{}\n", crate::shared::formats::schema::js_trim(output))
    };
    let changed = !newer && old_body != Some(body.as_str());
    let mine = before.is_some_and(|f| text(f, "run").as_deref() == Some(l.run));
    if changed && !mine {
        if let Some(f) = before
            && let Err(failure) = crate::vault::save::refuse_locked(&vault.join(&path), f)
        {
            return Some(Err(failure));
        }
        let mut fields = Map::new();
        fields.insert("type".into(), json!(kind));
        if let Some(repo) = l.repo.as_ref().filter(|_| skill == "project-brief") {
            fields.insert("repo".into(), json!(repo));
        }
        if let Some(about) = l.about {
            fields.insert("session".into(), json!(about));
        }
        if let Some(project) = l.project {
            fields.insert("project".into(), json!(project));
        }
        fields.insert("run".into(), json!(l.run));
        fields.insert("endedAt".into(), json!(l.ended_at));
        crate::vault::save::write_note(vault, &path, before, fields, &body, ms)?;
    }
    if !changed && !mine {
        if let Some(latest) = receipts.first() {
            crate::receipts::write::restore_log_line(vault, &latest.summary, &latest.path, ms)?;
        }
        return Some(Ok(Note {
            path,
            receipt: Value::Null,
            warning: None,
        }));
    }
    let said = match skill {
        "session-summary" => match l.project {
            Some(p) => format!("Summarised session {} on {p}", l.about?),
            None => format!("Summarised session {}", l.about?),
        },
        _ => format!("Updated project brief for {}", l.project?),
    };
    let link = format!("[[{}]]", path.strip_suffix(".md")?);
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "vault-change",
        summary: format!("{said} in {link}"),
        project: l.project.map(String::from),
        session: l.about.map(String::from),
        agent: l.agent.map(String::from),
        actor: Some(l.run.to_owned()),
        inputs: json!({"skill": skill, "run": l.run, "target": path}),
        outputs: json!({"target": path, "link": link}),
        ..Default::default()
    };
    let (receipt, warning) =
        crate::receipts::write::kept(Ok(vault.to_path_buf()), profile, argv, action);
    Some(Ok(Note {
        path,
        receipt,
        warning,
    }))
}
