//! `mesa rm` (sessions/end/remove.ts `removeSession`, through lifecycle.ts `remove` and
//! `removeDescendants`): a session's record and files, with flags its worktrees and branches.
//! Every refusal, for every repository, comes before anything goes. A session receipt is kept by
//! no policy, so none is written.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::window::tmux::Failed;
use crate::shared::formats::js_json::truthy;

/// The flags: --force, --delete-worktree, --delete-branch.
#[derive(Clone, Copy)]
struct Flags {
    force: bool,
    worktree: bool,
    branch: bool,
}

/// What every removal reads before it acts: the sessions folder, the profile's other folders,
/// and the registry (`deps.profile()`, which loads the config first). `None` for the original.
struct Ctx {
    dir: std::path::PathBuf,
    events: String,
    logs: String,
    runs: String,
    costs: String,
    decisions: String,
    review_notes: String,
    registry: Vec<Value>,
}

impl Ctx {
    /// ctx.open() and the profile's paths and registry, or core's refusal as the answer.
    fn new(call: &Call) -> Result<Ctx, ExitCode> {
        let p = |k: &str| crate::profile::context::path_of(call, k);
        crate::profile::config::loaded(call)?;
        let registry =
            crate::receipts::record_scope::registry(call).map_err(|f| f.answer(call.json))?;
        Ok(Ctx {
            dir: p("sessions").into(),
            events: p("events"),
            logs: p("logs"),
            runs: p("runs"),
            costs: p("costs"),
            decisions: p("decisions"),
            review_notes: p("reviewNotes"),
            registry,
        })
    }

    /// `store.list()`, every record as a guard sees it, or the invalid_config of one that does
    /// not read.
    fn list(&self) -> Result<Vec<Value>, Failure> {
        Ok(crate::sessions::record::store::listed(&self.dir)?
            .into_iter()
            .map(Value::Object)
            .collect())
    }
}

/// lastOfReview: a review session, the last of its pull request's on its project, holding the
/// review worktree.
fn last_of_review(
    records: &[Value],
    holders: &std::collections::HashMap<String, String>,
    r: &Value,
) -> bool {
    let (Some(pr), Some(path)) = (r["review"].get("pr"), r["worktree"]["path"].as_str()) else {
        return false;
    };
    let others = records.iter().any(|o| {
        o["id"] != r["id"] && o["project"] == r["project"] && o["review"].get("pr") == Some(pr)
    });
    !others && holders.get(path).is_some_and(|h| r["id"] == h.as_str())
}

/// refuseRemoval: every repository's refusals, before anything goes; the held worktrees git
/// lists, whose registration rm clears when the folder is gone.
fn refuse(
    ctx: &Ctx,
    records: &[Value],
    id: &str,
    repos: &[(String, Value, String)],
    flags: Flags,
    drop_worktree: bool,
) -> Result<HashSet<String>, Failed> {
    let usage = |m: String| Err(Failed::new("usage", m));
    let mut registered = HashSet::new();
    for (project, worktree, repo) in repos {
        let path = worktree["path"].as_str().unwrap_or_default();
        let branch = worktree["branch"].as_str();
        let place = format!("{project}'s worktree at {path}");
        let at = crate::sessions::record::holders::real(path);
        let listed: Vec<_> = crate::worktrees::list::listing(repo)?
            .into_iter()
            .map(|mut w| {
                w.path = crate::sessions::record::holders::real(&w.path);
                w
            })
            .collect();
        let own = listed.iter().find(|w| w.path == at);
        if own.is_some() {
            registered.insert(path.to_owned());
        }
        if flags.branch && !drop_worktree && own.is_some_and(|w| w.branch.as_deref() == branch) {
            let b = branch.unwrap_or_default();
            return usage(format!(
                "{project}'s branch {b} is checked out in the session's worktree at {path}: pass --delete-worktree too"
            ));
        }
        if let Some(w) = listed
            .iter()
            .find(|w| w.branch.as_deref() == branch && w.path != at)
            .filter(|_| flags.branch)
        {
            let b = branch.unwrap_or_default();
            return usage(format!(
                "{project}'s branch {b} is checked out at {}",
                w.path
            ));
        }
        if !drop_worktree {
            continue;
        }
        if let Some(using) =
            crate::sessions::record::holders::checkout_holders(records, project, repo, &at)
                .into_iter()
                .find(|r| r["id"] != id)
        {
            let other = using["id"].as_str().unwrap_or_default();
            return usage(format!("session {other} still uses {place}; stop it first"));
        }
        if let Some(reason) = own.and_then(|w| w.locked.as_deref()) {
            let why = if reason.is_empty() {
                String::new()
            } else {
                format!(" ({reason})")
            };
            return usage(format!(
                "{place} is locked{why}: git worktree unlock {path} first"
            ));
        }
        if flags.force || !Path::new(path).exists() {
            continue;
        }
        // hasSubmodules: git keeps a submodule's data in the worktree's `modules`.
        let modules =
            crate::git::command::command(path, &["rev-parse", "--git-path", "modules"], 5)?;
        if modules.ok
            && Path::new(path)
                .join(crate::shared::formats::schema::js_trim(&modules.stdout))
                .exists()
        {
            return usage(format!(
                "{place} has submodules: pass --force to remove it with their git data"
            ));
        }
        // readGitStatus: its checkout resolved, then git's status of it.
        let at = crate::git::command::resolve_checkout(&ctx.registry, project, Some(path))?;
        let status = crate::git::command::command(
            &at,
            &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
            5,
        )?;
        if !status.ok {
            let detail = status.detail().unwrap_or_default();
            return usage(format!("cannot read Git status: {detail}"));
        }
        if !status.stdout.is_empty() {
            return usage(format!(
                "{place} has changes or untracked files: commit or remove them, or pass --force"
            ));
        }
    }
    Ok(registered)
}

/// stopClaudeBackground: `claude stop <id>`; one Claude no longer knows is stopped already.
fn stop_background(id: &str) -> Result<(), Failed> {
    let ran = crate::shared::process::run("claude", &["stop", id], 20).ok_or_else(|| {
        Failed::new(
            "agent_unavailable",
            "Claude background stop failed: claude did not answer",
        )
    })?;
    let detail = ran.detail().unwrap_or_default();
    if ran.ok || detail.contains(&format!("No job matching '{id}'")) {
        return Ok(());
    }
    Err(Failed::new(
        "agent_unavailable",
        format!("Claude background stop failed: {detail}"),
    ))
}

/// `removeSession`: what went, or the refusal or failure, in core's words.
fn remove(call: &Call, ctx: &Ctx, id: &str, flags: Flags) -> Result<Value, Failed> {
    let dir = &ctx.dir;
    let r = Value::Object(crate::sessions::record::store::record(dir, id)?);
    let usage = |m: String| Err(Failed::new("usage", m));
    let needs = truthy(&r["review"]) || flags.worktree || flags.branch;
    let records = if needs { ctx.list()? } else { Vec::new() };
    let holders = crate::sessions::record::holders::worktree_holders(&records);
    let drop_worktree = flags.worktree || last_of_review(&records, &holders, &r);
    if r["lastState"]["state"] == "queued" {
        return usage(format!(
            "session {id} is queued: mesa stop {id} cancels it first"
        ));
    }
    let pane = crate::sessions::window::tmux::found_window(call, &r)?;
    let background = r["backgroundId"]
        .as_str()
        .filter(|b| !b.is_empty() && !truthy(&r["endedAt"]));
    if background.is_some() && !flags.force {
        return usage(format!(
            "session {id} may still run in Claude's background: mesa stop {id} first"
        ));
    }
    if pane.as_ref().is_some_and(|p| p["dead"] != true) && !flags.force {
        return usage(format!(
            "session {id} is live: mesa stop {id} first, or pass --force to close its window"
        ));
    }
    let held = if drop_worktree || flags.branch {
        crate::sessions::record::holders::held(&r)
    } else {
        Vec::new()
    };
    if (drop_worktree || flags.branch) && held.is_empty() {
        return usage(format!("session {id} has no worktree or branch of its own"));
    }
    let kept = if held.is_empty() {
        Vec::new()
    } else {
        crate::sessions::record::holders::taken_over(&r, &holders)
    };
    let mut repos = Vec::new();
    for (project, worktree) in held {
        let path = worktree["path"].as_str().unwrap_or_default();
        if holders.get(path).is_some_and(|h| h == id) {
            let entry = ctx
                .registry
                .iter()
                .find(|e| e["name"] == project.as_str())
                .ok_or_else(|| {
                    Failed::new(
                        "not_found",
                        format!("no project named {project}; see mesa projects"),
                    )
                })?;
            let repo = entry["path"].as_str().unwrap_or_default().to_owned();
            repos.push((project, worktree, repo));
        }
    }
    let registered = refuse(ctx, &records, id, &repos, flags, drop_worktree)?;
    // The worker record is the delivery receipt until settlement writes the task transition.
    if r["events"].as_array().is_some_and(|events| {
        events
            .iter()
            .any(|e| e["type"] == "send" && e["task"].is_string())
    }) {
        let tasks = crate::profile::context::path_of(call, "tasks");
        if Path::new(&tasks).exists() {
            crate::tasks::commands::change(call, Path::new(&tasks), |tasks, gates| {
                Ok((tasks, gates, ()))
            })?;
        }
    }
    let mut removed = Map::new();
    removed.insert("id".into(), json!(id));
    removed.insert("project".into(), r["project"].clone());
    removed.insert("record".into(), json!(true));
    for k in ["events", "outputLog", "runOutput", "window"] {
        removed.insert(k.into(), json!(false));
    }
    if let Some(b) = background {
        stop_background(b)?;
    }
    if pane.is_some() {
        let socket = crate::sessions::window::tmux::socket(call)
            .ok_or_else(|| Failed::new("internal", "no profile"))?;
        let target = (
            r["tmux"]["session"].as_str().unwrap_or_default(),
            r["tmux"]["window"].as_str().unwrap_or_default(),
        );
        // killIfThere: a window gone since is the goal.
        match crate::sessions::window::tmux::on_window(&socket, target, "kill-window", &[]) {
            Err(failed) if failed.code != "not_found" => return Err(failed),
            _ => {}
        }
        removed.insert("window".into(), json!(true));
    }
    for (_, worktree, repo) in &repos {
        let path = worktree["path"].as_str().unwrap_or_default();
        let gone = !Path::new(path).exists();
        if drop_worktree && (!gone || registered.contains(path)) {
            let force = flags.force || gone;
            let args: Vec<&str> = ["worktree", "remove"]
                .into_iter()
                .chain(force.then_some("--force"))
                .chain(["--end-of-options", path])
                .collect();
            crate::git::command::must(
                repo,
                &args,
                &format!("cannot remove the worktree {path}"),
                60,
            )?;
        }
    }
    for (_, worktree, repo) in repos.iter().filter(|_| flags.branch) {
        let branch = worktree["branch"].as_str().unwrap_or_default();
        let reference = format!("refs/heads/{branch}");
        if crate::git::command::command(repo, &["show-ref", "--verify", "--quiet", &reference], 5)?
            .ok
        {
            let why = format!("cannot delete branch {branch}");
            crate::git::command::must(
                repo,
                &["branch", "-D", "--end-of-options", branch],
                &why,
                5,
            )?;
        }
    }
    let mut additional = Vec::new();
    for (project, worktree, _) in &repos {
        let mut gone = Map::new();
        if drop_worktree {
            gone.insert("worktree".into(), worktree["path"].clone());
        }
        if flags.branch {
            gone.insert("branch".into(), worktree["branch"].clone());
        }
        if worktree["path"] == r["worktree"]["path"] {
            removed.extend(gone);
        } else {
            let mut item = Map::new();
            item.insert("project".into(), json!(project));
            item.extend(gone);
            additional.push(Value::Object(item));
        }
    }
    if !additional.is_empty() {
        removed.insert("additional".into(), Value::Array(additional));
    }
    if !kept.is_empty() {
        removed.insert("kept".into(), Value::Array(kept));
    }
    let gone = |file: String| {
        let there = Path::new(&file).exists();
        let _ = std::fs::remove_file(&file);
        there
    };
    removed.insert(
        "events".into(),
        json!(gone(format!("{}/{id}.jsonl", ctx.events))),
    );
    removed.insert(
        "outputLog".into(),
        json!(gone(format!("{}/{id}.log", ctx.logs))),
    );
    gone(format!("{}/{id}.agy.log", ctx.logs));
    removed.insert(
        "runOutput".into(),
        json!(gone(format!("{}/{id}.json", ctx.runs))),
    );
    gone(format!("{}/{id}.input", ctx.runs));
    gone(format!("{}/{id}.json", ctx.costs));
    gone(format!("{}/{id}.json", ctx.decisions));
    gone(format!("{}/{id}.json", ctx.review_notes));
    if let Some(record) = r.as_object() {
        crate::sessions::share::opening::files::forget(call, dir, record);
    }
    crate::sessions::record::store::remove(dir, id).ok_or_else(|| {
        let lock = dir.join(format!("{id}.json.lock"));
        Failed::new("locked", format!("session {id} is locked by another mesa process ({}); retry, or delete that file if no mesa is running", lock.display()))
    })?;
    removed.insert("receipt".into(), Value::Null);
    Ok(Value::Object(removed))
}

fn flags(call: &Call) -> Flags {
    Flags {
        force: call.values.given("force"),
        worktree: call.values.given("delete-worktree"),
        branch: call.values.given("delete-branch"),
    }
}

/// The CLI's line for what went.
fn said(r: &Value) -> String {
    let s = |k: &str| r[k].as_str().map(str::to_owned);
    let mut also: Vec<String> = [
        ("window", "its window"),
        ("events", "its hook log"),
        ("outputLog", "its output log"),
        ("runOutput", "its run output"),
    ]
    .iter()
    .filter(|(k, _)| r[*k] == true)
    .map(|(_, t)| (*t).to_owned())
    .collect();
    also.extend(s("worktree").map(|w| format!("worktree {w}")));
    also.extend(s("branch").map(|b| format!("branch {b}")));
    for a in r["additional"].as_array().into_iter().flatten() {
        let project = a["project"].as_str().unwrap_or_default();
        also.extend(
            a["worktree"]
                .as_str()
                .map(|w| format!("{project}'s worktree {w}")),
        );
        also.extend(
            a["branch"]
                .as_str()
                .map(|b| format!("{project}'s branch {b}")),
        );
    }
    let id = r["id"].as_str().unwrap_or_default();
    let mut parts = vec![if also.is_empty() {
        format!("removed {id}")
    } else {
        format!("removed {id}, with {}", also.join(", "))
    }];
    for k in r["kept"].as_array().into_iter().flatten() {
        let (w, h) = (
            k["worktree"].as_str().unwrap_or_default(),
            k["holder"].as_str().unwrap_or_default(),
        );
        parts.push(format!("kept {w}, session {h}'s now"));
    }
    parts.join("; ")
}

/// `mesa rm <session>`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let id = call.arg("session");
    let ctx = match Ctx::new(call) {
        Ok(ctx) => ctx,
        Err(code) => return Some(code),
    };
    let given = flags(call);
    Some(match remove(call, &ctx, id, given) {
        Ok(removed) => crate::cli::output::say_data(call.json, &removed, &said(&removed)),
        Err(failed) => failed.print(call.json),
    })
}

/// `removeDescendants`: the confirmed subtree removed, children first; the worktree flags only
/// for a session that holds one.
pub fn descendants(call: &Call, expected: &str) -> Option<ExitCode> {
    let id = call.arg("session");
    let ctx = match Ctx::new(call) {
        Ok(ctx) => ctx,
        Err(code) => return Some(code),
    };
    // descendantOrder reads every record: one that does not read is store.list's throw.
    let ordered = match crate::sessions::end::descendants::order(&ctx.dir, id) {
        Some(ordered) => ordered,
        None => {
            let failure = ctx.list().err().unwrap_or_else(|| {
                Failure::new("invalid_config", "a session record does not read")
            });
            return Some(failure.answer(call.json));
        }
    };
    if ordered.is_empty() {
        return Some(crate::cli::output::fail(
            call.json,
            "not_found",
            &format!("no session {id}"),
        ));
    }
    let given = flags(call);
    let step = |r: &Value| {
        let holds = !crate::sessions::record::holders::held(r).is_empty();
        let item = Flags {
            force: given.force,
            worktree: holds && given.worktree,
            branch: holds && given.branch,
        };
        let sid = r["id"].as_str().unwrap_or_default();
        remove(call, &ctx, sid, item)
    };
    Some(crate::sessions::end::descendants::apply(
        call.json,
        id,
        &ordered,
        expected,
        step,
        |_| "removed".to_owned(),
    ))
}
