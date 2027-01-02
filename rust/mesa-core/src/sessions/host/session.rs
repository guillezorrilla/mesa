//! `mesa host <session>` (sessions/host/host.ts `hostSession`, ADR-0029): a Structured session's
//! agent run in its tmux window through its runner (agents/runner.rs), every line it prints and
//! every message Mesa sends it journalled (journal.ts), its socket open to Mesa (sessions/host/client.rs), and a
//! one-line status where the TUI would be. The command answers nothing: the status is its stdout.

use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use crate::agents::antigravity::own::Own;
use crate::agents::only_reads::OnlyReads;
use crate::agents::runner::{Runner, Signal};
use crate::cli::dispatch::Call;
use crate::cli::output::usage_error;

/// What the status line shows, and whether a turn runs.
struct Status {
    model: String,
    doing: String,
    cost: f64,
    busy: bool,
    /// The conversation id on the record (Codex and Antigravity pick their own).
    recorded: Option<String>,
    /// The newest complete list, including an empty list, for this host only.
    catalog: Option<Vec<Value>>,
    /// The turn's Codex `rateLimits` snapshots: one that ends on a limit of the plan or of its
    /// model marks the session `limited`.
    limits: crate::usage::limits::codex_turn::CodexTurn,
    /// What the host logs as its agent's hooks do not say it.
    unhooked: Option<super::unhooked::Log>,
}

/// Where the host writes: the session's journal and record, and the profile's Plan limits.
struct Session {
    id: String,
    journal: PathBuf,
    sessions: PathBuf,
    limits: PathBuf,
}

impl Session {
    fn conversation(&self) -> Option<String> {
        let record = crate::sessions::record::store::record(&self.sessions, &self.id).ok()?;
        Some(record.get("agentSessionId")?.as_str()?.to_owned())
    }

    /// One entry with its time and a sent message, agent event or catalog snapshot.
    fn journal(&self, key: &str, value: Value) {
        let mut entry = Map::new();
        entry.insert("at".into(), json!(crate::shared::state::now_iso()));
        entry.insert(key.into(), value);
        let line = format!(
            "{}\n",
            crate::shared::formats::js_json::compact(&Value::Object(entry))
        );
        let _ = std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(self.journal.parent().unwrap_or(Path::new(".")));
        let file = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&self.journal);
        if let Ok(mut file) = file {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

/// journal.ts `journalPath`: the journal file of session `id`, which the host appends to.
pub fn journal_file(call: &Call, id: &str) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "journals")).join(format!("{id}.jsonl"))
}

/// readJournal's text, empty when there is none.
pub fn read_journal(file: &Path) -> Option<String> {
    match std::fs::read(file) {
        Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        Err(_) => None,
    }
}

/// readJournal's lines of journal `text`.
pub fn journal_lines(text: &str) -> Vec<&str> {
    text.split('\n').filter(|l| !l.is_empty()).collect()
}

/// The status line, redrawn in place: Structured, the model, what the agent does, its list price.
fn show(s: &Status) {
    let cost = if s.cost != 0.0 {
        crate::shared::formats::js_json::usd(s.cost, Some(2))
    } else {
        String::new()
    };
    let parts = ["Structured view", &s.model, &s.doing, &cost];
    let line: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    let mut out = std::io::stdout();
    let _ = write!(out, "\r\x1b[2K{}", line.join(" - "));
    let _ = out.flush();
}

/// host.ts's `send`: journalled, then written; whether it waits for the turn running.
fn send(
    s: &mut Status,
    session: &Session,
    runner: &Runner,
    text: &str,
    images: &[String],
    send_id: Option<&str>,
) -> bool {
    let queued = s.busy;
    s.busy = true;
    let mut sent = json!({"type": "user", "text": text});
    if !images.is_empty() {
        sent["images"] = json!(images);
    }
    if let Some(id) = send_id {
        sent["sendId"] = json!(id);
    }
    session.journal("sent", sent);
    runner.send(text, images);
    s.doing = "working".into();
    queued
}

/// The images a `send` request comes with.
fn images_of(request: &Value) -> Vec<String> {
    let images = request["images"].as_array().into_iter().flatten();
    let paths = images.filter_map(Value::as_str);
    paths.map(str::to_owned).collect()
}

/// setup-session.ts `notedGoal`: the goal with the note naming its Setup session.
fn noted_goal(goal: Option<&str>, setup: Option<&str>) -> Option<String> {
    let goal = goal.filter(|g| !g.is_empty())?;
    match setup.filter(|s| !s.is_empty()) {
        Some(setup) if !goal.starts_with(['/', '$']) => Some(format!(
            "{goal}\n\nWorktree setup runs in your child Setup session {setup} (mesa show {setup} --json): check it before relying on what it installs."
        )),
        _ => Some(goal.to_owned()),
    }
}

/// `mesa host <session>`: hosts the session's agent until it ends. Refused for a session that is
/// not a Structured one, and while a host or another claude runs its
/// conversation; a conversation that has started is resumed, a new one gets its goal first.
pub fn host(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let sessions = PathBuf::from(crate::profile::context::path_of(call, "sessions"));
    let record = match crate::sessions::record::store::record(&sessions, id) {
        Ok(record) => record,
        Err(failure) => return Some(failure.answer(json)),
    };
    let text = |k: &str| record.get(k).and_then(Value::as_str);
    let agent = text("agent").unwrap_or_default().to_owned();
    if text("view") != Some("structured") || crate::agents::command::binary(&agent).is_none() {
        let message = format!("session {id} is not a Structured session");
        return Some(usage_error(json, &message));
    }
    let session_id = text("agentSessionId");
    let claude = agent == "claude";
    if claude && session_id.is_none_or(str::is_empty) {
        return Some(usage_error(
            json,
            &format!("session {id} has no Claude session id"),
        ));
    }
    if let Err(refused) = crate::profile::managed::agents::starts(&agent) {
        return Some(refused.answer(json));
    }
    // shortcut: Codex's listing reads rollouts, not processes, and Antigravity has none, so only a
    // second host is refused for them (the socket); a TUI on the conversation outside Mesa is not seen.
    if claude {
        let running = crate::sessions::native::discover::claude_listed()?
            .into_iter()
            .find(|p| {
                Some(p.id.as_str()) == session_id && p.pid.is_some_and(|n| n != 0.0) && !p.stopped
            });
        if let Some(pid) = running.and_then(|p| p.pid) {
            let message = format!(
                "claude already runs session {id}'s conversation (pid {}); stop it first",
                crate::shared::formats::js_json::number_text(pid)
            );
            return Some(usage_error(json, &message));
        }
    }
    // Codex's thread exists once it has an id; Claude's conversation once it has a transcript.
    let transcript = match session_id {
        Some(sid) if claude => crate::usage::readers::transcript("claude", sid)?,
        _ => None,
    };
    let resume = transcript.is_some() || (!claude && session_id.is_some());
    // A fork's own conversation is there once it has started.
    let fork = text("forkOf").filter(|_| !resume);
    let dirs = crate::sessions::start::additional::dirs(&record);
    let deny = crate::bots::advisor::link::deny_again(call, &agent, &record);
    let reads = crate::bots::home::reads::of(&record);
    let launch = crate::agents::command::Launch {
        defaults: &crate::agents::permission_modes::record_defaults(&config["agents"], &record),
        model: text("model"),
        effort: text("effort"),
        reads: reads.as_deref(),
    };
    let mode = text("mode").filter(|m| !m.is_empty());
    let mut acp = crate::agents::command::acp_start(&launch, mode);
    let mut args = crate::agents::command::host_args(&agent, &launch, mode, &dirs, &deny);
    if agent == "codex" {
        let profile = crate::profile::context::current(call);
        args.extend(crate::agents::codex::shell_identity(id, &profile));
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    let project = text("project")
        .and_then(|name| crate::sessions::start::launch::project_dir(call, name)?.ok()?);
    let folders: Vec<&str> = cwd.to_str().into_iter().chain(project.as_deref()).collect();
    let only_reads = crate::agents::claude_rules::only_reads(&launch);
    let off = record.get("appsOff");
    let apps = match crate::agents::apps::denied(&agent, &folders, off, only_reads) {
        Ok(denied) => denied,
        Err(refused) => return Some(refused.answer(json)),
    };
    args.extend(apps.codex);
    let hooks = crate::shared::self_path::me()
        .and_then(|me| crate::bots::advisor::plan::hooks(&record, &me));
    let mut settings = serde_json::Map::new();
    if let Some(hooks) = hooks.filter(|_| claude) {
        settings.insert("hooks".into(), hooks);
    }
    if transcript.is_some_and(|file| crate::agents::claude::code_mode::on(&file)) {
        settings.insert("env".into(), crate::agents::claude::code_mode::env());
    }
    if let Some(apps) = apps.claude {
        settings.insert("deniedMcpServers".into(), apps);
    }
    if !settings.is_empty() {
        let settings = crate::shared::formats::js_json::compact(&Value::Object(settings));
        args.push(format!("--settings={settings}"));
    }
    let socket =
        Path::new(&crate::profile::context::path_of(call, "hosts")).join(format!("{id}.sock"));
    let session = Arc::new(Session {
        id: id.to_owned(),
        journal: journal_file(call, id),
        sessions,
        limits: crate::usage::limits::plan_limits::file(call),
    });
    let goal = noted_goal(text("goal"), text("setupSession")).filter(|_| {
        !resume
            && fork.is_none()
            && !record.contains_key("resumedFrom")
            && super::mode_kept::started_at(&record).is_empty()
    });
    // The socket first: a second host is refused before it starts an agent on the conversation.
    let listener = match crate::sessions::host::client::serve(&socket) {
        Ok(listener) => listener,
        Err(failure) => return Some(failure.answer(json)),
    };
    let own = match (agent == "antigravity")
        .then(|| Own::of(&record, &cwd, &socket))
        .transpose()
    {
        Ok(own) => own.flatten(),
        Err(failure) => return Some(failure.answer(json)),
    };
    if let Some(own) = &own {
        args.extend(own.args());
        let roots = [
            own.root().to_owned(),
            Path::new(&crate::profile::context::home()).join(".gemini"),
        ];
        let folders = reads.as_deref().unwrap_or_default();
        acp.only_reads = only_reads.then(|| {
            let library = crate::agents::only_reads::library();
            OnlyReads::of(&cwd, folders, &roots, &library)
        });
    }
    let learns = acp.only_reads.clone();
    let own_folder = own.as_ref().map(|own| own.root().to_owned());
    let status = Arc::new(Mutex::new(Status {
        model: text("model").unwrap_or_default().to_owned(),
        doing: "starting".into(),
        cost: 0.0,
        busy: false,
        recorded: session_id.map(str::to_owned),
        catalog: None,
        limits: Default::default(),
        unhooked: (agent != "claude").then(|| super::unhooked::Log::new(call, id, &agent, &config)),
    }));
    let launched = crate::agents::runner::Launch {
        session_id,
        resume,
        fork_point: fork.and(text("forkPoint")),
        fork,
        args,
        own_reads: agent == "codex" && record.contains_key("bot"),
        acp,
    };
    let runner = crate::agents::runner::start(&agent, &launched);
    if agent == "codex" {
        let (modes, carried) = super::codex_modes::Modes::of(call, &record);
        for mode in modes.given().into_iter().filter(|_| carried) {
            session.journal("sent", json!({"type": "mode", "mode": mode}));
        }
        runner.set_model(launch.model, launch.effort);
        modes.give(&runner);
    }
    {
        let mut s = lock(&status);
        match goal {
            Some(goal) => {
                send(&mut s, &session, &runner, &goal, &[], None);
            }
            None => s.doing = "idle".into(),
        }
        show(&s);
    }
    let (on_status, on_session, watched) = (status.clone(), session.clone(), agent.clone());
    let chat_call = call.clone();
    let replies = runner.clone();
    let project = text("project").map(str::to_owned);
    let watched_project = project.clone();
    let exited = runner.watch(move |line, signal| {
        // Kept as the text it was when it is not JSON (or JSON serde_json is unsure of).
        let raw = match crate::shared::formats::js_json::parse(line) {
            Some(Some(value)) => crate::shared::formats::js_json::as_js(&value),
            _ => json!(line),
        };
        if replies.connectors_reply(&raw) {
            return;
        }
        let mut s = lock(&on_status);
        // Claude's SessionStart hook can move the conversation during a request.
        if claude && (raw["type"] == "control_response" || raw["subtype"] == "init") {
            let current = on_session.conversation();
            if current != s.recorded {
                s.recorded = current;
                s.catalog = None;
            }
        }
        let discovery = replies.catalog_reply(&raw, s.recorded.as_deref());
        if discovery == Some(false) {
            return;
        }
        // A reader can switch views as soon as the open reply makes the controls visible.
        if let Some(sid) = signal.as_ref().and_then(|s| s.session_id.as_deref())
            && !sid.is_empty()
            && s.recorded.as_deref() != Some(sid)
            && let Some(Ok(_)) =
                crate::sessions::record::store::update(&on_session.sessions, &on_session.id, |_| {
                    vec![("agentSessionId", Some(json!(sid)))]
                })
        {
            s.recorded = Some(sid.to_owned());
            s.catalog = None;
        }
        // Codex Chat reports compaction here. Its next prompt hook can supply fresh context.
        if watched == "codex"
            && raw["method"] == "item/completed"
            && raw["params"]["item"]["type"] == "contextCompaction"
        {
            crate::sessions::record::store::edit(&on_session.sessions, &on_session.id, |r| {
                if !r.contains_key("task") || r["agent"] != "codex" {
                    return false;
                }
                r.insert("pinRefresh".into(), json!(true));
                true
            });
        }
        // Apply both pushed lists and discovery replies in stream order under the same lock.
        if let Some(mut commands) = crate::agents::commands::offered(&watched, &raw, None) {
            if claude && discovery.is_some() && let Some(previous) = &s.catalog {
                crate::agents::commands::keep_skills(&mut commands, previous);
            }
            if discovery.is_some() && s.catalog.as_ref() != Some(&commands) {
                on_session.journal("catalog", json!({
                    "agent":watched, "project":watched_project, "session_id":s.recorded, "commands":commands
                }));
            }
            s.catalog = Some(commands);
        }
        if discovery.is_some() {
            return; // The raw reply can contain account details.
        }
        on_session.journal("event", raw.clone());
        if let Some(log) = &mut s.unhooked {
            log.saw(&raw);
        }
        crate::usage::limits::plan_limits::observe(
            &on_session.limits,
            &watched,
            &raw,
            &on_session.id,
        );
        if let Some(snapshot) = crate::usage::limits::codex_snapshot::rate_limits(&raw) {
            s.limits.saw(snapshot);
        }
        let Some(signal) = signal else { return };
        let ended = signal.turn_ended;
        apply(&chat_call, &mut s, &on_session, signal);
        if ended {
            crate::sessions::input::chat::advance(&chat_call, &on_session.id);
        }
        show(&s);
    });
    let (on_status, on_session, on_runner) = (status.clone(), session.clone(), runner.clone());
    let asked_of = agent.clone();
    crate::sessions::host::client::answer_each(listener, move |request| {
        let kind = request["type"].as_str().unwrap_or_default();
        if kind == "ping" {
            return json!({"ok": true});
        }
        if kind == "reads" {
            let tool = request["tool"].as_str().unwrap_or_default();
            let said = match &own {
                Some(own) => Some(own.servers.connectors(tool)),
                None => on_runner.connectors(),
            };
            let reads =
                said.is_some_and(|all| crate::agents::claude::connectors::only_reads(&all, tool));
            if let Some(own) = learns.as_ref().filter(|_| reads) {
                own.learn(tool);
            }
            return json!({"ok": true, "reads": reads});
        }
        if kind == "commands" {
            let conversation = if claude {
                on_session.conversation()
            } else {
                lock(&on_status).recorded.clone()
            };
            on_runner.refresh_commands(conversation);
            let s = lock(&on_status);
            return json!({"ok":true,"agent":asked_of,"project":project,"session_id":s.recorded,"commands":s.catalog});
        }
        let mut s = lock(&on_status);
        let text = |k: &str| request[k].as_str();
        // Asked again here: anything on this Mac can write to the socket.
        let mode = text("mode").filter(|_| kind == "mode");
        if let Some(mode) = mode
            && let Err(refused) = crate::profile::managed::agents::mode(&asked_of, mode)
        {
            return json!({"ok": false, "error": refused.message});
        }
        let reply = if kind == "send" {
            let delivery = text("delivery");
            if delivery == Some("next") && s.busy {
                return json!({"ok":false,"busy":true,"error":"Another turn started"});
            }
            if delivery == Some("steer") && asked_of == "codex" {
                let prompt = text("text").unwrap_or_default();
                let images = images_of(request);
                let Some(verdict) = on_runner.steer(prompt, &images) else {
                    return json!({"ok":false,"error":"Codex has no active turn to steer"});
                };
                drop(s);
                return match verdict.recv_timeout(std::time::Duration::from_secs(4)) {
                    Ok(true) => {
                        on_session.journal("sent",json!({"type":"user","text":prompt,"images":images,"sendId":request["sendId"]}));
                        json!({"ok":true})
                    }
                    Ok(false) => json!({"ok":false,"error":"Codex refused this steer"}),
                    Err(_) => {
                        json!({"ok":false,"unsure":true,"error":"Codex did not confirm this steer"})
                    }
                };
            }
            let queued = send(
                &mut s,
                &on_session,
                &on_runner,
                text("text").unwrap_or_default(),
                &images_of(request),
                text("sendId"),
            );
            json!({"ok": true, "queued": queued})
        } else {
            on_session.journal("sent", request.clone());
            let request_id = text("requestId").unwrap_or_default();
            if matches!(kind, "allow" | "deny")
                && let Some(log) = &mut s.unhooked
            {
                log.resolved(request_id);
            }
            match kind {
                "allow" => {
                    on_runner.allow(request_id, &request["input"], request.get("permissions"))
                }
                "deny" => {
                    let why = text("message").unwrap_or_default();
                    let heard = on_runner.deny(request_id, why);
                    // Antigravity ends its turn on a denial and Codex goes on with it, and neither
                    // hears a reason: a typed one is its next message.
                    let typed = !why.is_empty() && why != super::structured::DENIED;
                    if !heard && typed {
                        send(&mut s, &on_session, &on_runner, why, &[], None);
                    }
                }
                "interrupt" => {
                    if let Some(log) = &mut s.unhooked {
                        log.interrupted();
                    }
                    on_runner.interrupt()
                }
                "model" => {
                    if let Some(model) = text("model") {
                        s.model = model.to_owned();
                    }
                    on_runner.set_model(text("model"), text("effort"))
                }
                "mode" => on_runner.set_permission_mode(text("mode").unwrap_or_default()),
                _ => on_runner.stop(),
            }
            s.doing = if s.busy { "working" } else { "idle" }.into();
            json!({"ok": true})
        };
        show(&s);
        reply
    });
    let code = exited.join().ok().flatten();
    let _ = std::fs::remove_file(&socket);
    if let Some(folder) = own_folder {
        Own::remove(&folder, Path::new(&crate::profile::context::home()));
    }
    let mut s = lock(&status);
    s.doing = match code {
        Some(code) if code != 0 => format!("ended (exit {code})"),
        _ => "ended".into(),
    };
    show(&s);
    println!();
    let _ = std::io::stdout().flush();
    Some(ExitCode::SUCCESS)
}

fn lock(s: &Mutex<Status>) -> std::sync::MutexGuard<'_, Status> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// What one event's signal changes: the status, and the record's conversation id when the
/// agent picked its own (kept for resume and for Terminal view).
fn apply(call: &Call, s: &mut Status, session: &Session, signal: Signal) {
    if let Some(model) = signal.model.filter(|m| !m.is_empty()) {
        s.model = model;
    }
    if let Some(doing) = signal.doing.filter(|d| !d.is_empty()) {
        s.doing = doing;
    }
    if signal.turn_ended {
        s.busy = false;
        // Claude's turn ends reach the record through its hooks; Codex's limit is in its stream, as is
        // a failed turn of an agent without a hook for one.
        let limit = s.limits.ended(&s.model);
        let failed = match limit {
            Some(_) => Some("It hit a usage limit.".to_owned()),
            None => signal.failed,
        };
        let _ = crate::sessions::record::store::update(&session.sessions, &session.id, |r| {
            let agent = r.get("agent").and_then(Value::as_str);
            let mut patch = match limit {
                Some(resets) => {
                    vec![("limited", Some(crate::usage::limits::message::mark(resets)))]
                }
                None if r.contains_key("limited") && agent == Some("codex") => {
                    vec![("limited", None)]
                }
                None => Vec::new(),
            };
            if let Some(said) = failed.as_deref().filter(|_| agent != Some("claude")) {
                let record = Value::Object(r.clone());
                let checked = crate::bots::checks::failed(call, &record, Some(said));
                patch.extend(checked.map(|checked| ("checked", Some(checked))));
            }
            patch
        });
    }
    if let Some(cost) = signal.cost {
        s.cost = cost;
    }
}
