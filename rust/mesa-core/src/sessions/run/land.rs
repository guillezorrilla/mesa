//! What a run's end records (sessions/run/land.ts `finishRun`): its output as the vault note its
//! skill lands (skills/landing.rs), or a vault-capture run's as its session's capture (vault/capture/land.rs), then the receipt its start wrote, finished (session-receipt.ts `markRunEnded`,
//! sessions/end/receipt.rs).

use serde_json::{Map, Value, json};

use crate::sessions::end::receipt::Opening;
use crate::sessions::run::end::Ended;
use crate::sessions::start::launch::Ctx;

/// `finishRun` of `run` with its result `read`: its `opening` receipt finished, under the vault
/// lock unless the caller holds it (`locked`).
pub fn finish(
    ctx: &Ctx,
    runs: &str,
    run: &Map<String, Value>,
    read: Map<String, Value>,
    opening: Option<&Opening>,
    locked: bool,
) -> Ended {
    let (mut read, receipt, unlanded) = land(ctx, run, read, locked);
    if let Some(note) = &unlanded.0 {
        read.insert("note".into(), json!(note));
    }
    let warning = opening.and_then(|o| {
        let mark = || mark_ended(ctx, runs, run, &read, o);
        let marked = if locked {
            mark()
        } else {
            crate::vault::daily::under_lock(&o.vault, mark)
        };
        marked.is_none().then(|| {
            let id = run["id"].as_str().unwrap_or_default();
            format!("run {id}'s receipt not finished: the receipt could not be written")
        })
    });
    Ended {
        result: read,
        receipt,
        warning: crate::sessions::start::launch::join_warnings(unlanded.1, warning),
    }
}

/// `skillOfRun`: the skill a run's goal (`/<skill>` or `$<skill>`) names.
pub fn skill_of(run: &Map<String, Value>) -> Option<&str> {
    run.get("goal")?
        .as_str()?
        .strip_prefix(['/', '$'])
        .and_then(|s| s.split(char::is_whitespace).next())
        .filter(|s| !s.is_empty())
}

/// finishRun's landing of an ok run's redacted output (landOutput): the result, the landing's
/// receipt, then the note's path and the warning when it was not written.
#[allow(clippy::type_complexity)]
fn land(
    ctx: &Ctx,
    run: &Map<String, Value>,
    read: Map<String, Value>,
    locked: bool,
) -> (
    Map<String, Value>,
    Option<Value>,
    (Option<String>, Option<String>),
) {
    let none = (None, (None, None));
    let text = |k: &str| run.get(k).and_then(Value::as_str);
    let (Some(skill), Some(id), Some(vault)) =
        (skill_of(run), text("id"), ctx.config["vault"].as_str())
    else {
        return (read, none.0, none.1);
    };
    if skill == "vault-capture" && text("about").is_some() {
        let (receipt, warning) = crate::vault::capture::land::land(ctx, run, &read, locked);
        return (read, receipt, (None, warning));
    }
    if read["ok"] != true
        || crate::skills::landing::landing_of(skill, text("about"), text("project")).is_none()
    {
        return (read, none.0, none.1);
    }
    let repo = || {
        let project = text("project")?;
        crate::projects::registry::registry(std::path::Path::new(&ctx.registry))?
            .into_iter()
            .find(|p| p["name"] == project)
            .and_then(|p| p["path"].as_str().map(String::from))
    };
    let landed = crate::skills::landing::Landed {
        run: id,
        project: text("project"),
        about: text("about"),
        agent: text("agent").filter(|a| *a != "terminal"),
        ended_at: text("endedAt").or(text("startedAt")).unwrap_or_default(),
        repo: (skill == "project-brief").then(repo).flatten(),
    };
    let secrets = crate::decisions::guardrail::secrets(Some(&ctx.config)).unwrap_or_default();
    let output = crate::shared::text::redact::whole(
        read["output"].as_str().unwrap_or_default(),
        &ctx.home,
        &secrets,
    );
    let vault = std::path::Path::new(vault);
    let write = || {
        let argv = crate::cli::dispatch::argv()?;
        let now = crate::shared::state::now_ms();
        crate::skills::landing::land_output(
            vault,
            &ctx.profile,
            &argv,
            skill,
            &landed,
            &output,
            now,
        )
    };
    let landed = if locked {
        write()
    } else {
        crate::vault::daily::under_lock(vault, write)
    };
    let not_written = |why: &str| format!("run {id}'s output not written to the vault: {why}");
    match landed {
        Some(Ok(note)) => {
            let receipt = (!note.receipt.is_null()).then_some(note.receipt);
            (read, receipt, (Some(note.path), note.warning))
        }
        Some(Err(failure)) => (read, None, (None, Some(not_written(&failure.message)))),
        None => (
            read,
            None,
            (None, Some(not_written("the vault could not be read"))),
        ),
    }
}

/// `markRunEnded`: the receipt ended, `ok` or `failed` as the result is, its list price, and as
/// outputs the run's last state and event counts (`endOf`), conversation, duration, where its
/// result is (the home folder as ~), and why it is not ok.
fn mark_ended(
    ctx: &Ctx,
    runs: &str,
    run: &Map<String, Value>,
    r: &Map<String, Value>,
    o: &Opening,
) -> Option<()> {
    let secrets = crate::decisions::guardrail::secrets(Some(&ctx.config))?;
    let redact = |t: &str| json!(crate::shared::text::redact::whole(t, &ctx.home, &secrets));
    let (_, mut outputs) = crate::sessions::end::receipt::end_of(run);
    outputs.insert("agentSessionId".into(), r["agentSessionId"].clone());
    outputs.insert("durationMs".into(), r["durationMs"].clone());
    if let Some(usage) = r.get("usage") {
        outputs.insert("usage".into(), usage.clone());
    }
    let id = run["id"].as_str()?;
    outputs.insert(
        "output".into(),
        redact(&crate::agents::reading::run_result::output_file(runs, id)),
    );
    if let Some(reason) = r
        .get("reason")
        .filter(|v| crate::shared::formats::js_json::units(v).is_some())
    {
        let redacted = crate::shared::text::redact::whole_js(reason, &ctx.home, &secrets);
        outputs.insert("reason".into(), redacted);
    }
    if let Some(note) = r.get("note") {
        outputs.insert("note".into(), note.clone());
    }
    let status = if r["ok"] == true { "ok" } else { "failed" };
    let ended = run.get("endedAt")?.as_str()?;
    crate::sessions::end::receipt::update(o, ended, status, r.get("costUsd").cloned(), outputs)
}
