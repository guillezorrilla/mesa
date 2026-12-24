//! `mesa run` (sessions/run/index.ts `runSkill` over start.ts `startRun`): every refusal first
//! (the timeout, the session it is about and its project, the skill the project sees and enables
//! (`requireSkill`), its agent, the session's output for its input, a command too long for tmux),
//! then the guardrail on its prompt, then its window running the agent headless, its stdout into
//! the profile's runs/; then the wait for its end (sessions/run/end.rs).

use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, usage_error};
use crate::sessions::start::launch::{Ctx, GENERAL};
use crate::shared::process::shell_word;

/// Mesa's own pipeline skills.
pub(crate) const PIPELINE: [&str; 5] = [
    "import-notes",
    "vault-capture",
    "git-text",
    "cloud-logs",
    "bot-suggestions",
];

/// Those that only turn their input into text: no tool, no file.
const TEXT_ONLY: [&str; 2] = ["git-text", "bot-suggestions"];

/// What a Claude `bot-suggestions` run runs on.
pub(crate) const SUGGEST_MODEL: &str = "claude-sonnet-5-5";

/// `RUN_TIMEOUT_SECONDS`: 20 minutes.
const RUN_TIMEOUT: u64 = 20 * 60;

/// `INPUT_LINES`: how many of a session's last output lines a run about it is given.
const INPUT_LINES: usize = 1000;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // The CLI's wholeNumber, before core.
    if let Some(refused) = crate::sessions::record::lookups::whole_flag(call, "timeout") {
        return Some(refused);
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let timeout = match call.values.value("timeout") {
        // whole_flag has checked it; one past u64 waits as long as any.
        Some(seconds) => crate::shared::formats::schema::js_trim(seconds)
            .parse::<u64>()
            .unwrap_or(u64::MAX),
        None => RUN_TIMEOUT,
    };
    if timeout == 0 {
        let message = "the timeout is whole seconds, 1 or more, not 0";
        return Some(usage_error(json, message));
    }
    let input = RunInput {
        skill: call.arg("skill"),
        project: call.values.value("project"),
        session: call.values.value("session"),
        agent: call.values.value("agent"),
        args: call.rest("args"),
        input: None,
        code: None,
        model: None,
        flags: true,
        detached: false,
        yes: false,
        automation: None,
    };
    let ctx = Ctx::new(call, config)?;
    let started = match start(call, &ctx, &input, true)? {
        Ok(started) => started,
        Err(failure) => return Some(failure.answer(json)),
    };
    let runs = crate::profile::context::path_of(call, "runs");
    crate::sessions::run::end::wait_and_say(call, &ctx, &runs, started, timeout)
}

/// What a run takes (start.ts `RunInput`): the CLI's flags, or a caller's (an Ask's) stdin, code
/// folder and model. `flags`: whether the call's own --force and --yes are the run's.
pub struct RunInput<'a> {
    pub skill: &'a str,
    pub project: Option<&'a str>,
    pub session: Option<&'a str>,
    pub agent: Option<&'a str>,
    pub args: &'a [String],
    pub input: Option<String>,
    /// The registered project whose checkout a read-only run reads: its name and folder.
    pub code: Option<(String, String)>,
    pub model: Option<&'a str>,
    pub flags: bool,
    /// startRun alone past the guardrail as Mesa's own prompt (a capture at a turn's end): no
    /// receipt, no Decision log, not waited for; its outcome then holds only the run's `session`.
    pub detached: bool,
    /// An automation's approval, past a guardrail ask (runSkill's `yes`).
    pub yes: bool,
    /// The automation rule and run that start it (startRun's `automation`), kept on its record.
    pub automation: Option<Value>,
}

/// `runSkill` as a caller uses it (the GitTextRunner, an automation): the run started with
/// `input`, `on_start` told its session id, then waited on for up to RUN_TIMEOUT; its outcome
/// (`result`), or core's refusal.
pub fn run_text(
    call: &Call,
    config: Value,
    input: &RunInput,
    on_start: &dyn Fn(&str) -> Option<()>,
) -> Option<Result<Map<String, Value>, Failure>> {
    // An automation is the person's own rule; every other caller is Mesa starting an agent by itself.
    if input.automation.is_none()
        && let Err(refused) = crate::profile::managed::rules::on("headless.enabled")
    {
        return Some(Err(refused));
    }
    let ctx = Ctx::new(call, config)?;
    let started = match start(call, &ctx, input, false)? {
        Ok(started) => started,
        Err(failure) => return Some(Err(failure)),
    };
    if input.detached {
        let mut data = Map::new();
        let id = started.record.get("id").cloned().unwrap_or_default();
        data.insert("session".into(), id);
        return Some(Ok(data));
    }
    on_start(started.record["id"].as_str().unwrap_or_default())?;
    let runs = crate::profile::context::path_of(call, "runs");
    Some(crate::sessions::run::end::wait(
        call,
        &ctx,
        &runs,
        started,
        RUN_TIMEOUT,
    ))
}

/// git/message.ts `GitTextRunInfo` of a run's outcome: its session, how long it took, and its
/// cost when known.
pub fn run_info(result: &Map<String, Value>) -> Map<String, Value> {
    let mut info = Map::new();
    info.insert(
        "session".into(),
        result.get("session").cloned().unwrap_or(Value::Null),
    );
    info.insert(
        "durationMs".into(),
        result.get("durationMs").cloned().unwrap_or(Value::Null),
    );
    if let Some(cost) = result.get("costUsd") {
        info.insert("costUsd".into(), cost.clone());
    }
    info
}

/// startRun past the CLI's flags: every refusal, the guardrail (a person asked at the terminal
/// when `confirm`), then the run's window; what the wait takes, or the refusal already said.
fn start(
    call: &Call,
    ctx: &Ctx,
    input: &RunInput,
    confirm: bool,
) -> Option<Result<crate::sessions::run::end::Started<'static>, Failure>> {
    let skill = input.skill;
    // startRun: the session it is about, then its project.
    let mut about = None;
    if let Some(id) = input.session {
        if let Some(failure) = crate::sessions::record::lookups::session_failure(call, id) {
            return Some(Err(failure));
        }
        let Some(found) = crate::sessions::start::open::find(ctx, id)? else {
            return Some(Err(Failure::new("not_found", format!("no session {id}"))));
        };
        about = Some(found);
    }
    let text =
        |r: &Map<String, Value>, k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
    let id_of = |r: &Map<String, Value>| text(r, "id").unwrap_or_default();
    let about_project = about.as_ref().and_then(|a| text(a, "project"));
    if let Some(a) = &about
        && about_project.as_deref() == Some(GENERAL)
    {
        let message = format!(
            "session {} is General; skill runs require a project",
            id_of(a)
        );
        return Some(Err(Failure::new("usage", &message)));
    }
    let named = input.project.map(str::to_owned).or(about_project.clone());
    let general = named.as_deref() == Some(GENERAL);
    if general && !PIPELINE.contains(&skill) {
        let message = format!("only Mesa's own pipeline skills run in General, not {skill}");
        return Some(Err(Failure::new("usage", &message)));
    }
    let Some(named) = named else {
        let message =
            "pass --project <name>, or --session <id> to run it on that session's project";
        return Some(Err(Failure::new("usage", message)));
    };
    let mut selected = None;
    if !general {
        match crate::sessions::start::open::project_failure(call, &named) {
            Ok(found) => selected = Some(found),
            Err(code) => return Some(Err(code)),
        }
    }
    if let Some(a) = &about
        && about_project.as_deref() != Some(named.as_str())
    {
        let message = format!(
            "session {} is on {}, not {named}: a run about a session runs on its project",
            id_of(a),
            about_project.unwrap_or_default()
        );
        return Some(Err(Failure::new("usage", &message)));
    }
    let dir = selected.as_ref().map(|(dir, _)| dir.as_str());
    let file = selected
        .as_ref()
        .map_or(Value::Null, |(_, file)| file.clone());
    let label = if general { "General" } else { named.as_str() };
    if let Err(code) = refused(&ctx.config, label, dir, skill)? {
        return Some(Err(code));
    }
    // launchAgent: asked, else the project's, else the profile's default; then readyAgent.
    let agent = input
        .agent
        .or_else(|| file["agent"].as_str())
        .or_else(|| ctx.config["defaultAgent"].as_str())
        // ConfigSchema's default.
        .unwrap_or("claude")
        .to_owned();
    if crate::agents::command::binary(&agent).is_none() {
        let message = format!("unknown agent {agent}; agents are claude, codex, antigravity");
        return Some(Err(Failure::new("agent_unavailable", message)));
    }
    if let Some(why) = crate::sessions::start::open::probe(&agent) {
        return Some(Err(why));
    }
    let mode = ctx.config["run"]["permissionMode"].as_str();
    if agent == "claude"
        && !TEXT_ONLY.contains(&skill)
        && skill != "cloud-logs"
        && let Err(refused) =
            crate::profile::managed::agents::mode(&agent, mode.unwrap_or_default())
    {
        return Some(Err(refused));
    }
    let secrets = crate::decisions::guardrail::secrets(Some(&ctx.config))?;
    let given = match &about {
        _ if input.input.is_some() => input.input.clone(),
        None => None,
        Some(a) => match about_input(ctx, a, &secrets)? {
            Ok(input) => Some(input),
            Err(message) => return Some(Err(Failure::new("usage", message))),
        },
    };
    let args = input.args;
    let prefix = if agent == "codex" { "$" } else { "/" };
    let prompt = std::iter::once(format!("{prefix}{skill}"))
        .chain(args.iter().cloned())
        .collect::<Vec<_>>()
        .join(" ");
    // startRun: a model only for one of Mesa's own Claude runs, code only for a read-only one.
    if input.model.is_some() && lean_profile(skill).is_none() {
        let message = format!("only one of Mesa's own Claude runs takes a model, not {skill}");
        return Some(Err(Failure::new("usage", &message)));
    }
    if input.code.is_some() && skill != "cloud-logs" {
        let message = format!("only a read-only run reads a project's code, not {skill}");
        return Some(Err(Failure::new("usage", &message)));
    }
    // INFALLIBLE: a UUID only needs /dev/urandom.
    let agent_session_id =
        (agent == "claude").then(|| crate::shared::state::uuid().expect("a UUID"));
    let runs = crate::profile::context::path_of(call, "runs");
    let folder = match dir {
        Some(dir) => dir.to_owned(),
        None => crate::profile::context::path_of(call, "generalRuns"),
    };
    let command = |id: &str| {
        headless(
            ctx,
            &agent,
            agent_session_id.as_deref(),
            &prompt,
            &folder,
            id,
            input,
        )
    };
    let line = |id: &str| {
        let stdin = if given.is_some() {
            shell_word(&crate::agents::reading::run_result::input_file(&runs, id))
        } else {
            "/dev/null".to_owned()
        };
        format!(
            "exec {} <{stdin} >{}",
            command(id),
            shell_word(&crate::agents::reading::run_result::output_file(&runs, id))
        )
    };
    if let Some(message) = crate::sessions::start::launch::command_refusal(&line("xxxxxxxx")) {
        return Some(Err(Failure::new("usage", &message)));
    }
    // What the start links in and Codex's hooks, read before anything is written.
    let mut skills = None;
    if selected.is_some() {
        skills = Some(crate::skills::service::run_linker(
            call,
            Some(&named),
            Some(skill),
        )?);
    }
    let codex_untrusted = crate::sessions::start::open::codex_untrusted(ctx, &agent)?;
    let (caller, _) = crate::sessions::start::open::caller(ctx)?;
    let actor = caller.as_ref().and_then(|c| text(c, "id"));
    let run = Run {
        call,
        skill,
        project: input.project,
        session: input.session,
        agent: input.agent,
        flags: input.flags,
        yes: input.yes,
        scope_project: (!general).then(|| named.clone()).or(about_project),
        about: about.as_ref().and_then(|a| text(a, "id")),
        actor: actor.clone(),
        args,
        secrets: &secrets,
    };
    // A landing (skills/landing.rs, vault/capture/land.rs) is this port's when it reads the vault it lands in.
    // ConfigSchema requires the vault.
    let vault = ctx.config["vault"].as_str().unwrap_or_default();
    if run.about.is_some() && skill == "vault-capture" {
        crate::vault::capture::land::ready(vault)?;
    }
    let landing_project = (!general).then_some(named.as_str());
    if let Some((_, path)) =
        crate::skills::landing::landing_of(skill, run.about.as_deref(), landing_project)
    {
        crate::skills::landing::ready(vault, &path)?;
    }
    // Last, so a person is never asked about a run that would be refused anyway.
    let project = (!general).then_some(named.as_str());
    let overrides = [
        call.values.given("force"),
        call.values.given("yes") || input.yes,
        confirm,
    ];
    let (check, gate) = if input.detached {
        crate::decisions::guardrail::gate::pass_as_mesa(call, "run", &prompt, project)?
    } else {
        crate::decisions::guardrail::gate::pass_with(
            call, "run", skill, &prompt, project, overrides,
        )?
    };
    let how = match gate {
        crate::decisions::guardrail::gate::Gate::Through(how) => how,
        crate::decisions::guardrail::gate::Gate::Blocked(message) => {
            if !input.detached {
                run.blocked(ctx, &check, &message);
            }
            return Some(Err(
                Failure::new("guardrail_blocked", message).with(check.value())
            ));
        }
    };
    let made = |d: &str| {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(d)
    };
    let mkdir = |d: &str| {
        made(d).map_err(|e| Failure::internal(crate::shared::state::node_error(&e, "mkdir", d)))
    };
    if let Err(code) = mkdir(&runs) {
        return Some(Err(code));
    }
    if general {
        if let Err(code) = mkdir(&folder) {
            return Some(Err(code));
        }
        crate::skills::service::run_linker(call, None, Some(skill))?.link(&folder)?;
    }
    let mut fields = Map::new();
    fields.insert("kind".into(), json!("run"));
    if !general {
        fields.insert("project".into(), json!(named));
    }
    fields.insert("agent".into(), json!(agent));
    if let Some(id) = &agent_session_id {
        fields.insert("agentSessionId".into(), json!(id));
    }
    fields.insert("goal".into(), json!(prompt));
    if let Some(automation) = &input.automation {
        fields.insert("automation".into(), automation.clone());
    }
    if let Some(p) = &actor {
        fields.insert("parent".into(), json!(p));
    }
    if let Some(a) = &run.about {
        fields.insert("about".into(), json!(a));
    }
    if general {
        fields.insert("cwd".into(), json!(folder));
    }
    let start_command = |r: &Map<String, Value>| Some(line(&id_of(r)));
    let start = crate::sessions::start::launch::Start {
        carried: Vec::new(),
        additional: Vec::new(),
        worktree: None,
        project: dir,
        skills,
        codex_untrusted,
        command: &start_command,
        in_place: false,
    };
    let written = std::cell::RefCell::new(None::<String>);
    let prepare = |r: Map<String, Value>| {
        let id = id_of(&r);
        let id = id.as_str();
        if agent == "antigravity" {
            made(&ctx.logs).ok()?;
        }
        if let Some(input) = &given {
            let file = crate::agents::reading::run_result::input_file(&runs, id);
            crate::shared::state::write_atomic(Path::new(&file), input.as_bytes(), 0o600)?;
            *written.borrow_mut() = Some(file);
        }
        Some(r)
    };
    let started = crate::sessions::start::launch::launch_prepared(ctx, fields, &start, &prepare)?;
    let (record, warning) = match started {
        Ok(done) => done,
        Err((code, message)) => {
            if let Some(file) = written.borrow().as_deref() {
                let _ = std::fs::remove_file(file);
            }
            return Some(Err(Failure::new(code, message)));
        }
    };
    if input.detached {
        let (receipt, warning, opening) = (Value::Null, None, None);
        return Some(Ok(crate::sessions::run::end::Started {
            record,
            how,
            receipt,
            warning,
            opening,
        }));
    }
    let (receipt, receipt_warning, opening) = run.started(ctx, &record, &check, how);
    let warning = crate::sessions::start::launch::join_warnings(warning, receipt_warning);
    Some(Ok(crate::sessions::run::end::Started {
        record,
        how,
        receipt,
        warning,
        opening,
    }))
}

/// What a run's receipts say of it (runSkill's `recordStart` spec).
struct Run<'a> {
    call: &'a Call,
    skill: &'a str,
    project: Option<&'a str>,
    session: Option<&'a str>,
    agent: Option<&'a str>,
    /// Whether the call's --force and --yes are the run's.
    flags: bool,
    /// An automation's approval (`yes`).
    yes: bool,
    /// `scope.project`: the project given, else the session's.
    scope_project: Option<String>,
    about: Option<String>,
    actor: Option<String>,
    args: &'a [String],
    secrets: &'a [String],
}

impl Run<'_> {
    fn inputs(&self) -> Value {
        let mut inputs = Map::new();
        inputs.insert("skill".into(), json!(self.skill));
        if let Some(p) = self.project {
            inputs.insert("project".into(), json!(p));
        }
        if let Some(s) = self.session {
            inputs.insert("session".into(), json!(s));
        }
        inputs.insert("agent".into(), json!(self.agent));
        let args: Vec<String> = self
            .args
            .iter()
            .map(|a| crate::shared::text::redact::text(a, self.secrets))
            .collect();
        inputs.insert("args".into(), json!(args));
        for flag in ["force", "yes"] {
            if self.flags && self.call.values.given(flag) || flag == "yes" && self.yes {
                inputs.insert(flag.into(), json!(true));
            }
        }
        Value::Object(inputs)
    }

    fn argv(&self) -> Option<Vec<String>> {
        Some(
            crate::cli::dispatch::argv()?
                .iter()
                .map(|w| crate::shared::text::redact::text(w, self.secrets))
                .collect(),
        )
    }

    /// recorder.ts `failed` for guardrail_blocked: a blocked receipt with the guardrail's Decision.
    fn blocked(&self, ctx: &Ctx, check: &crate::decisions::guardrail::Check, message: &str) {
        let on = match (self.project, self.session) {
            (Some(p), _) => format!(" on {p}"),
            (None, Some(s)) => format!(" about session {s}"),
            _ => String::new(),
        };
        let action = crate::receipts::write::Action {
            kind_type: "skill",
            kind: "guardrail",
            summary: format!("Could not run skill {}{on}", self.skill),
            project: self.scope_project.clone(),
            session: self.about.clone(),
            actor: self.actor.clone(),
            agent: None,
            status: "blocked",
            decisions: crate::receipts::decision_entries::decision_entries(&check.decision),
            inputs: self.inputs(),
            outputs: json!({"error": {"code": "guardrail_blocked", "message": crate::shared::text::redact::text(message, self.secrets)}}),
            cost: None,
        };
        let _ = self.write(ctx, action);
    }

    /// recorder.ts `succeeded` for a start: kept only when an override let it through.
    fn started(
        &self,
        ctx: &Ctx,
        r: &Map<String, Value>,
        check: &crate::decisions::guardrail::Check,
        how: Option<&str>,
    ) -> (
        Value,
        Option<String>,
        Option<crate::sessions::end::receipt::Opening>,
    ) {
        let Some(how) = how else {
            return (Value::Null, None, None);
        };
        let text = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default();
        let project = text("project");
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
        outputs.insert("override".into(), json!(how));
        let about = r
            .get("about")
            .and_then(Value::as_str)
            .map(|a| format!(" about session {a}"))
            .unwrap_or_default();
        let action = crate::receipts::write::Action {
            kind_type: "skill",
            kind: "guardrail",
            summary: format!(
                "Started skill {} on {project}{about} as session {}",
                self.skill,
                text("id")
            ),
            project: (project != GENERAL).then(|| project.to_owned()),
            session: Some(text("id").to_owned()),
            actor: self.actor.clone(),
            agent: Some(text("agent").to_owned()),
            status: "ok",
            decisions: crate::receipts::decision_entries::decision_entries(&check.decision),
            inputs: self.inputs(),
            outputs: Value::Object(outputs),
            cost: None,
        };
        self.write(ctx, action)
    }

    /// recorder.ts `write`: the receipt, or the warning that says why there is none.
    fn write(
        &self,
        ctx: &Ctx,
        action: crate::receipts::write::Action,
    ) -> (
        Value,
        Option<String>,
        Option<crate::sessions::end::receipt::Opening>,
    ) {
        let Some(vault) = ctx.config["vault"].as_str().filter(|v| !v.is_empty()) else {
            return (
                Value::Null,
                Some("no receipt: the profile has no vault yet".into()),
                None,
            );
        };
        if crate::receipts::write::accepts_mesa_writes(Path::new(vault)) != Some(true) {
            let warning = format!("no receipt: {vault} is not a vault; run mesa vault init");
            return (Value::Null, Some(warning), None);
        }
        let written = self.argv().and_then(|argv| {
            let ms = crate::shared::state::now_ms();
            crate::receipts::write::write(Path::new(vault), &ctx.profile, &argv, action, ms)
        });
        match written {
            Some(receipt) => {
                // The receipt as sessionReceipt reads it back, for markRunEnded at the run's end.
                let opening = receipt["path"]
                    .as_str()
                    .and_then(|path| crate::receipts::store::read(Path::new(vault), path))
                    .map(|receipt| crate::sessions::end::receipt::Opening {
                        vault: Path::new(vault).to_path_buf(),
                        receipt,
                    });
                (receipt, None, opening)
            }
            None => (
                Value::Null,
                Some("no receipt: the receipt could not be written".into()),
                None,
            ),
        }
    }
}

/// The run's agent command (`AGENTS[agent].headless.command`), with the permissions its skill
/// gets: a text-only run none, a read-only run its few reads, else the profile's `run`; a
/// pipeline skill's run no vault saves; one of Mesa's own Claude runs its lean profile.
fn headless(
    ctx: &Ctx,
    agent: &str,
    session_id: Option<&str>,
    prompt: &str,
    folder: &str,
    id: &str,
    input: &RunInput,
) -> String {
    let (skill, model) = (input.skill, input.model);
    let code = input.code.as_ref().map(|(_, path)| path.as_str());
    let pipeline = PIPELINE.contains(&skill);
    let text_only = TEXT_ONLY.contains(&skill);
    let read_tools: Option<[&str; 3]> = (skill == "cloud-logs").then_some([
        "Bash(mesa logs gcp:*)",
        "Bash(mesa logs errors:*)",
        "Bash(mesa logs counts:*)",
    ]);
    let env = if pipeline {
        "env MESA_VAULT_READ_ONLY=1 "
    } else {
        ""
    };
    let prompt_word = shell_word(prompt);
    match agent {
        "codex" => {
            let managed = |key: &str| crate::profile::managed::agents::value(key);
            let policy = managed("agents.codex.approvalPolicy");
            // A run that only writes text needs no more, whatever the company allows.
            let sandbox = managed("agents.codex.sandbox").filter(|_| !text_only);
            format!(
                "{env}codex exec --json -C {} -c approval_policy={} -c sandbox_mode={} {prompt_word}",
                shell_word(folder),
                policy.as_deref().unwrap_or("never"),
                sandbox.as_deref().unwrap_or(match text_only {
                    true => "read-only",
                    false => "workspace-write",
                })
            )
        }
        "antigravity" => format!(
            "{env}agy --log-file {} --print {prompt_word} --output-format json",
            shell_word(&format!("{}/{id}.agy.log", ctx.logs))
        ),
        _ => {
            // A chosen model keeps the run profile's vault access and effort.
            let lean =
                lean_profile(skill).map(|(m, vault, effort)| (model.unwrap_or(m), vault, effort));
            let (mode, allowed): (String, Vec<String>) = if text_only {
                ("default".into(), vec![])
            } else if let Some(tools) = read_tools {
                (
                    "default".into(),
                    tools.iter().map(|t| (*t).to_owned()).collect(),
                )
            } else {
                let run = &ctx.config["run"];
                let allowed = run["allowedTools"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                (
                    run["permissionMode"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                    allowed,
                )
            };
            let mesa: Vec<String> = if lean.is_none_or(|(_, vault, _)| vault) {
                crate::agents::command::mesa_rules()
            } else {
                vec![]
            };
            let mut words = vec![
                format!("{env}claude -p"),
                prompt_word,
                format!(
                    "--session-id {} --output-format {}",
                    session_id.unwrap_or("undefined"),
                    if read_tools.is_some() {
                        "stream-json --verbose --include-partial-messages"
                    } else {
                        "json"
                    }
                ),
            ];
            if let Some((model, _, effort)) = lean {
                words.push(format!("--model {}", shell_word(model)));
                if let Some(e) = effort {
                    words.push(format!("--effort {e}"));
                }
                words.push("--strict-mcp-config".into());
                words.push("--setting-sources project,local".into());
                let settings = if read_tools.is_some() {
                    let guard = format!(
                        "{} hook ask-guard",
                        ctx.me
                            .iter()
                            .map(|w| shell_word(w))
                            .collect::<Vec<_>>()
                            .join(" ")
                    );
                    json!({"hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": guard}]}]}})
                } else {
                    json!({"disableAllHooks": true})
                };
                words.push(shell_word(&format!(
                    "--settings={}",
                    crate::shared::formats::js_json::compact(&settings)
                )));
            }
            if read_tools.is_some() {
                words.push(format!("--tools {}", shell_word("Bash,Read,Grep,Glob")));
            }
            if let Some(path) = code {
                words.push(format!("--add-dir {}", shell_word(path)));
            }
            words.push(format!("--permission-mode {}", shell_word(&mode)));
            let mut denied: Vec<&str> = Vec::new();
            if pipeline {
                denied.push("Bash(mesa vault save:*)");
            }
            if text_only {
                denied.extend(["Bash", "Edit", "MultiEdit", "Write", "NotebookEdit"]);
            }
            let secrets = code.map(secret_denies).unwrap_or_default();
            denied.extend(secrets.iter().map(String::as_str));
            if !denied.is_empty() {
                words.push("--disallowedTools".into());
                words.extend(denied.iter().map(|d| shell_word(d)));
            }
            let allowed: Vec<String> = mesa.into_iter().chain(allowed).collect();
            if !allowed.is_empty() {
                words.push("--allowedTools".into());
                words.extend(allowed.iter().map(|a| shell_word(a)));
            }
            words.join(" ")
        }
    }
}

/// `claudeRunProfile`: how one of Mesa's own Claude runs starts: its model, vault access, effort.
fn lean_profile(skill: &str) -> Option<(&'static str, bool, Option<&'static str>)> {
    match skill {
        "vault-capture" => Some(("haiku", true, None)),
        "git-text" => Some(("haiku", false, Some("low"))),
        "bot-suggestions" => Some((SUGGEST_MODEL, false, Some("low"))),
        "session-summary" => Some(("haiku", false, Some("low"))),
        "import-notes" => Some(("sonnet", true, None)),
        "cloud-logs" => Some(("sonnet", false, Some("low"))),
        _ => None,
    }
}

/// library.ts `SECRET_FILES`: files of a project a read-only run never reads, nor a bot's Home
/// that asks (bots/home/reads.rs).
pub(crate) const SECRET_FILES: [&str; 15] = [
    ".env*",
    "*.pem",
    "*.key",
    "*.p12",
    "*.pfx",
    "*.keystore",
    "*.jks",
    "id_rsa*",
    "id_ed25519*",
    "*credentials*",
    "secrets/**",
    ".git/config",
    ".npmrc",
    ".netrc",
    ".pgpass",
];

/// library.ts `secretDenies`: the rules that keep a read-only run's file tools off `folder`'s
/// secrets (`//` starts an absolute path in a Claude Code rule).
fn secret_denies(folder: &str) -> Vec<String> {
    ["Read", "Grep", "Glob"]
        .iter()
        .flat_map(|tool| {
            SECRET_FILES
                .iter()
                .map(move |f| format!("{tool}(/{folder}/**/{f})"))
        })
        .collect()
}

/// `aboutInput`: which session it is, its goal, then its last INPUT_LINES output lines as plain
/// text, redacted as they leave Mesa's files; the refusal when it has no output.
fn about_input(
    ctx: &Ctx,
    about: &Map<String, Value>,
    secrets: &[String],
) -> Option<Result<String, String>> {
    let text = |k: &str| about.get(k).and_then(Value::as_str);
    let id = text("id")?;
    let lines = crate::agents::reading::run_result::output_tail(&ctx.logs, id, Some(INPUT_LINES))
        .unwrap_or_default();
    if lines.is_empty() {
        return Some(Err(format!(
            "session {id} has no output to run on: logging was off when it started, or it has not started (see mesa logs {id})"
        )));
    }
    let ended = text("endedAt")
        .map(|e| format!(", ended {e}"))
        .unwrap_or_default();
    let mut all = vec![format!(
        "Mesa session {id} on {}, started {}{ended}.",
        text("project")?,
        text("startedAt")?
    )];
    if let Some(goal) = text("goal").filter(|g| !g.is_empty()) {
        all.push(format!("Its goal: {goal}"));
    }
    all.push(format!(
        "The last {} lines of its output log, as plain text:",
        lines.len()
    ));
    all.push(String::new());
    all.extend(lines);
    all.push(String::new());
    let whole = all.join("\n");
    Some(Ok(crate::shared::text::redact::whole(
        &whole, &ctx.home, secrets,
    )))
}

/// `requireSkill` over the skills a run of `skill` sees in `project` (its own folder `dir`;
/// none for General): the refusal, or `Ok` to go on; `None` for the original.
pub fn refused(
    config: &Value,
    project: &str,
    dir: Option<&str>,
    skill: &str,
) -> Option<Result<(), Failure>> {
    let library = crate::skills::service::in_library(skill)?;
    let own = match dir {
        Some(dir) => own_entry(dir, skill)?,
        None => false,
    };
    // readProjectFile: none without a mesa.yaml, else the project or its invalid_config.
    let file = match dir.filter(|d| Path::new(d).join("mesa.yaml").exists()) {
        Some(dir) => match crate::projects::registry::project_full(dir) {
            Ok(file) => file,
            Err(failure) => return Some(Err(failure)),
        },
        None => Value::Null,
    };
    let pipeline = PIPELINE.contains(&skill);
    // skills.list(project, skill): the profile's, agent-guidelines while guidelines are on, the
    // mesa.yaml's, and a pipeline skill for its own run.
    let named = |list: &Value| {
        list.as_array()
            .is_some_and(|l| l.iter().any(|s| s == skill))
    };
    let guidelines = skill == "agent-guidelines" && config["sessions"]["guidelines"] == true;
    let enabled = named(&config["skills"]) || guidelines || named(&file["skills"]) || pipeline;
    let refused = if !library && !own {
        format!(
            "no skill {skill} in the library or in {project}'s own skills; see mesa skills list {project}"
        )
    } else if pipeline && own {
        format!(
            "{project} has a skill entry of its own named {skill}, so the run would not load Mesa's; rename or remove its .claude/skills/{skill} or .agents/skills/{skill}"
        )
    } else if library && !enabled {
        format!(
            "skill {skill} is not enabled for {project}: add it to the profile's skills (mesa config set skills) or to its mesa.yaml skills"
        )
    } else {
        return Some(Ok(()));
    };
    Some(Err(Failure::new("usage", refused)))
}

/// Whether the project's own skill folders (`.claude/skills`, `.agents/skills`) hold an entry
/// `skill` that is not a link: a link may be Mesa's (listSkills leaves those out), so it is the
/// original's to judge, as is a folder that is not one.
fn own_entry(dir: &str, skill: &str) -> Option<bool> {
    let mut own = false;
    for folder in [".claude/skills", ".agents/skills"] {
        let folder = Path::new(dir).join(folder);
        let Ok(meta) = std::fs::metadata(&folder) else {
            continue;
        };
        if !meta.is_dir() {
            return None;
        }
        let entry = folder.join(skill);
        match std::fs::symlink_metadata(&entry) {
            Err(_) => {}
            // A link Mesa made into its library is the library's skill, not the project's own.
            Ok(m) if m.file_type().is_symlink() => {
                own |= !crate::skills::service::mesa_link(&entry.to_string_lossy());
            }
            Ok(_) => own = true,
        }
    }
    Some(own)
}
