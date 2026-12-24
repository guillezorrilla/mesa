//! A session's start (sessions/service/lifecycle.ts `open` and `worker`, sessions/start/open.ts
//! `openSession`): its parent, the project and agent it starts with and their checks, the goal
//! fitted to one tmux command, then its launch (sessions/start/launch.rs) or, while the session it waits on runs,
//! its queued record; and its receipt, kept when the agent starts with its checks off.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::command::{self as agents, Launch};
use crate::agents::permission_modes;
use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::sessions::start::launch::{Ctx, GENERAL};

/// What `open` takes (OpenInput), as the CLI and workerOpen give it.
#[derive(Clone)]
pub struct Open<'a> {
    pub worker: bool,
    pub project: Option<&'a str>,
    pub general: bool,
    pub agent: Option<&'a str>,
    pub mode: Option<&'a str>,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub view: Option<&'a str>,
    pub goal: Option<String>,
    pub parent: Option<&'a str>,
    pub no_parent: bool,
    pub after: Option<&'a str>,
    /// Its own worktree on this branch (a named one is made in `open`).
    pub branch: Option<String>,
    pub base: Option<&'a str>,
    /// Claude's native background mode.
    pub background: bool,
    /// Its additional projects (--with).
    pub with: Vec<&'a str>,
    /// The imported item it starts from (mesa open --from).
    pub from: Option<Value>,
    /// This terminal attached to its window once it starts (mesa open --attach).
    pub attach: bool,
    /// --checkout as given, and the linked worktree it resolved to (checkoutWorktree).
    pub checkout: Option<&'a str>,
    pub worktree: Option<Value>,
    /// The guardrail's decision on its goal and the override that let it through, when a person
    /// starts it from elsewhere (lifecycle.ts `open`'s `guardrail`): its receipt keeps both.
    pub decided: Option<(&'a Value, Option<&'static str>)>,
    /// Another session's folder it runs in (OpenInput.cwd), as a review notes send to a new one.
    pub cwd: Option<&'a str>,
    /// The rule and run that started it (OpenInput.automation), kept on its record.
    pub automation: Option<Value>,
    /// The pull request it reviews (mesa prs start), kept on its record; its deny rules follow.
    pub review: Option<Value>,
    /// The bot whose Home it is (bots/home/mod.rs), kept on its record.
    pub bot: Option<&'a str>,
    /// The advisor it gets, or `none`, and what that checks (mesa open --advisor).
    pub advisor: Option<(&'a str, Option<&'a str>)>,
    /// The share it starts from (mesa open --from-share), whose goal is this one.
    pub share: Option<crate::sessions::share::opening::start::Shared>,
}

type Record = Map<String, Value>;

/// `store.find`: `Some(None)` when there is none, `None` when its file does not read here.
pub(crate) fn find(ctx: &Ctx, id: &str) -> Option<Option<Record>> {
    crate::sessions::record::store::find(Path::new(&ctx.sessions), id)?.ok()
}

/// `isOver`: stopped, or seen done or failed.
pub(crate) fn is_over(r: &Record) -> bool {
    r.get("endedAt")
        .and_then(Value::as_str)
        .is_some_and(|e| !e.is_empty())
        || matches!(
            r["lastState"]["state"].as_str(),
            Some("done" | "failed" | "stopped")
        )
}

/// `callerOf`: this profile's session whose Mesa window this runs in, and whether it is in one.
pub(crate) fn caller(ctx: &Ctx) -> Option<(Option<Record>, bool)> {
    crate::sessions::record::store::caller(&ctx.profile, Path::new(&ctx.sessions))
}

/// `depthOf` among every readable record: how many parents are above `id`, followed where each
/// reports now.
fn depth(ctx: &Ctx, id: &str) -> Option<usize> {
    let records: Vec<Value> = crate::sessions::record::store::readable(Path::new(&ctx.sessions))?
        .into_iter()
        .map(Value::Object)
        .collect();
    if !records.iter().any(|r| r["id"] == id) {
        return Some(0);
    }
    let now: std::collections::HashMap<String, Option<String>> =
        crate::sessions::board::look::parents_now(&records)
            .into_iter()
            .collect();
    let up_of = |id: &str| now.get(id).cloned().flatten();
    let mut seen = std::collections::HashSet::from([id.to_owned()]);
    let mut depth = 0;
    let mut up = up_of(id);
    while let Some(p) = up.filter(|p| !seen.contains(p)) {
        depth += 1;
        seen.insert(p.clone());
        up = up_of(&p);
    }
    Some(depth)
}

/// Whether a Codex start's SessionStart hook is installed but untrusted (startSession's warning);
/// `Some(None)` for another agent.
pub(crate) fn codex_untrusted(ctx: &Ctx, agent: &str) -> Option<Option<Result<bool, String>>> {
    if agent != "codex" {
        return Some(None);
    }
    let home = crate::hooks::codex::home(Path::new(&ctx.home));
    Some(Some(crate::hooks::codex::status(&home, &ctx.me)?.map(
        |s| s["events"]["SessionStart"] == true && s["trusted"]["SessionStart"] != true,
    )))
}

/// `sessionBranchName`: `session/<adjective>-<noun>-<4 characters>`, from a new id's random end.
pub fn session_branch_name() -> Option<String> {
    const ADJECTIVES: [&str; 32] = [
        "amber", "bold", "brisk", "calm", "clever", "cosmic", "crisp", "eager", "fuzzy", "gentle",
        "golden", "happy", "humble", "jolly", "keen", "lucky", "mellow", "nimble", "proud",
        "quiet", "rapid", "shiny", "silver", "snowy", "steady", "sunny", "swift", "tidy", "vivid",
        "witty", "young", "zesty",
    ];
    const NOUNS: [&str; 32] = [
        "badger", "beacon", "canyon", "comet", "cove", "falcon", "fern", "harbor", "heron",
        "island", "lantern", "maple", "meadow", "otter", "owl", "panda", "pebble", "pine",
        "quartz", "raven", "reef", "river", "robin", "sparrow", "spruce", "tide", "tiger",
        "valley", "walrus", "willow", "wren", "zebra",
    ];
    const CROCKFORD: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    let id = crate::receipts::write::ulid(crate::shared::state::now_ms())?;
    let end = id[id.len() - 6..].to_ascii_lowercase();
    let at = |i: usize| CROCKFORD.find(end[i..=i].to_ascii_uppercase().as_str());
    Some(format!(
        "session/{}-{}-{}",
        ADJECTIVES[at(0)?],
        NOUNS[at(1)?],
        &end[2..]
    ))
}

/// `parentOf`: `--parent` (a session here; a worker's alive), a worker's caller, else the
/// caller or the session it waits on unless `--no-parent`.
fn parent_of(
    ctx: &Ctx,
    o: &Open,
    session: Option<&Record>,
    in_window: bool,
) -> Option<Result<Option<String>, crate::sessions::start::launch::Refusal>> {
    if let Some(p) = o.parent {
        let Some(found) = find(ctx, p)? else {
            let message =
                format!("no session {p} to be the parent; see mesa sessions, or pass --no-parent");
            return Some(Err(("not_found", message)));
        };
        if o.worker && is_over(&found) {
            let message = format!("session {p} has ended; a worker needs a live parent");
            return Some(Err(("usage", message)));
        }
        return Some(Ok(Some(p.to_owned())));
    }
    if o.worker {
        let Some(s) = session else {
            let message = if in_window {
                "this Mesa window's session is not in this profile; pass --parent <id>"
            } else {
                "mesa worker runs inside a Mesa window; outside one pass --parent <id>"
            };
            return Some(Err(("usage", message.into())));
        };
        return Some(Ok(Some(s["id"].as_str()?.to_owned())));
    }
    if o.no_parent {
        return Some(Ok(None));
    }
    let caller = session.and_then(|s| s["id"].as_str());
    Some(Ok(caller.or(o.after).map(str::to_owned)))
}

/// openSession's terminal: a plain login shell (after `--run`'s line) in the parent's folder for
/// the project, else the project's or General's home; no agent, so no receipt.
pub fn terminal(call: &Call, config: Value, o: &Open, run: Option<&str>) -> Option<ExitCode> {
    Some(terminal_in(call, config, o, run).unwrap_or_else(|code| code))
}

/// What could not be read on the way to a start, as an internal error.
fn unread(json: bool, what: &str) -> ExitCode {
    fail(json, "internal", &format!("{what} could not be read"))
}

fn terminal_in(
    call: &Call,
    config: Value,
    o: &Open,
    run: Option<&str>,
) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let ctx = Ctx::new(call, config).ok_or_else(|| unread(json, "the profile's settings"))?;
    let refuse = |code: &str, message: &str| Err(fail(json, code, message));
    let selected = match o.project {
        None => None,
        Some(name) => Some(project_failure(call, name).map_err(|f| f.answer(json))?),
    };
    let records = || unread(json, "the session records");
    let (session, in_window) = caller(&ctx).ok_or_else(records)?;
    let parent = match parent_of(&ctx, o, session.as_ref(), in_window).ok_or_else(records)? {
        Ok(parent) => parent,
        Err((code, message)) => return refuse(code, &message),
    };
    let name = o.project.filter(|_| selected.is_some()).unwrap_or(GENERAL);
    let dir = selected.as_ref().map(|(dir, _)| dir.as_str());
    let inherited = match parent
        .as_deref()
        .filter(|_| o.branch.is_none() && o.worktree.is_none())
    {
        None => None,
        Some(p) => {
            // parentOf found it a moment ago.
            let from = find(&ctx, p).ok_or_else(records)?.unwrap_or_default();
            if from["project"] == name {
                match crate::sessions::start::launch::folder_of(&from, dir) {
                    Ok(folder) => Some(folder),
                    Err((code, message)) => return refuse(code, &message),
                }
            } else {
                from.get("additional")
                    .and_then(Value::as_array)
                    .and_then(|a| a.iter().find(|a| a["project"] == name))
                    .and_then(|a| a["worktree"]["path"].as_str())
                    .map(str::to_owned)
            }
        }
    };
    let cwd = inherited.or_else(|| o.general.then(|| ctx.home.clone()));
    let line = login_line(run);
    if let Some(message) = crate::sessions::start::launch::command_refusal(&line) {
        return refuse("usage", &message);
    }
    let beside = match (&o.branch, &selected) {
        (Some(_), Some((dir, _))) => crate::worktrees::create::beside(&ctx.config, dir)
            .ok_or_else(|| unread(json, &format!("the worktree settings of {dir}")))?,
        _ => false,
    };
    let worktree = match (&o.branch, o.project.filter(|_| selected.is_some())) {
        (Some(branch), Some(name)) => {
            let planned =
                crate::worktrees::create::planned(call, &ctx.config, name, branch, o.base)
                    .ok_or_else(|| unread(json, &format!("the worktrees of {name}")))?;
            match planned {
                Ok(mut planned) => {
                    if beside {
                        planned.leave_setup();
                    }
                    Some(planned)
                }
                Err(failure) => return Err(failure.answer(json)),
            }
        }
        _ => None,
    };
    let mut fields = Map::new();
    fields.insert("kind".into(), json!("terminal"));
    if selected.is_some() {
        fields.insert("project".into(), json!(name));
    }
    fields.insert("agent".into(), json!("terminal"));
    if let Some(p) = &parent {
        fields.insert("parent".into(), json!(p));
    }
    if let Some(cwd) = &cwd {
        fields.insert("cwd".into(), json!(cwd));
    }
    if let Some(w) = &o.worktree {
        fields.insert("worktree".into(), w.clone());
    }
    fields.insert("name".into(), json!("Terminal"));
    let command = |_: &Record| Some(line.clone());
    let start = crate::sessions::start::launch::Start {
        carried: Vec::new(),
        additional: Vec::new(),
        worktree,
        project: dir,
        skills: None,
        codex_untrusted: None,
        command: &command,
        in_place: false,
    };
    let launched = crate::sessions::start::launch::launch(&ctx, fields, &start)
        .ok_or_else(|| unread(json, "the terminal's window"))?;
    let (record, warning) = match launched {
        Ok(done) => done,
        Err((code, message)) => return refuse(code, &message),
    };
    let natural = ctx.config["terminal"]["naturalSelection"] == true;
    Ok(answered(
        call,
        natural,
        o,
        record,
        session.is_some(),
        Value::Null,
        warning,
    ))
}

/// openSession's terminal line: `run`'s first, then a login shell (`deps.shell`, `$SHELL`).
pub fn login_line(run: Option<&str>) -> String {
    let shell = std::env::var("SHELL").ok().filter(|s| !s.is_empty());
    let shell = format!(
        "exec {} -l",
        crate::shared::process::shell_word(shell.as_deref().unwrap_or("/bin/zsh"))
    );
    match run
        .map(crate::shared::formats::schema::js_trim)
        .filter(|r| !r.is_empty())
    {
        Some(first) => format!("{first}; {shell}"),
        None => shell,
    }
}

/// The start said, then with --attach this terminal replaced by an attach to its window
/// (sessions.attach, attachSession); a window gone by then is core's refusal, said instead.
fn answered(
    call: &Call,
    natural: bool,
    o: &Open,
    mut record: Record,
    agent_reads: bool,
    receipt: Value,
    warning: Option<String>,
) -> ExitCode {
    if let Some(share) = &o.share {
        record.insert("share".into(), share.data.clone());
    }
    if o.worker && !call.values.given("full") {
        let (data, text) = worker_receipt(&record, None, &[("warning", warning)]);
        return say_data(call.json, &data, &text);
    }
    if !o.attach {
        return said(call.json, record, agent_reads, receipt, warning);
    }
    let argv =
        match crate::sessions::window::tmux::found_window(call, &Value::Object(record.clone())) {
            Err(failed) => return failed.print(call.json),
            Ok(None) => return crate::sessions::record::store::session_ended(call.json),
            // viewId: shortId(newId), as a record's id is made.
            Ok(Some(_)) => {
                let text = |k: &str| record["tmux"][k].as_str().unwrap_or_default();
                let socket = format!("mesa-{}", crate::profile::context::current(call));
                let Some(view) = crate::sessions::window::tmux::view_id() else {
                    return unread(call.json, "a new view id");
                };
                crate::sessions::window::tmux::attach_argv(
                    &socket,
                    text("session"),
                    text("window"),
                    &view,
                    natural,
                    false,
                )
            }
        };
    let _ = said(call.json, record, agent_reads, receipt, warning);
    crate::shared::process::become_argv(&argv)
}

/// The CLI's answer for a started session (recordedOutput): the record, as an agent reads it when
/// one in a window asked (agentRecord), with its receipt and warning; its id as text.
pub(crate) fn said(
    json: bool,
    record: Record,
    agent_reads: bool,
    receipt: Value,
    warning: Option<String>,
) -> ExitCode {
    let id = record["id"].as_str().unwrap_or_default().to_owned();
    let mut data = if agent_reads {
        agent_record(record)
    } else {
        record
    };
    data.insert("receipt".into(), receipt);
    let text = match &warning {
        Some(w) => {
            data.insert("warning".into(), json!(w));
            format!("{id}\nwarning: {w}")
        }
        None => id,
    };
    say_data(json, &Value::Object(data), &text)
}

/// `mesa worker`'s short receipt without `--full`: the ids and state a coordinator's next command
/// needs, `next` last, since every later request of the coordinator rereads it (#1448). `extra`
/// holds the lines said only when given (`reused`, `warning`).
pub(crate) fn worker_receipt(
    record: &Record,
    task: Option<&str>,
    extra: &[(&str, Option<String>)],
) -> (Value, String) {
    // A record without an optional key has none to index.
    let get = |key: &str| record.get(key).cloned().unwrap_or(Value::Null);
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let worktree = get("worktree");
    let branch = text(&worktree["branch"]).or_else(|| text(&get("gitBranch")));
    let mut data = Map::new();
    data.insert("worker".into(), record["id"].clone());
    if let Some(task) = task {
        data.insert("task".into(), json!(task));
    }
    data.insert("branch".into(), json!(branch));
    data.insert("worktree".into(), worktree["path"].clone());
    data.insert("agent".into(), record["agent"].clone());
    data.insert("model".into(), get("model"));
    data.insert("state".into(), record["lastState"]["state"].clone());
    let facts = [
        "worker", "task", "branch", "worktree", "agent", "model", "state",
    ]
    .into_iter()
    .filter_map(|k| Some(format!("{k} {}", data.get(k)?.as_str()?)))
    .collect::<Vec<_>>()
    .join("  ");
    let mut lines = vec![facts];
    for (key, value) in extra {
        if let Some(v) = value {
            data.insert((*key).into(), json!(v));
            lines.push(format!("{key}: {v}"));
        }
    }
    let next = "end your turn: the worker's report arrives as your next prompt";
    data.insert("next".into(), json!(next));
    lines.push(format!("next: {next}"));
    (Value::Object(data), lines.join("\n"))
}

/// `agentRecord`: a record as an agent in a window reads it, without what it just gave.
pub(crate) fn agent_record(mut record: Record) -> Record {
    for key in ["goal", "events", "capture"] {
        record.shift_remove(key);
    }
    record
}

/// BRIEF_START: how a worker's brief begins.
const BRIEF_START: &str = "[mesa] You are a worker started by session";

/// `withoutBrief`: a goal with the worker brief a fork's source carried cut off.
pub(crate) fn without_brief(goal: &str) -> &str {
    match goal.rfind(&format!("\n\n{BRIEF_START} ")) {
        Some(at) => &goal[..at],
        None => goal,
    }
}

/// `workerBrief`: the paragraph a worker's goal ends with.
pub fn worker_brief(parent: &str) -> String {
    format!(
        "{BRIEF_START} {parent}. When your work is done, run mesa report done \"<what you did, found, and left>\" exactly once; mesa report failed \"<why>\" only when you could not finish (a check that fails is a result: report done with the problems listed), never hiding a failure in prose; mesa report blocked \"<what you need>\" when {parent} must act. Keep a report to about three sentences; put more in a file and pass it with --details <file>. Until then your last reply each turn reaches it. To ask it something, run mesa report question \"<question>\" and end your turn; its answer comes as your next prompt. Do not poll, sleep, or loop waiting for it. Start no workers of your own unless your task asks you to. Send your parent no progress messages; your report is the one message."
    )
}

/// Why `agent` cannot start: the Managed config's refusal, else `readyAgent`'s probe,
/// `<binary> --version` within 2 s. Asked before anything is stopped or written.
pub(crate) fn probe(agent: &str) -> Option<crate::cli::output::Failure> {
    if let Err(refused) = crate::profile::managed::agents::starts(agent) {
        return Some(refused);
    }
    let (binary, install) = agents::binary(agent)?;
    let install = if install.starts_with("https://") {
        format!("see {install} to install")
    } else {
        format!("install with `{install}`")
    };
    let why = if !crate::shared::programs::which::on_path(binary) {
        "not found on PATH".to_owned()
    } else {
        match crate::shared::process::run(binary, &["--version"], 2) {
            Some(ran) if ran.ok => return None,
            Some(ran) => format!(
                "`{binary} --version` failed: {}",
                ran.detail().unwrap_or_default()
            ),
            None => format!("`{binary} --version` did not answer within 2 s"),
        }
    };
    let message = format!("{agent} {why}; {install}");
    Some(crate::cli::output::Failure::new(
        "agent_unavailable",
        message,
    ))
}

/// `project_failure` said, for callers that take an Option; always `Some`.
pub(crate) fn project(call: &Call, name: &str) -> Option<Result<(String, Value), ExitCode>> {
    Some(project_failure(call, name).map_err(|f| f.answer(call.json)))
}

/// `launchProject`: the registered project's folder and its mesa.yaml, restored first when it is
/// missing; core's refusal for one that is not there or does not read.
pub(crate) fn project_failure(
    call: &Call,
    name: &str,
) -> Result<(String, Value), crate::cli::output::Failure> {
    let file = crate::profile::context::path_of(call, "registry");
    crate::projects::registry::registered_failure(call, name)?;
    let registry = crate::projects::registry::registry_read(Path::new(&file))?;
    let dir = registry
        .iter()
        .find(|e| e["name"] == name)
        .and_then(|e| e["path"].as_str())
        .unwrap_or_default()
        .to_owned();
    let yaml = Path::new(&dir).join("mesa.yaml");
    if !yaml.exists() {
        let restored = crate::projects::registry::restore(&dir, name);
        if restored.is_err() || !yaml.exists() {
            let message =
                format!("no mesa.yaml in {dir}; add one or run mesa register {dir} --create");
            return Err(crate::cli::output::Failure::new("not_found", message));
        }
    }
    crate::projects::registry::project_full(&dir).map(|file| (dir, file))
}

/// What `lifecycle.open` came to: the session started (its record, receipt and warning, and
/// whether an agent in a window asked), core's refusal, or a refusal already said.
pub enum Opened {
    Started(Record, Value, Option<String>, bool),
    Refused(crate::cli::output::Failure),
    Said(ExitCode),
}

/// `lifecycle.open` past the CLI's checks and readGoal: the answer, with `also` joined after the
/// start's own warning (itemSessions.open's notes warning); `None` for the original.
pub fn open(call: &Call, config: Value, o: &Open, also: Option<String>) -> Option<ExitCode> {
    let json = call.json;
    let natural = config["terminal"]["naturalSelection"] == true;
    let Some(outcome) = opened(call, config, o) else {
        return Some(unread(json, "the session's start"));
    };
    Some(match outcome {
        Opened::Started(record, receipt, warning, agent_reads) => {
            let warning = crate::sessions::start::launch::join_warnings(warning, also);
            answered(call, natural, o, record, agent_reads, receipt, warning)
        }
        Opened::Refused(failure) => failure.answer(json),
        Opened::Said(code) => code,
    })
}

/// `lifecycle.open`, its outcome for the caller to say; under a bot, as that bot has it.
pub fn opened(call: &Call, config: Value, o: &Open) -> Option<Opened> {
    crate::bots::crew::workers::opened(call, o, |o, bot| opened_for(call, config, o, bot))
}

fn opened_for(call: &Call, config: Value, o: &Open, bot: Option<&Value>) -> Option<Opened> {
    let ctx = Ctx::new(call, config)?;
    let refuse = |code: &'static str, message: &str| {
        Some(Opened::Refused(crate::cli::output::Failure::new(
            code, message,
        )))
    };
    // openSession: the session it waits on, then its parent (parentOf).
    let waited = match o.after {
        None => None,
        Some(after) => match find(&ctx, after)? {
            Some(r) => Some(r),
            None => {
                return refuse(
                    "not_found",
                    &format!("no session {after} to wait on; see mesa sessions"),
                );
            }
        },
    };
    let (session, in_window) = caller(&ctx)?;
    let parent = match parent_of(&ctx, o, session.as_ref(), in_window)? {
        Ok(parent) => parent,
        Err((code, message)) => return refuse(code, &message),
    };
    let started = o.parent.is_some() || parent.as_deref() != o.after;
    if let Some(p) = parent.as_deref().filter(|_| started) {
        let deep = depth(&ctx, p)?;
        if deep >= 4 {
            return refuse(
                "usage",
                &format!("{p} nests workers {deep} deep; the limit is 4"),
            );
        }
    }
    // briefedGoal: a slash command or a skill gets none.
    let mut goal = o.goal.clone();
    let mut brief = false;
    if let (Some(g), Some(p)) = (&goal, &parent)
        && started
        && !g.starts_with(['/', '$'])
    {
        goal = Some(format!("{g}\n\n{}", worker_brief(p)));
        brief = true;
    }
    let selected = match o.project {
        None => None,
        Some(name) => match project_failure(call, name) {
            Ok(found) => Some(found),
            Err(failure) => return Some(Opened::Refused(failure)),
        },
    };
    // launchAgent: asked, else the project's, else the profile's default; then its probe.
    let agent = o
        .agent
        .or_else(|| selected.as_ref().and_then(|(_, p)| p["agent"].as_str()))
        .or_else(|| ctx.config["defaultAgent"].as_str())?
        .to_owned();
    if agents::binary(&agent).is_none() {
        return refuse(
            "agent_unavailable",
            &format!("unknown agent {agent}; agents are claude, codex, antigravity"),
        );
    }
    if let Some(why) = probe(&agent) {
        return refuse(why.code, &why.message);
    }
    // What a session started from a share starts asks as much as it does.
    let above = || {
        parent
            .as_deref()
            .map(|p| find(&ctx, p))
            .unwrap_or_default()
            .flatten()
    };
    let shared = o.share.is_some()
        || above().is_some_and(|r| {
            r.get("permissionMode")
                .is_some_and(|m| m == permission_modes::SHARED)
        });
    let permission = bot
        .map(crate::bots::crew::workers::permission)
        .or(shared.then_some(permission_modes::SHARED));
    if let Some(why) = permission_modes::refusal(&agent, permission) {
        return refuse("agent_unavailable", &why);
    }
    let defaults = permission_modes::session_defaults(&ctx.config["agents"], permission);
    if let Some(g) = goal.as_mut().filter(|_| brief && bot.is_some()) {
        g.push_str(&format!("\n\n{}", crate::bots::asks::mark::told()));
    }
    let sandboxed = shared || (brief && bot.is_some());
    if let Some(g) = goal.as_mut().filter(|_| sandboxed && agent == "codex") {
        g.push_str(&format!(
            "\n\n{}",
            permission_modes::codex_note(permission.unwrap_or_default())
        ));
    }
    // With no goal to say it in, the agent hears of the share from Mesa's hook alone.
    if o.share.is_some()
        && goal.is_none()
        && let Some((why, install)) =
            crate::sessions::show::untold(&agent, Path::new(&ctx.home), &ctx.me)
    {
        let message = format!(
            "{agent} would not be told of the share, as Mesa's hook tells it. {why}, or pass --goal"
        );
        // The app says it in its own words, and installs the hooks when that mends it.
        let reason = match install {
            true => "hooks_install",
            false => "hooks",
        };
        let refused = crate::cli::output::Failure::new("agent_unavailable", message);
        return Some(Opened::Refused(
            refused.with(json!({"reason": reason, "why": why})),
        ));
    }
    let plan = o.mode == Some("plan");
    if plan && !agents::supports(&agent, "plan") {
        return refuse(
            "usage",
            &format!("{agent} has no qualified plan startup mode"),
        );
    }
    if o.background && !agents::supports(&agent, "background") {
        return refuse(
            "usage",
            &format!("{agent} has no qualified native background mode"),
        );
    }
    let checks = agents::goal_command_refusal(goal.as_deref(), &agent)
        .or_else(|| agents::session_model_refusal(&agent, o.model, o.effort));
    if let Some(message) = checks {
        return refuse("usage", &message);
    }
    if !o.with.is_empty() && !agents::supports(&agent, "addDir") {
        let message = format!("{agent} has no qualified way to add a folder, so no --with");
        return refuse("usage", &message);
    }
    // Codex writes to other folders only in a wider sandbox than the bot's mode gives it.
    let folders: Vec<String> = o.with.iter().map(|name| (*name).to_owned()).collect();
    if bot.is_some() && agents::sandbox_override(&agent, &defaults, &folders) {
        let message = "the bot's permissionMode ask keeps codex read-only, so no --with";
        return refuse("usage", message);
    }
    if !folders.is_empty()
        && let Err(refused) = crate::profile::managed::agents::more_folders(&agent)
    {
        return Some(Opened::Refused(refused));
    }
    // Every --with checked before the first git write.
    if let (false, Some(primary)) = (o.with.is_empty(), o.project)
        && let Err(code) = crate::sessions::start::additional::check(call, primary, &o.with)?
    {
        return Some(Opened::Said(code));
    }
    // plannedAdditional: where each will be, for the command's length; one that cannot be made is
    // refused at its launch, as core refuses it.
    let planned_dirs: Vec<String> = match (&o.branch, o.with.is_empty()) {
        (Some(branch), false) => {
            let mut dirs = Vec::new();
            for name in &o.with {
                if let Ok(planned) =
                    crate::worktrees::create::plan(call, &ctx.config, name, branch, o.base)?
                {
                    dirs.push(planned.path);
                }
            }
            dirs
        }
        _ => Vec::new(),
    };
    let structured = o.view == Some("structured")
        || (o.view.is_none()
            && !o.background
            && match bot {
                // As its Home does (bots/home/mod.rs).
                Some(_) => ctx.config["sessions"]["botView"] == "structured",
                None => ctx.config["terminal"]["sessionView"] == "structured",
            });
    let agent_session_id = if agent == "claude" && !o.background {
        Some(crate::shared::state::uuid()?)
    } else {
        None
    };
    let mode = plan.then_some("plan");
    // Only its Home: a worker has its project's worktree.
    let reads = match bot.filter(|_| o.bot.is_some()) {
        Some(bot) => {
            let cwd = o.general.then_some(ctx.home.as_str());
            match crate::bots::home::reads::folders(call, bot, cwd) {
                Ok(reads) => reads,
                Err(failure) => return Some(Opened::Refused(failure)),
            }
        }
        None => None,
    };
    let launch = Launch {
        defaults: &defaults,
        model: o.model,
        effort: o.effort,
        reads: reads.as_deref(),
    };
    let deny = crate::bots::advisor::link::deny(&agent, bot, o.review.as_ref());
    let command = |id: &str, goal: Option<&str>, dirs: &[String]| {
        agents::start_command(
            &agent,
            &launch,
            &agents::Start {
                id,
                logs: &ctx.logs,
                agent_session_id: agent_session_id.as_deref(),
                goal,
                mode,
                disallowed: &deny,
                dirs,
            },
        )
    };
    // setupBesideFor: a parallel setup's Setup session is named in the goal the agent is given.
    let beside = match (&o.branch, &selected) {
        // No setup runs beside another person's patch.
        (Some(_), Some((dir, _))) if !o.share.as_ref().is_some_and(|s| s.apply) => {
            crate::worktrees::create::beside(&ctx.config, dir)?
        }
        _ => false,
    };
    let given = match goal.as_deref() {
        Some(g) if beside => Some(
            crate::sessions::start::setup::noted_goal(Some(g), Some("xxxxxxxx"))
                .unwrap_or_default(),
        ),
        _ => goal.clone(),
    };
    // requireCommandFits, for a start whose window runs the agent (not a background job's attach).
    if !o.background {
        let preparing =
            crate::sessions::start::launch::goal_preparing(&ctx, "interactive", given.as_deref());
        let line = crate::sessions::start::launch::window_command(
            &agent,
            "interactive",
            &command("xxxxxxxx", given.as_deref(), &planned_dirs)?,
            &preparing,
        );
        if let Some(message) = crate::sessions::start::launch::command_refusal(&line) {
            return refuse("usage", &message);
        }
    }
    // Read before the record is written: what the start links in, and Codex's hooks.
    let project_name = o.project.filter(|_| selected.is_some());
    let skills = match project_name {
        Some(name) => Some(crate::skills::service::linker(call, name)?),
        None => None,
    };
    let codex_untrusted = codex_untrusted(&ctx, &agent)?;
    let (advisor, unadvised) = match crate::bots::advisor::link::started(
        call,
        o.advisor,
        bot,
        parent.as_deref(),
        project_name.zip(selected.as_ref().map(|(_, project)| project)),
    ) {
        Ok(advisor) => advisor,
        Err(failure) => return Some(Opened::Refused(failure)),
    };
    let mut fields = Map::new();
    if let Some(name) = project_name {
        fields.insert("project".into(), json!(name));
    }
    fields.insert("agent".into(), json!(agent));
    let unheld = advisor.as_ref();
    let unheld = unheld.and_then(|own| crate::bots::advisor::link::unheld(&agent, own));
    let unadvised = crate::sessions::start::launch::join_warnings(unadvised, unheld);
    if let Some(advisor) = advisor {
        fields.insert("advisor".into(), advisor);
    }
    if let Some(m) = mode {
        fields.insert("mode".into(), json!(m));
    }
    for (key, value) in [("model", o.model), ("effort", o.effort)] {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            fields.insert(key.into(), json!(v));
        }
    }
    if o.background {
        fields.insert("background".into(), json!(true));
    }
    if structured {
        fields.insert("view".into(), json!("structured"));
    }
    if let Some(g) = &goal {
        fields.insert("goal".into(), json!(g));
    }
    if brief {
        fields.insert("brief".into(), json!(true));
    }
    if let Some(a) = &o.automation {
        fields.insert("automation".into(), a.clone());
    }
    if let Some(bot) = o.bot {
        fields.insert("bot".into(), json!(bot));
    }
    if let Some(reads) = &reads {
        fields.insert("reads".into(), json!(reads));
    }
    if let Some(bot) = bot {
        fields.extend(crate::bots::crew::workers::fields(bot));
    } else if shared {
        fields.insert("permissionMode".into(), json!(permission_modes::SHARED));
    }
    if let Some(share) = &o.share {
        fields.insert("fromShare".into(), json!(share.id));
    }
    if let Some(p) = &parent {
        fields.insert("parent".into(), json!(p));
    }
    if o.general {
        fields.insert("cwd".into(), json!(ctx.home));
    } else if let Some(cwd) = o.cwd {
        fields.insert("cwd".into(), json!(cwd));
    }
    if let Some(item) = &o.from {
        fields.insert("from".into(), item.clone());
    }
    if let Some(review) = &o.review {
        fields.insert("review".into(), review.clone());
    }
    if let Some(w) = &o.worktree {
        fields.insert("worktree".into(), w.clone());
    }
    let queued = waited.as_ref().is_some_and(|w| !is_over(w));
    if let Some(w) = &waited {
        fields.insert("after".into(), w["id"].clone());
    }
    let (record, warning) = if queued {
        let mut pending = Map::new();
        if let Some(b) = &o.branch {
            pending.insert("branch".into(), json!(b));
        }
        if let Some(b) = o.base {
            pending.insert("base".into(), json!(b));
        }
        if !o.with.is_empty() {
            pending.insert("with".into(), json!(o.with));
        }
        fields.insert("pending".into(), Value::Object(pending));
        (
            crate::sessions::start::launch::create_record(&ctx, fields)?,
            None,
        )
    } else {
        if let Some(id) = &agent_session_id {
            fields.insert("agentSessionId".into(), json!(id));
        }
        let start_command = |r: &Record| {
            let dirs = crate::sessions::start::additional::dirs(r);
            command(
                r["id"].as_str()?,
                r.get("goal").and_then(Value::as_str),
                &dirs,
            )
        };
        // startSession's worktree first: createWorktree's checks, before anything is written.
        let worktree = match (&o.branch, project_name) {
            (Some(branch), Some(name)) => {
                match crate::worktrees::create::planned(call, &ctx.config, name, branch, o.base)? {
                    Ok(mut planned) => {
                        if beside {
                            planned.leave_setup();
                        }
                        planned.patch = o.share.as_ref().and_then(|share| share.patch());
                        Some(planned)
                    }
                    Err(failure) => return Some(Opened::Refused(failure)),
                }
            }
            _ => None,
        };
        let additional = match (&o.branch, o.with.is_empty()) {
            (Some(branch), false) => {
                match crate::sessions::start::additional::plan(
                    call,
                    &ctx.config,
                    &o.with,
                    branch,
                    o.base,
                )? {
                    Ok(mut extras) => {
                        if beside {
                            extras.iter_mut().for_each(|e| e.planned.leave_setup());
                        }
                        extras
                    }
                    Err((code, message)) => return refuse(code, &message),
                }
            }
            _ => Vec::new(),
        };
        let start = crate::sessions::start::launch::Start {
            carried: Vec::new(),
            additional,
            worktree,
            project: selected.as_ref().map(|(dir, _)| dir.as_str()),
            skills,
            codex_untrusted,
            command: &start_command,
            in_place: false,
        };
        let placed = std::cell::RefCell::new(None);
        let prepare = |r: Record| {
            let Some(share) = &o.share else {
                return Some(r);
            };
            *placed.borrow_mut() = Some(r.get("id")?.as_str()?.to_owned());
            share.place(Path::new(&ctx.sessions), r)
        };
        let launched =
            crate::sessions::start::launch::launch_prepared(&ctx, fields, &start, &prepare)?;
        match launched {
            Ok(done) => done,
            Err((code, message)) => {
                let refused = start
                    .worktree
                    .as_ref()
                    .is_some_and(|w| w.patch_refused.get());
                let left = o.share.as_ref().zip(placed.take());
                let left = left.and_then(|(share, id)| share.unplace(&id, refused));
                let left = left.map_or(String::new(), |patch| {
                    format!("; the patch is {}", patch.display())
                });
                return match o.share.as_ref().filter(|_| refused) {
                    Some(share) => Some(Opened::Refused(share.unfit(call, &message, &left))),
                    None => refuse(code, &format!("{message}{left}")),
                };
            }
        }
    };
    let receipt = receipt(&ctx, o, &record)?;
    let warning = crate::sessions::start::launch::join_warnings(warning, unadvised);
    let warning = crate::sessions::start::launch::join_warnings(warning, receipt.1);
    Some(Opened::Started(
        record,
        receipt.0,
        warning,
        session.is_some(),
    ))
}

/// lifecycle.ts `open`'s receipt inputs, the goal as receiptText cuts it (`short`).
fn open_inputs(o: &Open, short: Option<&str>) -> Map<String, Value> {
    let mut inputs = Map::new();
    if let Some(p) = o.project {
        inputs.insert("project".into(), json!(p));
    }
    if o.general {
        inputs.insert("general".into(), json!(true));
    }
    inputs.insert("agent".into(), o.agent.map_or(Value::Null, |a| json!(a)));
    for (key, value) in [("mode", o.mode), ("model", o.model), ("effort", o.effort)] {
        if let Some(v) = value {
            inputs.insert(key.into(), json!(v));
        }
    }
    if o.background {
        inputs.insert("background".into(), json!(true));
    }
    if let Some(v) = o.view {
        inputs.insert("view".into(), json!(v));
    }
    if let Some(s) = short {
        inputs.insert("goal".into(), json!(s));
    }
    if let Some(share) = &o.share {
        inputs.insert("fromShare".into(), json!(share.id));
    }
    if let Some(p) = o.parent {
        inputs.insert("parent".into(), json!(p));
    }
    if o.no_parent {
        inputs.insert("noParent".into(), json!(true));
    }
    if o.worker {
        inputs.insert("worker".into(), json!(true));
    }
    if let Some(a) = o.after {
        inputs.insert("after".into(), json!(a));
    }
    if let Some(b) = &o.branch {
        inputs.insert("branch".into(), json!(b));
    }
    if let Some(b) = o.base {
        inputs.insert("base".into(), json!(b));
    }
    if let Some(c) = o.checkout {
        inputs.insert("checkout".into(), json!(c));
    }
    if let Some(c) = o.cwd {
        inputs.insert("cwd".into(), json!(c));
    }
    if !o.with.is_empty() {
        inputs.insert("with".into(), json!(o.with));
    }
    inputs
}

/// The start's guardrail receipt (session-receipt.ts `startedReceipt`, recorder.ts `succeeded`):
/// kept when the agent starts with flags that turn off its checks (launchGuardrail); its
/// `{id, path}` or null, and the warning when it cannot be written.
fn receipt(ctx: &Ctx, o: &Open, r: &Record) -> Option<(Value, Option<String>)> {
    let given = o.goal.as_deref();
    let inputs = |short: Option<&str>| open_inputs(o, short);
    let mut outputs = Map::new();
    outputs.insert("window".into(), r["tmux"]["window"].clone());
    if let Some(id) = r.get("agentSessionId") {
        outputs.insert("agentSessionId".into(), id.clone());
    }
    outputs.insert("lastState".into(), r["lastState"].clone());
    outputs.insert(
        "parent".into(),
        r.get("parent").cloned().unwrap_or(Value::Null),
    );
    if let Some(w) = r.get("worktree") {
        outputs.insert("worktree".into(), w.clone());
    }
    if let Some(a) = r.get("additional") {
        outputs.insert("additional".into(), a.clone());
    }
    let project = r["project"].as_str()?;
    let summary = format!(
        "Opened session {} on {}",
        r["id"].as_str()?,
        crate::sessions::record::store::project_label(project)
    );
    let agent = r["agent"].as_str();
    let receipt = Receipt {
        session: None,
        agent_named: agent,
        given,
        inputs: &inputs,
        decided: o.decided,
    };
    kept_receipt(ctx, r, &receipt, outputs, summary)
}

/// What a started session's receipt says beyond its record (`guardrail_receipt`'s words).
pub(crate) struct Receipt<'a> {
    pub session: Option<&'a str>,
    pub agent_named: Option<&'a str>,
    pub given: Option<&'a str>,
    pub inputs: &'a dyn Fn(Option<&str>) -> Map<String, Value>,
    /// The guardrail's decision and override (`Open::decided`).
    pub decided: Option<(&'a Value, Option<&'static str>)>,
}

/// session-receipt.ts `launchGuardrail`: an interactive agent's launch flags that turn off its
/// checks, and the sandbox widened for its additional projects, under the profile's `agents`.
pub(crate) fn launch_guardrail(agents_config: &Value, r: &Record) -> Map<String, Value> {
    let mut out = Map::new();
    let agent = r["agent"].as_str().unwrap_or_default();
    if r["kind"] != "interactive" || agent == "terminal" || r["lastState"]["state"] == "queued" {
        return out;
    }
    let agents_config = &permission_modes::session_defaults(
        agents_config,
        r.get("permissionMode").and_then(Value::as_str),
    );
    let truthy = |k: &str| {
        r.get(k)
            .is_some_and(crate::shared::formats::js_json::truthy)
    };
    if truthy("resumedFrom") && truthy("backgroundId") {
        return out;
    }
    let mode = r.get("mode").and_then(Value::as_str);
    let flags = agents::dangerous_flags(agent, agents_config, mode);
    if !flags.is_empty() {
        out.insert("dangerousFlags".into(), json!(flags.join(" ")));
    }
    if agents::sandbox_override(
        agent,
        agents_config,
        &crate::sessions::start::additional::dirs(r),
    ) {
        out.insert(
            "sandboxOverride".into(),
            json!("read-only to workspace-write"),
        );
    }
    out
}

/// recorder.ts `failed` for `open` stopped by the guardrail on its goal: its blocked receipt, with
/// the decision, written or not; best effort.
pub fn blocked_receipt(call: &Call, o: &Open, decision: &Value, message: &str) -> Option<()> {
    let goal = o.goal.as_deref().unwrap_or_default();
    let config = crate::profile::config::loaded(call).ok()?;
    let secrets = crate::decisions::guardrail::secrets(Some(&config))?;
    let (short, argv) = crate::receipts::write::receipt_text(goal, &secrets)?;
    let vault = crate::receipts::write::vault_for(call)?.ok()?;
    let error = json!({"code": "guardrail_blocked", "message": crate::shared::text::redact::text(message, &secrets)});
    let action = crate::receipts::write::Action {
        kind_type: "session",
        kind: "guardrail",
        summary: format!(
            "Could not open a session on {}",
            o.project.unwrap_or("General")
        ),
        project: None,
        session: None,
        actor: None,
        agent: None,
        status: "blocked",
        decisions: crate::receipts::decision_entries::decision_entries(decision),
        inputs: Value::Object(open_inputs(o, o.goal.as_ref().map(|_| short.as_str()))),
        outputs: json!({"error": error}),
        cost: None,
    };
    let profile = crate::profile::context::current(call);
    crate::receipts::write::write(
        &vault,
        &profile,
        &argv,
        action,
        crate::shared::state::now_ms(),
    );
    Some(())
}

/// A started session's receipt (session-receipt.ts `recordStart`, recorder.ts `succeeded`), kept
/// as a guardrail receipt only when its launch turns the agent's checks off (launchGuardrail):
/// `inputs` given the goal as receiptText cuts it, `outputs` before the dangerous flags; `agent`
/// the receipt names (the started session's, unless the action names none), and its `session`
/// (the started one's, unless the action names another).
#[allow(clippy::too_many_arguments)]
pub(crate) fn guardrail_receipt(
    ctx: &Ctx,
    r: &Record,
    session: Option<&str>,
    agent_named: Option<&str>,
    given: Option<&str>,
    inputs: &dyn Fn(Option<&str>) -> Map<String, Value>,
    outputs: Map<String, Value>,
    summary: String,
) -> Option<(Value, Option<String>)> {
    let receipt = Receipt {
        session,
        agent_named,
        given,
        inputs,
        decided: None,
    };
    kept_receipt(ctx, r, &receipt, outputs, summary)
}

/// `guardrail_receipt`, also kept when the guardrail's override let the start through (receipt
/// policy.ts `keepSuccess`), with its decision.
fn kept_receipt(
    ctx: &Ctx,
    r: &Record,
    receipt: &Receipt,
    mut outputs: Map<String, Value>,
    summary: String,
) -> Option<(Value, Option<String>)> {
    let Receipt {
        session,
        agent_named,
        given,
        inputs,
        decided,
    } = *receipt;
    let how = decided.and_then(|(_, how)| how);
    let guard = launch_guardrail(&ctx.config["agents"], r);
    if guard.is_empty() && how.is_none() {
        return Some((Value::Null, None));
    }
    let Some(vault) = ctx.config["vault"].as_str().map(str::to_owned) else {
        return Some((
            Value::Null,
            Some("no receipt: the profile has no vault yet".into()),
        ));
    };
    if !crate::receipts::write::accepts_mesa_writes(Path::new(&vault))? {
        return Some((
            Value::Null,
            Some(format!(
                "no receipt: {vault} is not a vault; run mesa vault init"
            )),
        ));
    }
    let secrets = crate::decisions::guardrail::secrets(Some(&ctx.config))?;
    // receiptText: the goal the person gave, redacted and cut to 80 characters, in inputs and argv.
    let (short, argv) = crate::receipts::write::receipt_text(given.unwrap_or_default(), &secrets)?;
    let short = given.map(|_| short);
    outputs.extend(guard);
    if let Some(how) = how {
        outputs.insert("override".into(), json!(how));
    }
    let project = r["project"].as_str()?;
    let action = crate::receipts::write::Action {
        kind_type: "session",
        kind: "guardrail",
        summary,
        project: (project != GENERAL).then(|| project.to_owned()),
        session: Some(session.unwrap_or(r["id"].as_str()?).to_owned()),
        actor: None,
        agent: agent_named.map(str::to_owned),
        status: "ok",
        decisions: decided.map_or_else(Vec::new, |(d, _)| {
            crate::receipts::decision_entries::decision_entries(d)
        }),
        inputs: Value::Object(inputs(short.as_deref())),
        outputs: Value::Object(outputs),
        cost: None,
    };
    let ms = crate::shared::state::now_ms();
    let written =
        crate::receipts::write::write(Path::new(&vault), &ctx.profile, &argv, action, ms)?;
    Some((written, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brief_names_the_parent_and_keeps_failed_for_work_not_finished() {
        let brief = worker_brief("pa12rent");
        assert!(brief.starts_with("[mesa] You are a worker started by session pa12rent."));
        assert!(brief.contains(
            "mesa report failed \"<why>\" only when you could not finish (a check that fails is a result: report done with the problems listed)"
        ));
        let goal = format!("Chart the tides\n\n{brief}");
        assert_eq!(without_brief(&goal), "Chart the tides");
    }

    #[test]
    fn a_worker_start_says_a_short_receipt_with_next_last() {
        let record = json!({"id": "a1b2c3d4", "agent": "claude", "model": "opus", "goal": "Chart the tides",
            "worktree": {"path": "/Users/someone/.mesa/default/worktrees/lantern-cove/session-calm-cove-a1b2", "branch": "session/calm-cove-a1"},
            "lastState": {"state": "working", "confidence": 0.85}, "tmux": {"session": "mesa", "window": "a1b2c3d4"}});
        let record = record.as_object().unwrap();
        let (data, text) = worker_receipt(
            record,
            Some("t-a1"),
            &[("reused", None), ("warning", Some("slow".into()))],
        );
        let keys: Vec<&str> = data
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "worker", "task", "branch", "worktree", "agent", "model", "state", "warning",
                "next"
            ]
        );
        assert!(data.to_string().len() < 400);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "worker a1b2c3d4  task t-a1  branch session/calm-cove-a1  worktree /Users/someone/.mesa/default/worktrees/lantern-cove/session-calm-cove-a1b2  agent claude  model opus  state working"
        );
        assert_eq!(lines[1], "warning: slow");
        assert!(lines[2].starts_with("next: end your turn"));
    }
}
