//! A session's launch (sessions/start/launch.ts `launchSession` and `startSession`, new-record.ts
//! `createRecord`, window-command.ts): its record written, its folder checked, the project's
//! skills linked in, the window's `mesa` and output log, then its window on the profile's tmux
//! server; the record removed again when the window cannot open.

use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::shared::process::shell_word;

/// `GENERAL_PROJECT`: the reserved project of a session with none.
pub const GENERAL: &str = "__mesa_general__";

/// What every launch reads of the profile and this mesa.
pub struct Ctx {
    pub profile: String,
    pub me: Vec<String>,
    pub config: Value,
    pub home: String,
    pub sessions: String,
    pub logs: String,
    pub bin: String,
    pub socket: String,
    pub registry: String,
    pub(crate) claude_version: std::sync::OnceLock<String>,
}

impl Ctx {
    pub fn new(call: &crate::cli::dispatch::Call, config: Value) -> Option<Ctx> {
        let path = |k: &str| crate::profile::context::path(call, k);
        Some(Ctx {
            profile: crate::profile::context::current(call),
            me: crate::shared::self_path::me()?,
            config,
            home: std::env::var("HOME").ok()?,
            sessions: path("sessions")?,
            logs: path("logs")?,
            bin: path("bin")?,
            socket: path("tmuxSocket")?,
            registry: path("registry")?,
            claude_version: Default::default(),
        })
    }
}

/// A failure as core throws it: its code and message.
pub type Refusal = (&'static str, String);

/// A started session's record and its warning, or core's refusal.
pub type Started = Result<(Map<String, Value>, Option<String>), Refusal>;

/// `launched` and `createRecord`: the record of a new session named for its window, `queued`
/// when it waits (`pending`), else in the state a fresh window starts in.
pub fn create_record(ctx: &Ctx, fields: Map<String, Value>) -> Option<Map<String, Value>> {
    let now = crate::shared::state::now_iso();
    let kind = fields
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("interactive")
        .to_owned();
    let project = fields
        .get("project")
        .and_then(Value::as_str)
        .unwrap_or(GENERAL)
        .to_owned();
    let agent = fields.get("agent")?.as_str()?.to_owned();
    let state = if fields.contains_key("pending") {
        json!({"state": "queued", "confidence": 1, "at": now, "source": "mesa"})
    } else if kind == "interactive" {
        json!({"state": "idle", "confidence": 0.6, "at": now, "source": "mesa"})
    } else {
        json!({"state": "working", "confidence": 0.85, "at": now, "source": "mesa"})
    };
    crate::sessions::record::store::create(Path::new(&ctx.sessions), |id| {
        let mut r = fields;
        r.insert("kind".into(), json!(kind));
        r.insert("project".into(), json!(project));
        r.insert(
            "tmux".into(),
            json!({"socket": ctx.socket, "session": project, "window": format!("{agent}-{id}")}),
        );
        r.insert("startedAt".into(), json!(now));
        r.insert("lastState".into(), state);
        r
    })
}

/// `folderOf`: its own folder, else its worktree, else the project's.
pub fn folder_of(r: &Map<String, Value>, project: Option<&str>) -> Result<String, Refusal> {
    let own = r
        .get("cwd")
        .or_else(|| r.get("worktree").map(|w| &w["path"]));
    own.and_then(Value::as_str)
        .or(project)
        .map(str::to_owned)
        .ok_or(("usage", "General session has no working folder".into()))
}

/// `joinWarnings`: the warnings that say something, joined with `; `.
pub fn join_warnings(a: Option<String>, b: Option<String>) -> Option<String> {
    let parts: Vec<String> = [a, b]
        .into_iter()
        .flatten()
        .filter(|w| !w.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// `goalPreparing`: the background ask for an interactive session's goal while the profile has a
/// Decision model.
pub fn goal_preparing(ctx: &Ctx, kind: &str, goal: Option<&str>) -> String {
    if ctx.config["decisions"]["model"] != "none"
        && goal.is_some_and(|g| !g.is_empty())
        && kind == "interactive"
    {
        format!("({} decisions prepare >/dev/null 2>&1 &); ", words(&ctx.me))
    } else {
        String::new()
    }
}

pub(crate) fn words(me: &[String]) -> String {
    me.iter()
        .map(|w| shell_word(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `sessionWindowCommand`: the line tmux runs, claude's colour and exec set up.
pub fn window_command(agent: &str, kind: &str, command: &str, preparing: &str) -> String {
    if agent == "claude" && kind == "interactive" {
        return format!(
            "{preparing}unset NO_COLOR; exec {}",
            command.strip_prefix("exec ").unwrap_or(command)
        );
    }
    let execs = command.starts_with("exec ") || command.contains("; exec ");
    if !preparing.is_empty() && !execs {
        format!("{preparing}exec {command}")
    } else {
        format!("{preparing}{command}")
    }
}

/// `requireCommandFits`: an agent command too long for one tmux command.
pub fn command_refusal(command: &str) -> Option<String> {
    let bytes = command.len();
    (bytes > 12_000).then(|| format!(
        "the goal makes a {bytes}-byte command, over the 12000 Mesa passes to tmux: shorten it, or keep the long part in a file the goal names"
    ))
}

/// `command_refusal` of a command that has the bot's apps that are off in it.
fn apps_refusal(command: &str) -> Option<Refusal> {
    let why = command_refusal(command)?;
    let message = format!("{why}. The apps turned off for the bot are part of it");
    Some(("usage", message))
}

/// This launch's own `--settings` after `claude`, when it has any.
fn with_settings(command: &str, settings: &Map<String, Value>) -> String {
    if settings.is_empty() {
        return command.to_owned();
    }
    match command.strip_prefix("claude ") {
        Some(rest) => format!(
            "claude {} {rest}",
            shell_word(&format!(
                "--settings={}",
                crate::shared::formats::js_json::compact(&Value::Object(settings.clone()))
            ))
        ),
        None => command.to_owned(),
    }
}

/// `mesaOnPath`: the window's PATH, `bin` first, holding a `mesa` that runs this one, written
/// only when it changes.
fn mesa_on_path(ctx: &Ctx) -> Option<String> {
    let script = format!("#!/bin/sh\nexec {} \"$@\"\n", words(&ctx.me));
    let file = Path::new(&ctx.bin).join("mesa");
    if std::fs::read(&file).ok().as_deref() != Some(script.as_bytes()) {
        std::fs::DirBuilder::new()
            .recursive(true)
            .create(&ctx.bin)
            .ok()?;
        crate::shared::state::write_atomic(&file, script.as_bytes(), 0o755)?;
    }
    let path = std::env::var("PATH").unwrap_or_default();
    // The gh that knows the accounts of a machine with several.
    let gh = crate::code::github::typed::folder();
    let gh = gh.join("gh").exists().then(|| gh.display().to_string());
    let all = [Some(ctx.bin.clone()), gh, Some(path)]
        .into_iter()
        .flatten();
    let all: Vec<String> = all.filter(|part| !part.is_empty()).collect();
    Some(all.join(":"))
}

/// What a start made: its own worktree, and how many additional projects' worktrees.
type Made = std::cell::Cell<(bool, usize)>;

/// `launchWorktrees().undo` and `named`: what a failed start made removed, newest first, but a
/// worktree whose setup ran, which stays, named in the refusal.
fn undo(start: &Start, (own, extras): (bool, usize), refusal: Refusal) -> Refusal {
    let own = start.worktree.as_ref().filter(|_| own);
    let made: Vec<&crate::worktrees::create::Planned> = own
        .into_iter()
        .chain(start.additional[..extras].iter().map(|e| &e.planned))
        .collect();
    for planned in made.iter().rev().filter(|p| !p.keeps.get()) {
        crate::worktrees::create::discard(planned);
    }
    let kept: Vec<&str> = made
        .iter()
        .filter(|p| p.keeps.get())
        .map(|p| p.path.as_str())
        .collect();
    if kept.is_empty() {
        return refusal;
    }
    let (code, message) = refusal;
    (
        code,
        format!("{message}; kept {}, where setup ran", kept.join(", ")),
    )
}

/// What a start does besides the agent's command (launch.ts `Start`), settled before the record.
pub struct Start<'a> {
    /// Its own worktree to make first (mesa open --branch, a worker's).
    pub worktree: Option<crate::worktrees::create::Planned>,
    /// Its additional projects' worktrees, made next, in order (mesa open --with).
    pub additional: Vec<crate::sessions::start::additional::Extra>,
    /// The additional projects' worktrees the record has already (a wake's, a resume's), each
    /// with its project's skills linked in.
    pub carried: Vec<(String, crate::skills::service::Linker)>,
    /// The registered project's folder; none for General.
    pub project: Option<&'a str>,
    /// Its skills, linked into the folder before the agent starts (a project's session).
    pub skills: Option<crate::skills::service::Linker>,
    /// Codex's hooks: whether Mesa's SessionStart is there but not trusted, else core's refusal.
    pub codex_untrusted: Option<Result<bool, String>>,
    /// The agent's command line for the record as it stands.
    pub command: &'a dyn Fn(&Map<String, Value>) -> Option<String>,
    /// Run in the window the session has, which stays (a view switch, ADR-0029).
    pub in_place: bool,
}

/// `launchSession`: the record written, then started; when the start fails the record goes again
/// and core's refusal is returned.
pub fn launch(ctx: &Ctx, fields: Map<String, Value>, start: &Start) -> Option<Started> {
    launch_prepared(ctx, fields, start, &|r| Some(r))
}

/// `launchSession` with its `prepare`: the written record changed before it starts (a handoff's
/// goal and note); `None` from it is a step this port cannot do, said as core's internal error.
pub fn launch_prepared(
    ctx: &Ctx,
    fields: Map<String, Value>,
    start: &Start,
    prepare: &dyn Fn(Map<String, Value>) -> Option<Map<String, Value>>,
) -> Option<Started> {
    let created = create_record(ctx, fields)?;
    let id = created.get("id")?.as_str()?.to_owned();
    let made = std::cell::Cell::new((false, 0));
    let started = prepare(created).and_then(|r| start_session(ctx, r, start, &made));
    // A step that cannot be done here after the write is said as core's internal error.
    let started =
        started.unwrap_or_else(|| Err(("internal", format!("could not start session {id}"))));
    Some(started.map_err(|refusal| {
        // What the start made goes with the record, so a retry makes it again.
        let refusal = undo(start, made.get(), refusal);
        let sessions = Path::new(&ctx.sessions);
        // Its Setup sessions go on in the kept worktrees, with no parent left to name.
        for child in crate::sessions::record::store::readable(sessions).unwrap_or_default() {
            if child.get("parent").and_then(Value::as_str) == Some(id.as_str())
                && let Some(child) = child.get("id").and_then(Value::as_str)
            {
                let _ = crate::sessions::record::store::update(sessions, child, |_| {
                    vec![("parent", None)]
                });
            }
        }
        crate::sessions::record::store::remove(sessions, &id);
        refusal
    }))
}

/// `startSession` on a record already written (a wake's, a swap's, a queued one's): its window
/// started, or core's refusal, a worktree it made removed again; a step this port cannot do after the write is said as core's internal error.
pub fn start(ctx: &Ctx, record: Map<String, Value>, start: &Start) -> Started {
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let made = std::cell::Cell::new((false, 0));
    start_session(ctx, record, start, &made)
        .unwrap_or_else(|| Err(("internal", format!("could not start session {id}"))))
        .map_err(|refusal| undo(start, made.get(), refusal))
}

/// `findProject` for a session's project: its registered folder, none for General, or core's
/// not_found.
pub fn project_dir(
    call: &crate::cli::dispatch::Call,
    project: &str,
) -> Option<Result<Option<String>, Refusal>> {
    if project == GENERAL {
        return Some(Ok(None));
    }
    let registry = crate::projects::registry::registry(Path::new(
        &crate::profile::context::path_of(call, "registry"),
    ))?;
    Some(match registry.iter().find(|e| e["name"] == project) {
        Some(entry) => Ok(Some(entry["path"].as_str()?.to_owned())),
        None => Err((
            "not_found",
            format!("no project named {project}; see mesa projects"),
        )),
    })
}

/// `startSession` for a session with no worktree to make: its folder, skills and warnings, then
/// its window.
fn start_session(
    ctx: &Ctx,
    mut record: Map<String, Value>,
    start: &Start,
    made: &Made,
) -> Option<Started> {
    // Every start comes here, one a process that lives long makes too. A new window on a background
    // job starts nothing: the job runs.
    let runs = record
        .get("backgroundId")
        .is_some_and(crate::shared::formats::js_json::truthy);
    if !runs && let Err(refused) = crate::profile::managed::agents::session(&record) {
        return Some(Err((refused.code, refused.message)));
    }
    // sessionWorktree: made, then its setup run, or left to a Setup session; one whose setup
    // fails stays, out of `made`.
    let mut warnings: Vec<String> = Vec::new();
    let worktree_of = |planned: &crate::worktrees::create::Planned, warnings: &mut Vec<String>| {
        let (worktree, warning) = match crate::worktrees::create::make(planned)? {
            Ok(made) => made,
            Err(failure) => return Some(Err((failure.code, failure.message))),
        };
        if let Err(message) = crate::worktrees::create::setup(planned)? {
            return Some(Err(("usage", message)));
        }
        warnings.extend(warning);
        Some(Ok(worktree))
    };
    let sessions = Path::new(&ctx.sessions);
    let id = record.get("id")?.as_str()?.to_owned();
    let mut setup_session = None;
    // Its own worktree first, kept on the record at once.
    if let Some(planned) = &start.worktree {
        let worktree = match worktree_of(planned, &mut warnings)? {
            Ok(worktree) => worktree,
            Err(refusal) => return Some(Err(refusal)),
        };
        made.set((true, 0));
        record.insert("worktree".into(), worktree);
        record = crate::sessions::record::store::parse_record(&Value::Object(record))?;
        crate::sessions::record::store::write(sessions, &record)?;
        // At once, so a launch that fails later has setup running, as the kept worktree says.
        if planned.beside {
            let project = record.get("project")?.as_str()?.to_owned();
            let cwd = folder_of(&record, start.project).unwrap_or_else(|_| planned.path.clone());
            let at = (project.as_str(), start.project?, cwd.as_str());
            setup_session = beside(ctx, &id, at, planned, "Setup", &mut warnings)?;
            if let Some(child) = &setup_session {
                record.insert("setupSession".into(), json!(child));
                record = crate::sessions::record::store::parse_record(&Value::Object(record))?;
                crate::sessions::record::store::write(sessions, &record)?;
            }
        }
    }
    // createAdditional: each on the record as it is made, then its Setup session.
    for (i, extra) in start.additional.iter().enumerate() {
        let planned = &extra.planned;
        let worktree = match worktree_of(planned, &mut warnings)? {
            Ok(worktree) => worktree,
            Err(refusal) => return Some(Err(refusal)),
        };
        made.set((made.get().0, i + 1));
        crate::sessions::start::additional::added(&mut record, &extra.project, worktree);
        record = crate::sessions::record::store::parse_record(&Value::Object(record))?;
        crate::sessions::record::store::write(sessions, &record)?;
        if planned.beside {
            let at = (
                extra.project.as_str(),
                planned.repo.as_str(),
                planned.path.as_str(),
            );
            let name = format!("Setup {}", extra.project);
            beside(ctx, &id, at, planned, &name, &mut warnings)?;
        }
    }
    let setup_session = setup_session.as_deref();
    let text = |k: &str| record.get(k).and_then(Value::as_str);
    let kind = text("kind")?;
    let cwd = match folder_of(&record, start.project) {
        Ok(cwd) => cwd,
        Err(refusal) => return Some(Err(refusal)),
    };
    if !Path::new(&cwd).exists() {
        return Some(Err((
            "not_found",
            format!("{cwd} is gone: its agent has nowhere to run"),
        )));
    }
    for a in record
        .get("additional")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let path = a["worktree"]["path"].as_str().unwrap_or_default();
        if !Path::new(path).exists() {
            let other = a["project"].as_str().unwrap_or_default();
            return Some(Err((
                "not_found",
                format!("{other}'s worktree {path} is gone: the session works there too"),
            )));
        }
    }
    if kind != "terminal"
        && let Some(linker) = &start.skills
        && linker.with(record.get("skills")).link(&cwd).is_none()
    {
        warnings.push(format!("skills not synced into {cwd}"));
    }
    if let (Some(agent), Some(project)) = (text("agent"), start.project) {
        crate::agents::first_run::trust::before_start(
            agent,
            project,
            &cwd,
            &Path::new(&ctx.sessions).with_file_name("worktrees"),
        );
    }
    if kind != "terminal"
        && let Some(root) = Path::new(&ctx.sessions).parent()
    {
        crate::library::versions::take::beside(&ctx.profile, &root.to_string_lossy());
    }
    for extra in &start.additional {
        let folder = &extra.planned.path;
        if let Some(linker) = &extra.skills
            && linker.link(folder).is_none()
        {
            warnings.push(format!("skills not synced into {folder}"));
        }
    }
    for (folder, linker) in &start.carried {
        if linker.link(folder).is_none() {
            warnings.push(format!("skills not synced into {folder}"));
        }
    }
    match &start.codex_untrusted {
        Some(Err(message)) => return Some(Err(("invalid_config", message.clone()))),
        Some(Ok(true)) => warnings.push(
            "Review and trust Mesa's hooks in Codex; this session starts without the Mesa pointer"
                .into(),
        ),
        _ => {}
    }
    let dirs = crate::sessions::start::additional::dirs(&record);
    if text("agent").is_some_and(|a| {
        crate::agents::command::sandbox_override(
            a,
            &crate::agents::permission_modes::record_defaults(&ctx.config["agents"], &record),
            &dirs,
        )
    }) {
        warnings.push(crate::agents::command::SANDBOX_OVERRIDE_WARNING.into());
    }
    // A native background start: the job first, its window attached to it; stopped again when the
    // window does not open.
    let mut job = None;
    if record.get("background") == Some(&Value::Bool(true)) && !record.contains_key("backgroundId")
    {
        let id = match crate::agents::claude::background::start(
            ctx,
            &given(&record, setup_session),
            &cwd,
            start.project,
        )? {
            Ok(id) => id,
            Err(refusal) => return Some(Err(refusal)),
        };
        record.insert("backgroundId".into(), Value::String(id.clone()));
        job = Some(id);
        let kept =
            crate::sessions::record::store::parse_record(&Value::Object(record)).and_then(|r| {
                crate::sessions::record::store::write(Path::new(&ctx.sessions), &r).map(|_| r)
            });
        let Some(kept) = kept else {
            crate::agents::claude::background::stop(job.as_deref()?);
            return None;
        };
        record = kept;
    }
    let opened = open_started(ctx, record, setup_session, start, &cwd, warnings);
    if let Some(id) = job.filter(|_| !matches!(opened, Some(Ok(_)))) {
        crate::agents::claude::background::stop(&id);
    }
    opened
}

/// `openSetupBeside`: the Setup session that runs `planned`'s setup in `(project, dir, cwd)`, child
/// of `owner`, its id, the worktree kept once it opens; one that cannot open is a warning, and the
/// worktree waits for its setup to be run by hand.
fn beside(
    ctx: &Ctx,
    owner: &str,
    (project, dir, cwd): (&str, &str, &str),
    planned: &crate::worktrees::create::Planned,
    name: &str,
    warnings: &mut Vec<String>,
) -> Option<Option<String>> {
    let opened =
        crate::sessions::start::setup::open(ctx, owner, project, dir, cwd, &planned.setup, name)?;
    Some(match opened {
        Ok(id) => Some(id),
        Err((_, message)) => {
            planned.keeps.set(false);
            let path = &planned.path;
            warnings.push(format!(
                "setup did not start: {message}; run mesa worktrees rerun {project} {path}"
            ));
            None
        }
    })
}

/// The record as its agent is given it: its goal names its Setup session (notedGoal); the record
/// keeps its own.
fn given(r: &Map<String, Value>, setup_session: Option<&str>) -> Map<String, Value> {
    let mut given = r.clone();
    let goal = r.get("goal").and_then(Value::as_str);
    if let Some(noted) = crate::sessions::start::setup::noted_goal(goal, setup_session) {
        given.insert("goal".into(), json!(noted));
    }
    given
}

/// The rest of startSession: the record kept, its window opened.
fn open_started(
    ctx: &Ctx,
    record: Map<String, Value>,
    setup_session: Option<&str>,
    start: &Start,
    cwd: &str,
    warnings: Vec<String>,
) -> Option<Started> {
    let text = |k: &str| record.get(k).and_then(Value::as_str);
    let (id, agent, kind) = (text("id")?, text("agent")?, text("kind")?);
    let given = given(&record, setup_session);
    let structured = text("view") == Some("structured");
    // A Chat's host and a background job are given theirs where they start; what refuses them is said here.
    let folders: Vec<&str> = [Some(cwd), start.project].into_iter().flatten().collect();
    let (mode, off) = (text("permissionMode"), record.get("appsOff"));
    let only_reads = mode == Some(crate::agents::permission_modes::READ);
    let denied = match crate::agents::apps::denied(agent, &folders, off, only_reads) {
        Ok(denied) => denied,
        Err(refused) => return Some(Err((refused.code, refused.message))),
    };
    let needs_chat = crate::agents::command::needs_chat(agent, mode, off);
    if let Some(why) = needs_chat.filter(|_| !structured) {
        return Some(Err(("agent_unavailable", why)));
    }
    let mut with_mod = false;
    let command = if structured {
        // Without exec some shells stay the window's command, and a prompt is refused as for a shell.
        format!("exec {} host {id}", words(&ctx.me))
    } else if let Some(job) = text("backgroundId") {
        crate::agents::claude::background::attach(job)
    } else if agent == "claude" && kind == "interactive" {
        let mut settings = Map::new();
        if ctx.config["sessions"]["statusLineCost"] == true {
            let line = format!("{} statusline", words(&ctx.me));
            settings.insert(
                "statusLine".into(),
                json!({"type": "command", "command": line}),
            );
        }
        let mut hooks = crate::bots::advisor::plan::hooks(&record, &ctx.me).unwrap_or_default();
        // An older client could run the command synchronously and discard its output.
        if crate::agents::claude::installed_at_least(
            ctx.claude_version.get().map(String::as_str),
            "2.1.358",
        ) {
            crate::hooks::rewake::install(ctx, id, &mut hooks);
        }
        let installs = hooks.get("FileChanged").is_some();
        if hooks.is_object() {
            settings.insert("hooks".into(), hooks);
        }
        let mut command = (start.command)(&given)?;
        let folder = Path::new(&ctx.bin).with_file_name("claude-mod");
        if installs && let Some(with) = crate::hooks::person::with_mod(&command, &folder) {
            (command, with_mod) = (with, true);
        }
        if let Some(apps) = denied.claude {
            let apps = Map::from_iter([("deniedMcpServers".to_owned(), apps)]);
            if let Some(refusal) = apps_refusal(&with_settings(&command, &apps)) {
                return Some(Err(refusal));
            }
            settings.extend(apps);
        }
        with_settings(&command, &settings)
    } else {
        let refusal = |command: &String| apps_refusal(command).filter(|_| !denied.codex.is_empty());
        match denied.on_codex((start.command)(&given)?, "codex ") {
            Ok(command) => match refusal(&command) {
                Some(refusal) => return Some(Err(refusal)),
                None => command,
            },
            Err(refused) => return Some(Err((refused.code, refused.message))),
        }
    };
    let path = mesa_on_path(ctx)?;
    let mut env = vec![
        ("MESA_SESSION_ID".to_owned(), id.to_owned()),
        ("MESA_PROFILE".to_owned(), ctx.profile.clone()),
        ("PATH".to_owned(), path),
    ];
    if with_mod {
        let signal = crate::hooks::rewake::signal(Path::new(&ctx.sessions), id);
        env.push((
            crate::hooks::person::LOADED.to_owned(),
            signal.display().to_string(),
        ));
    }
    let log = if ctx.config["sessions"]["log"] == true {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&ctx.logs)
            .ok()?;
        Some(format!("{}/{id}.log", ctx.logs))
    } else {
        None
    };
    let line = window_command(
        agent,
        kind,
        &command,
        &goal_preparing(ctx, kind, given.get("goal").and_then(Value::as_str)),
    );
    let spec = crate::sessions::window::tmux::Spec {
        project: record["tmux"]["session"].as_str()?,
        window: record["tmux"]["window"].as_str()?,
        cwd,
        command: &line,
        env: &env,
        log: log.as_deref(),
    };
    let opened = if start.in_place {
        crate::sessions::window::tmux::respawn_window(&ctx.socket, &spec)
    } else {
        crate::sessions::window::tmux::open_window(&ctx.socket, &ctx.me, &ctx.profile, &spec)
    };
    if let Err(refusal) = opened {
        return Some(Err(refusal));
    }
    let warning = (!warnings.is_empty()).then(|| warnings.join("; "));
    Some(Ok((record, warning)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_commands_exec_the_agent() {
        assert_eq!(
            window_command("claude", "interactive", "exec claude x", "p; "),
            "p; unset NO_COLOR; exec claude x"
        );
        assert_eq!(
            window_command("codex", "interactive", "codex x", "p; "),
            "p; exec codex x"
        );
        assert_eq!(
            window_command("antigravity", "interactive", "umask 077; exec agy", "p; "),
            "p; umask 077; exec agy"
        );
        assert_eq!(
            window_command("codex", "interactive", "codex x", ""),
            "codex x"
        );
    }
}
