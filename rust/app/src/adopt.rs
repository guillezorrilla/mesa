//! `mesa adopt` (sessions/start/adopt.ts `adoptSession`, the service's `adopt`, the CLI's
//! commands/adopt.ts): a Claude Code or Codex conversation Mesa did not start, found live or on
//! disk, recorded as an adopted session of the project its folder is in, and, unless
//! `--no-resume`, reopened in a Mesa window.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::launch::Ctx;
use crate::native_history::{codex_home, env_dir, file_head};
use crate::output::Failure;

/// ADOPTION_WARNING.
const WARNING: &str =
    "end the session in its original terminal first: both hold the same transcript";

/// Past the config and the id's shape (opened.rs).
pub fn answer(call: &Call, config: Value) -> Option<ExitCode> {
    Some(adopted(call, config).unwrap_or_else(|f| f.answer(call.json)))
}

/// What adopting could not settle on its own (a listing, a transcript or a start that does not
/// answer as core expects).
fn unsure(what: &str) -> Failure {
    Failure::internal(format!("mesa adopt could not read {what}"))
}

/// `adoptSession` and the CLI's answer.
fn adopted(call: &Call, config: Value) -> Result<ExitCode, Failure> {
    let json = call.json;
    let id = call.arg("agentSessionId");
    let asked = call.values.value("project");
    let raw_name = call.values.value("name");
    let no_resume = call.values.given("no-resume");
    // sessionName: a given name must hold more than whitespace.
    let given = match raw_name.map(crate::schema::js_trim) {
        Some("") => return Err(Failure::new("usage", "the name is empty")),
        other => other,
    };
    let ctx = Ctx::new(call, config).ok_or_else(|| unsure("the profile"))?;
    let adopt = Adopt {
        id,
        project: asked,
        name: given.map(|n| Some(n.to_owned())),
        no_resume,
        ran: None,
    };
    let (record, project, warning) = adopt_session(call, &ctx, adopt)?;
    let (receipt, warning) = if no_resume {
        (Value::Null, warning)
    } else {
        let inputs = |_: Option<&str>| {
            let mut inputs = Map::new();
            inputs.insert("agentSessionId".into(), json!(id));
            if let Some(p) = asked {
                inputs.insert("project".into(), json!(p));
            }
            if let Some(n) = raw_name {
                inputs.insert("name".into(), json!(n));
            }
            inputs
        };
        let mut outputs = Map::new();
        outputs.insert("window".into(), record["tmux"]["window"].clone());
        outputs.insert("resumed".into(), json!(true));
        if let Some(cwd) = record.get("cwd") {
            outputs.insert("cwd".into(), cwd.clone());
        }
        let summary = format!(
            "Adopted {} session {id} as {} on {project}",
            record["agent"].as_str().unwrap_or_default(),
            record["id"].as_str().unwrap_or_default()
        );
        let (receipt, unkept) = crate::open_session::guardrail_receipt(
            &ctx,
            &record,
            None,
            record["agent"].as_str(),
            None,
            &inputs,
            outputs,
            summary,
        )
        .unwrap_or((
            Value::Null,
            Some("no receipt: the receipt could not be written".into()),
        ));
        (receipt, crate::launch::join_warnings(warning, unkept))
    };
    let done = if no_resume {
        "recorded"
    } else {
        "resumed in its window"
    };
    let text = format!(
        "{}: adopted on {project}, {done}",
        record["id"].as_str().unwrap_or_default()
    );
    let mut data = record;
    data.insert("receipt".into(), receipt);
    let text = match &warning {
        Some(w) => {
            data.insert("warning".into(), json!(w));
            format!("{text}\nwarning: {w}")
        }
        None => text,
    };
    Ok(crate::output::say_data(json, &Value::Object(data), &text))
}

/// What `adoptSession` is asked: the native id, the project asked for, the name (`None` to read
/// its native one, `Some(None)` for none), whether to only record it, and where it ran when the
/// caller read that already.
pub(crate) struct Adopt<'a> {
    pub id: &'a str,
    pub project: Option<&'a str>,
    pub name: Option<Option<String>>,
    pub no_resume: bool,
    pub ran: Option<(&'static str, String)>,
}

/// An adoption: the record, its project, and the adoption warning.
pub(crate) type Adopted = (Map<String, Value>, String, Option<String>);

/// adopt.ts `adoptSession`: the conversation recorded as an adopted session of the project its
/// folder is in and, unless `no_resume`, reopened in a Mesa window; the record, its project and
/// the adoption warning, or core's refusal.
pub(crate) fn adopt_session(call: &Call, ctx: &Ctx, a: Adopt) -> Result<Adopted, Failure> {
    let id = a.id;
    let records = crate::records::listed(Path::new(&ctx.sessions))?;
    if let Some(held) = records
        .iter()
        .rfind(|r| r.get("agentSessionId").is_some_and(|s| s == id))
    {
        let held = held["id"].as_str().unwrap_or_default();
        let message = format!("Mesa has {id} already, as session {held}");
        return Err(Failure::new("usage", message));
    }
    let elsewhere =
        crate::native_history::elsewhere(call).ok_or_else(|| unsure("the other profiles"))?;
    if elsewhere.iter().any(|e| e == id) {
        let message = format!("another profile's session has {id} already");
        return Err(Failure::new("usage", message));
    }
    let home = ctx.home.clone();
    let ran = match a.ran {
        Some(ran) => Some(ran),
        None => {
            let listed = crate::discover::listing(&home, crate::state::now_ms())
                .ok_or_else(|| unsure("the live agent sessions"))?;
            match listed.into_iter().find(|l| l.id == id) {
                Some(live) => Some((live.agent, live.cwd)),
                None => {
                    conversation(&home, id).ok_or_else(|| unsure(&format!("conversation {id}")))?
                }
            }
        }
    };
    let Some((agent, cwd)) = ran else {
        let claude = env_dir("CLAUDE_CONFIG_DIR", &home, ".claude").join("projects");
        let codex = codex_home(&home).join("sessions");
        let message = format!(
            "no Claude Code or Codex session {id}, live or in {}, {}",
            claude.display(),
            codex.display()
        );
        return Err(Failure::new("not_found", message));
    };
    let name = match a.name {
        Some(name) => name,
        None => native_name(&home, agent, id)
            .ok_or_else(|| unsure(&format!("conversation {id}'s name")))?,
    };
    let registry =
        crate::projects::registry_read(Path::new(&crate::profile::path_of(call, "registry")))?;
    let found = project_of(&cwd, &registry);
    if let (Some(found), Some(asked)) = (found, a.project)
        && asked != found
    {
        let message = format!(
            "session {id} ran in {cwd}, in project {found}: drop --project, or pass --project {found}"
        );
        return Err(Failure::new("usage", message));
    }
    let Some(project) = found.or(a.project) else {
        let message = format!("no registered project holds {cwd}: register it, or pass --project");
        return Err(Failure::new("not_found", message));
    };
    let Some(entry) = registry.iter().find(|e| e["name"] == project) else {
        let message = format!("no project named {project}; see mesa projects");
        return Err(Failure::new("not_found", message));
    };
    // RegistrySchema gives every entry its path.
    let dir = entry["path"].as_str().unwrap_or_default().to_owned();
    let mut fields = Map::new();
    fields.insert("project".into(), json!(project));
    fields.insert("agent".into(), json!(agent));
    fields.insert("agentSessionId".into(), json!(id));
    fields.insert("adopted".into(), json!(true));
    if cwd != dir {
        fields.insert("cwd".into(), json!(cwd));
    }
    if let Some(name) = &name {
        fields.insert("name".into(), json!(name));
    }
    if a.no_resume {
        let record = crate::launch::create_record(ctx, fields)
            .ok_or_else(|| unsure("the new session's record"))?;
        return Ok((record, project.to_owned(), Some(WARNING.to_owned())));
    }
    if let Some(why) = crate::open_session::probe(agent) {
        return Err(Failure::new("agent_unavailable", why));
    }
    let launch = crate::agent_command::Launch {
        defaults: &ctx.config["agents"],
        model: None,
        effort: None,
    };
    let flags: String = crate::agent_command::launch_flags(agent, &launch, None, &[])
        .iter()
        .map(|f| format!(" {}", crate::agent_command::plain_word(f)))
        .collect();
    let line = if agent == "claude" {
        let allow = crate::process::shell_word(&crate::agent_command::claude_mesa_allow());
        format!("claude --resume {id}{flags} {allow}")
    } else {
        format!(
            "codex -c mesa.embedded=true{flags} resume {} -C {}",
            crate::process::shell_word(id),
            crate::process::shell_word(&cwd)
        )
    };
    let command = |_: &Map<String, Value>| Some(line.clone());
    let start = crate::launch::Start {
        carried: Vec::new(),
        additional: Vec::new(),
        worktree: None,
        project: Some(&dir),
        skills: Some(
            crate::skills::linker(call, project)
                .ok_or_else(|| unsure(&format!("project {project}'s skills")))?,
        ),
        codex_untrusted: crate::open_session::codex_untrusted(ctx, agent)
            .ok_or_else(|| unsure("Codex's hooks"))?,
        command: &command,
        in_place: false,
    };
    let (record, warning) = crate::launch::launch(ctx, fields, &start)
        .ok_or_else(|| unsure("the new session's start"))?
        .map_err(|(code, message)| Failure::new(code, message))?;
    let warning = crate::launch::join_warnings(Some(WARNING.to_owned()), warning);
    Ok((record, project.to_owned(), warning))
}

/// nativeConversation: the agent whose transcripts hold conversation `id` and the folder it ran
/// in, Claude Code's first; `Some(None)` when on disk nowhere, `None` when unsure.
pub(crate) fn conversation(home: &str, id: &str) -> Option<Option<(&'static str, String)>> {
    if let Some(file) = crate::conversation_search::transcript(home, "claude", id)? {
        let head = file_head(&file, 1 << 20, |h| {
            crate::native_history::cwd_of(h) != Some(None)
        });
        if let Ok(head) = head
            && let Some(cwd) = crate::native_history::cwd_of(&head)?
        {
            return Some(Some(("claude", crate::native_history::plain(Some(cwd))??)));
        }
    }
    let Some(file) = crate::conversation_search::transcript(home, "codex", id)? else {
        return Some(None);
    };
    let Ok(head) = file_head(&file, 256 << 10, |h| h.contains('\n')) else {
        return Some(None);
    };
    let first = head.split('\n').next().unwrap_or_default();
    match crate::native_history::thread_of(first)?.filter(|(thread, _)| thread == id) {
        Some((_, cwd)) => Some(Some(("codex", crate::native_history::plain(Some(cwd))??))),
        None => Some(None),
    }
}

/// nativeName: the conversation's name as its agent shows it; `None` when unsure.
fn native_name(home: &str, agent: &str, id: &str) -> Option<Option<String>> {
    if agent == "claude" {
        return match crate::conversation_search::transcript(home, "claude", id)? {
            Some(file) => crate::native_history::plain(crate::native_history::claude_name(&file)?),
            None => Some(None),
        };
    }
    crate::native_history::plain(crate::native_history::codex_name(
        &codex_home(home).join("session_index.jsonl"),
        id,
    )?)
}

/// projectOf: the innermost registered project holding `cwd`, else the one named like its folder.
pub(crate) fn project_of<'a>(cwd: &str, registry: &'a [Value]) -> Option<&'a str> {
    let inside = registry
        .iter()
        .filter_map(|e| Some((e["name"].as_str()?, e["path"].as_str()?)))
        .filter(|(_, path)| cwd == *path || cwd.starts_with(&format!("{path}/")))
        .fold(None::<(&str, &str)>, |best, e| match best {
            Some(b) if b.1.len() >= e.1.len() => Some(b),
            _ => Some(e),
        });
    let base = cwd.rsplit('/').next().unwrap_or(cwd);
    inside.map(|(name, _)| name).or_else(|| {
        registry
            .iter()
            .filter_map(|e| e["name"].as_str())
            .find(|n| *n == base)
    })
}
