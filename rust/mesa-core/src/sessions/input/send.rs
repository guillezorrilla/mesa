//! A guarded prompt goes to the Structured host or waits for the recipient's own agent hook.
//! A live Terminal window may contain a draft in any state, including idle.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::handoff::{Outcome, UNCERTAIN};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::record::store::GENERAL_PROJECT;

/// states.ts WAITING_STATES.
pub fn waiting(r: &Value) -> bool {
    matches!(
        r["lastState"]["state"].as_str(),
        Some("waiting-permission" | "waiting-question")
    )
}

/// caller.ts `callerOf` (sessions/record/store.rs), the record as a value.
pub fn caller(call: &Call, dir: &Path) -> Option<(Option<Value>, bool)> {
    let (r, inside) =
        crate::sessions::record::store::caller(&crate::profile::context::name(call)?, dir)?;
    Some((r.map(Value::Object), inside))
}

/// `store.find`: none for an id that is not a session's or has no record; `None` when one does
/// not read here.
pub fn find(dir: &Path, id: &str) -> Option<Option<Value>> {
    if !crate::profile::context::is_session_id(id) {
        return Some(None);
    }
    crate::sessions::record::store::find(dir, id)?
        .ok()
        .map(|r| r.map(Value::Object))
}

const RELAY: &str = "[mesa] from session ";

pub(crate) fn relayed(text: &str) -> bool {
    let Some((id, rest)) = text.strip_prefix(RELAY).and_then(|s| s.split_once(" (")) else {
        return false;
    };
    crate::profile::context::is_session_id(id)
        && rest
            .lines()
            .next()
            .is_some_and(|line| line.contains("), an agent, not the person."))
}

/// The line a prompt from another session starts with (send.ts `header`).
pub(crate) fn header(sender: &Value) -> String {
    let id = sender["id"].as_str().unwrap_or_default();
    let project = crate::sessions::record::store::project_label(
        sender["project"].as_str().unwrap_or(GENERAL_PROJECT),
    );
    format!(
        "{RELAY}{id} ({project}), an agent, not the person. Reply only if it asks for an answer: mesa send {id} \"<reply>\""
    )
}

/// The agent's pause between typed text and its Enter (agents.ts `submitDelayMs`).
pub fn submit_delay(agent: &str) -> u64 {
    if agent == "claude" { 0 } else { 300 }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    deliver(call, call.one("session")?, call.one("prompt")?, &[], false)
}

/// input.ts `send`'s answer when it sent: sendPrompt's result (woke merged in), its receipt, and
/// the warning the recorder joins.
pub struct Delivered {
    pub result: Map<String, Value>,
    pub receipt: Value,
    pub warning: Option<String>,
}

/// Why a send did not go: a failure to answer with.
pub enum Refused {
    Failed(Failure),
}

/// A refusal before anything was typed. Other errors can follow a successful send.
pub(crate) fn typed_nothing(failure: &Failure) -> bool {
    matches!(failure.code, "guardrail_blocked" | "usage")
        || failure
            .details
            .as_ref()
            .is_some_and(|d| d["safeNoSend"] == true)
}

/// `mesa send`'s refusal of a session whose agent is gone.
fn ended() -> Failure {
    Failure::new("not_found", "session ended; use mesa resume").with(json!({"safeNoSend": true}))
}

/// input.ts `send` of `prompt` and `images` to session `id`, printed; `plain` words it as a command that
/// sends something else does (recordedOutput over the result, `sent N characters to <id>`).
pub fn deliver(
    call: &Call,
    id: &str,
    prompt: &str,
    images: &[String],
    plain: bool,
) -> Option<ExitCode> {
    let json = call.json;
    let flags = Flags {
        images,
        ..flags(call)
    };
    let done = match sent_as(call, id, prompt, None, flags)? {
        Ok(done) => done,
        Err(Refused::Failed(failure)) => return Some(failure.answer(json)),
    };
    let r = &done.result;
    if r.get("waiting").is_some_and(|w| w == "paused") {
        let text = crate::bots::home::held::said(r["bot"].as_str().unwrap_or_default());
        return Some(say_data(json, &Value::Object(r.clone()), &text));
    }
    let mut data = if plain {
        r.clone()
    } else {
        let mut data = Map::new();
        for key in [
            "sent", "session", "from", "chars", "override", "woke", "queued", "waiting", "via",
        ] {
            if let Some(v) = r.get(key) {
                data.insert(key.into(), v.clone());
            }
        }
        data
    };
    let chars = &r["chars"];
    let mut text = match r.get("woke") {
        _ if r.get("via").is_some_and(|via| via == "codex-queue") => {
            format!("Codex accepted {chars} characters for {id}")
        }
        _ if r.get("waiting").is_some_and(|w| w == "uncertain") => {
            format!("delivery to {id} is uncertain")
        }
        _ if r["sent"] == false => format!("queued {chars} characters for {id}"),
        Some(_) if !plain => format!("woke {id}, then sent {chars} characters to {id}"),
        _ => format!("sent {chars} characters to {id}"),
    };
    if let Some(from) = r.get("from").and_then(Value::as_str).filter(|_| !plain) {
        text.push_str(&format!(" from {from}"));
    }
    if r.contains_key("queued") && r["sent"] == true && !r.contains_key("via") && !plain {
        text.push_str(", queued until its turn ends");
    }
    data.insert("receipt".into(), done.receipt);
    // The recorder's warning, in the result's own place when it has one.
    if let Some(warning) = &done.warning {
        text.push_str(&format!("\nwarning: {warning}"));
        data.insert("warning".into(), json!(warning));
    }
    Some(say_data(json, &Value::Object(data), &text))
}

/// input.ts `send` of `prompt` to session `id`, with the call's flags and the review notes it
/// carries (kept in its receipt).
pub fn sent(
    call: &Call,
    id: &str,
    prompt: &str,
    notes: Option<&Value>,
) -> Option<Result<Delivered, Refused>> {
    sent_as(call, id, prompt, notes, flags(call))
}

/// `sent`, held for a bot that is paused, with its options given.
pub(super) fn sent_as(
    call: &Call,
    id: &str,
    prompt: &str,
    notes: Option<&Value>,
    flags: Flags,
) -> Option<Result<Delivered, Refused>> {
    match crate::bots::home::held::to_session(call, id, prompt, &flags) {
        Ok(None) => sent_with(call, id, prompt, notes, flags),
        Ok(Some(held)) => Some(Ok(Delivered {
            result: held,
            receipt: Value::Null,
            warning: None,
        })),
        Err(failure) => Some(Err(Refused::Failed(failure))),
    }
}

/// The options `mesa send`'s flags say.
pub fn flags(call: &Call) -> Flags<'_> {
    Flags {
        force: call.values.given("force"),
        yes: call.values.given("yes"),
        from: call.values.value("from"),
        no_from: call.values.given("no-from"),
        asks: true,
        ..Default::default()
    }
}

/// input.ts `send`'s options: what the call's flags say, or what an automation passes.
#[derive(Default)]
pub struct Flags<'a> {
    pub force: bool,
    pub yes: bool,
    pub from: Option<&'a str>,
    pub no_from: bool,
    /// A person may be asked at the terminal (`confirm`).
    pub asks: bool,
    /// This call just answered the prompt the record still shows (`mesa reports deny`), so a
    /// waiting state is no refusal: a denial fires no hook to clear it (ADR-0003).
    pub answered: bool,
    /// What waited for a paused bot, typed as it is resumed: checked when it was held.
    pub resumes: bool,
    /// The image files a Structured session's agent is given with the prompt.
    /// A Chat submission, correlated with the journal independently of its words.
    pub send_id: Option<&'a str>,
    pub delivery: Option<&'a str>,
    /// The task to start when a Terminal hook takes this message.
    pub follow: Option<&'a str>,
    pub images: &'a [String],
}

/// Who a prompt is from, and the session whose window this mesa runs in.
pub struct Sender {
    pub sender: Option<Value>,
    window: Option<Value>,
    in_window: bool,
}

/// input.ts `senderOf`: the session `flags` name, else the window's own while it has not ended.
pub fn sender(call: &Call, dir: &Path, flags: &Flags) -> Option<Result<Sender, Failure>> {
    if flags.no_from && flags.from.is_some() {
        let message = "pass --from or --no-from, not both";
        return Some(Err(Failure::new("usage", message)));
    }
    if flags.from == Some("") {
        return Some(Err(Failure::new("usage", "--from needs a session id")));
    }
    let (window, in_window) = caller(call, dir)?;
    let ended = |r: &Value| crate::shared::formats::js_json::truthy(&r["endedAt"]);
    let sender = match flags.from {
        Some(from) => {
            let Some(found) = find(dir, from)? else {
                let message = format!("no session {from} to send from; see mesa sessions");
                return Some(Err(Failure::new("not_found", message)));
            };
            if ended(&found) {
                let message =
                    format!("session {from} has ended, so a reply to it would go nowhere");
                return Some(Err(Failure::new("usage", message)));
            }
            Some(found)
        }
        None => window.clone().filter(|w| !flags.no_from && !ended(w)),
    };
    Some(Ok(Sender {
        sender,
        window,
        in_window,
    }))
}

/// Why words that Codex accepted wait.
pub(crate) const CODEX_STOPPED: &str = "Codex has this message, so do not send it again. Its last turn was stopped, so it waits until someone types a message in that Terminal.";

/// The commands whose text a person wrote, when a person runs them. Others send what Mesa, a bot, an
/// automation or a file says, and `review send` notes that do not say who wrote them.
const PERSON_WRITES: [&str; 6] = [
    "send",
    "image send",
    "bots ask",
    "bots chats start",
    "bots items comment",
    "reports reply",
];

/// `sent` with its options given.
pub fn sent_with(
    call: &Call,
    id: &str,
    prompt: &str,
    notes: Option<&Value>,
    flags: Flags,
) -> Option<Result<Delivered, Refused>> {
    let Flags {
        force,
        yes,
        from,
        no_from,
        asks,
        answered,
        resumes,
        send_id,
        delivery,
        follow,
        images,
    } = flags;
    // Whoever sends: a hook and a delivery come past no gate.
    if let Err(refused) = crate::signin::may_work() {
        return Some(Err(Refused::Failed(refused)));
    }
    // The surface a person sent it from, set by a caller in this process (the phone's listener).
    let via = call.values.value("via");
    let dir = crate::profile::context::path(call, "sessions")?;
    let dir = Path::new(&dir);
    // store.get: core's not_found for no record, its reason for one that does not read.
    let mut r = match crate::sessions::record::store::find(dir, id)? {
        Ok(Some(r)) => Value::Object(r),
        Ok(None) => {
            let message = if crate::profile::context::is_foreign_id(id) {
                format!("{id}: session not managed by mesa")
            } else {
                format!("no session {id}")
            };
            return Some(Err(Refused::Failed(Failure::new("not_found", &message))));
        }
        Err(()) => {
            return Some(Err(Refused::Failed(
                crate::sessions::record::store::rules_refusal(dir, id)?,
            )));
        }
    };
    if r.get("endedAt").is_some() {
        return Some(Err(Refused::Failed(ended())));
    }
    if !resumes {
        match crate::bots::home::held::paused_home(call, &r) {
            Ok(None) => {}
            Ok(Some(bot)) => {
                let message = crate::bots::home::held::refusal(bot["name"].as_str()?);
                return Some(Err(Refused::Failed(Failure::new("usage", message))));
            }
            Err(failure) => return Some(Err(Refused::Failed(failure))),
        }
    }
    // ensureBackgroundView: a background session with no live view gets one.
    if let Err(failure) = crate::agents::claude::background::ensure_view(call, r.as_object()?) {
        return Some(Err(Refused::Failed(failure)));
    }
    let typed = crate::shared::text::untrusted::typeable(prompt);
    let empty = crate::shared::formats::schema::js_trim(&typed).is_empty();
    // wakeFirst: a sleeping session woken, then its agent given up to WAKE_WAIT_MS to take input;
    // the send types either way.
    let woke = if crate::shared::formats::js_json::truthy(&r["sleeping"]) && !empty {
        let config = match crate::profile::config::opened(call) {
            Ok(config) => config,
            Err(failure) => return Some(Err(Refused::Failed(failure))),
        };
        let ctx = crate::sessions::start::launch::Ctx::new(call, config)?;
        let mut warning = None;
        match crate::sessions::start::resume::wake::wake(call, &ctx, r.as_object()?.clone())? {
            Ok((_, w)) => warning = w,
            // Another send or the app woke it first: wait for its agent all the same.
            Err((code, message)) => {
                if crate::sessions::record::store::get(dir, id)
                    .is_none_or(|n| n.contains_key("sleeping"))
                {
                    return Some(Err(Refused::Failed(Failure::new(code, &message))));
                }
            }
        }
        r = Value::Object(crate::sessions::record::store::get(dir, id)?);
        let since = r["events"]
            .as_array()
            .and_then(|e| e.iter().rfind(|e| e["type"] == "woke"))
            .and_then(|e| e["at"].as_str())
            .unwrap_or_default()
            .to_owned();
        let events = crate::profile::context::path(call, "events")?;
        let late =
            (!crate::sessions::start::resume::wake::agent_started(Path::new(&events), id, &since))
                .then(|| format!("session {id} woke, but its agent did not report ready in 30 s"));
        Some(crate::sessions::start::launch::join_warnings(warning, late))
    } else {
        None
    };
    if empty {
        return Some(Err(Refused::Failed(Failure::new(
            "usage",
            "nothing to send: the prompt is empty",
        ))));
    }
    if r["agent"] == "terminal" {
        let message = format!("session {id} is a plain terminal; type into it directly");
        return Some(Err(Refused::Failed(Failure::new("usage", &message))));
    }
    if r["kind"] == "run" {
        let message = format!(
            "session {id} is a skill run (mesa run), which takes no prompt: its agent reads no input and ends by itself"
        );
        return Some(Err(Refused::Failed(Failure::new("usage", &message))));
    }
    if r["agent"] == "codex"
        && r["view"] == "structured"
        && let Some(why) = crate::agents::commands::hosted_refusal(id, &typed)
    {
        return Some(Err(Refused::Failed(Failure::new("usage", why))));
    }
    let Sender {
        sender,
        window,
        in_window,
    } = match self::sender(call, dir, &flags)? {
        Ok(from) => from,
        Err(failure) => return Some(Err(Refused::Failed(failure))),
    };
    if sender.as_ref().is_some_and(|s| s["id"] == id) {
        return Some(Err(Refused::Failed(Failure::new(
            "usage",
            format!("session {id} cannot send to itself"),
        ))));
    }
    let pane = match crate::sessions::window::tmux::found_window(call, &r) {
        Ok(pane) => pane,
        Err(failed) => return Some(Err(Refused::Failed(failed.into()))),
    };
    let Some(pane) = pane.filter(|p| p["dead"] != true) else {
        return Some(Err(Refused::Failed(ended())));
    };
    let command = pane["command"].as_str().unwrap_or_default();
    if !force && crate::sessions::window::tmux::is_shell(command) {
        let message = format!("session {id} runs {command}, not its agent; --force sends anyway");
        return Some(Err(Refused::Failed(Failure::new("usage", &message))));
    }
    let agent = sender.is_some() || window.is_some() || in_window;
    // The record is as the last look at the session left it: a Chat's journal says it was answered.
    let done = || {
        r["view"] == "structured"
            && matches!(
                crate::sessions::host::structured::found(call, &r),
                Some(None)
            )
    };
    if waiting(&r) && !answered && (agent || !force) && !done() {
        let state = r["lastState"]["state"].as_str().unwrap_or_default();
        let message = if agent {
            format!("session {id} is {state}; a person answers it there (mesa attach {id})")
        } else {
            format!("session {id} is {state}; answer it there (mesa attach {id}), or --force")
        };
        return Some(Err(Refused::Failed(Failure::new("usage", &message))));
    }
    let project = r["project"].as_str()?;
    let scope = (project != GENERAL_PROJECT).then_some(project);
    let structured = r["view"] == "structured";
    if send_id.is_some() && !structured {
        return Some(Err(Refused::Failed(Failure::usage(
            "Chat delivery requires Structured view",
        ))));
    }
    let hosts = crate::profile::context::path(call, "hosts")?;
    // A stop, an override or another surface keeps a receipt: what it needs is settled before the
    // gate logs.
    let receipt = if crate::decisions::guardrail::check(call, &typed, scope)?.verdict == "allow"
        && via.is_none()
    {
        None
    } else {
        let config = match crate::profile::config::opened(call) {
            Ok(config) => config,
            Err(failure) => return Some(Err(Refused::Failed(failure))),
        };
        let secrets = crate::profile::config::secrets(&config);
        let (short, argv) = crate::receipts::write::receipt_text(prompt, &secrets)?;
        let vault = crate::receipts::write::vault_for(call)?;
        Some((
            short,
            argv,
            vault,
            secrets,
            crate::profile::context::name(call)?,
        ))
    };
    // Gated from here: nothing below goes to the original.
    let (check, gate) = crate::decisions::guardrail::gate::pass_with(
        call,
        "send",
        id,
        &typed,
        scope,
        [force || resumes, yes, asks],
    )?;
    // The send's receipt (input.ts `send`'s record): its inputs, and who it is about.
    let action = |summary: String, status: &'static str, outputs: Value| {
        let (short, ..) = receipt.as_ref()?;
        let mut inputs = Map::new();
        inputs.insert("session".into(), json!(id));
        inputs.insert("prompt".into(), json!(short));
        inputs.insert("force".into(), json!(force));
        if yes {
            inputs.insert("yes".into(), json!(true));
        }
        if let Some(from) = from {
            inputs.insert("from".into(), json!(from));
        }
        if no_from {
            inputs.insert("noFrom".into(), json!(true));
        }
        if let Some(notes) = notes {
            inputs.insert("notes".into(), notes.clone());
        }
        if let Some(via) = via {
            inputs.insert("via".into(), json!(via));
        }
        Some(crate::receipts::write::Action {
            kind_type: "action",
            kind: "guardrail",
            summary,
            project: Some(project.to_owned()),
            session: Some(id.to_owned()),
            agent: (r["agent"] != "terminal")
                .then(|| r["agent"].as_str().unwrap_or_default().to_owned()),
            actor: window
                .as_ref()
                .and_then(|w| w["id"].as_str())
                .map(str::to_owned),
            status,
            decisions: crate::receipts::decision_entries::decision_entries(&check.decision),
            inputs: Value::Object(inputs),
            outputs,
            cost: None,
        })
    };
    let override_ = match gate {
        crate::decisions::guardrail::gate::Gate::Through(o) => o,
        crate::decisions::guardrail::gate::Gate::Blocked(message) => {
            // recorder.ts `failed`: a guardrail stop keeps its receipt, written or not.
            if let Some((_, argv, Ok(vault), secrets, profile)) = &receipt {
                let error = json!({"code": "guardrail_blocked", "message": crate::shared::text::redact::text(&message, secrets)});
                let summary = format!("Could not send to session {id}");
                if let Some(a) = action(summary, "blocked", json!({"error": error})) {
                    crate::receipts::write::write(
                        vault,
                        profile,
                        argv,
                        a,
                        crate::shared::state::now_ms(),
                    );
                }
            }
            return Some(Err(Refused::Failed(
                Failure::new("guardrail_blocked", &message).with(check.value()),
            )));
        }
    };
    let text = match &sender {
        Some(s) => format!("{}\n{typed}", header(s)),
        None => typed.clone(),
    };
    let sender_id = sender.as_ref().and_then(|r| r["id"].as_str());
    // Codex has the words and keeps them until someone types there.
    let mut stopped = false;
    let (queued, outcome) = if structured {
        let socket = Path::new(&hosts).join(format!("{id}.sock"));
        let mut request = json!({"type": "send", "text": text});
        if let Some(send_id) = send_id {
            request["sendId"] = json!(send_id);
            request["delivery"] = json!(delivery.unwrap_or("send"));
        }
        if !images.is_empty() {
            request["images"] = json!(images);
        }
        let request = crate::shared::formats::js_json::compact(&request);
        let Some(reply) =
            crate::sessions::host::client::ask(&socket, &request).filter(|r| !r.is_null())
        else {
            return Some(Err(Refused::Failed(ended())));
        };
        if !crate::shared::formats::js_json::truthy(&reply["ok"]) {
            let error = crate::sessions::host::client::js_string(&reply["error"]);
            if !crate::shared::formats::js_json::truthy(&reply["unsure"]) {
                let mut details = json!({"safeNoSend": true});
                if delivery == Some("next") && reply["busy"] == true {
                    details["busy"] = json!(true);
                }
                let message = format!("session {id}: {error}; send again");
                return Some(Err(Refused::Failed(
                    Failure::new("not_found", &message).with(details),
                )));
            }
            let message = format!("session {id}: {error}; it may have been sent");
            return Some(Err(Refused::Failed(Failure::new(
                "agent_unavailable",
                &message,
            ))));
        }
        (reply["queued"] == true, Outcome::Accepted)
    } else {
        if text.encode_utf16().count() > super::queue::CONTEXT_CHARS {
            return Some(Err(Refused::Failed(Failure::usage(
                "message too long for a Terminal hook, send a shorter message or switch to Chat",
            ))));
        }
        let person = !agent
            && (PERSON_WRITES.contains(&call.name.as_str()) || follow.is_some())
            && crate::profile::person::started_this();
        use crate::agents::codex::queue as codex;
        let native = match command {
            // A follow-up's own words say what Mesa does with it, and its task starts at a hook.
            "codex" if person && follow.is_none() => codex::for_person(call, &r),
            "codex" => codex::idle(call, &r),
            _ => None,
        };
        stopped = native.as_ref().is_some_and(|thread| thread.stopped);
        let outcome = match super::queue::add(
            call,
            &super::queue::terminal(call),
            id,
            &text,
            yes,
            super::queue::Origin {
                sender: sender_id,
                task: follow,
                person,
            },
            native,
        ) {
            Ok(outcome) => outcome,
            Err(reason) => {
                return Some(Err(Refused::Failed(
                    Failure::internal(format!("could not queue for {id}: {reason}"))
                        .with(json!({"safeNoSend": true})),
                )));
            }
        };
        (true, outcome)
    };
    if outcome == Outcome::Retry && r["agent"] == "claude" && r.get("backgroundId").is_none() {
        // Only a change signal leaves the locked inbox. Older Terminals still use turn hooks.
        crate::hooks::rewake::notify(dir, id);
    }
    let accepted = outcome == Outcome::Accepted;
    let chars = typed.chars().count();
    let problems = if accepted {
        recorded(dir, id, sender_id, chars, None, false).1
    } else {
        Vec::new()
    };
    let from_id = json!(sender_id);
    // sendPrompt's result, then the wake's merged in (input.ts `send`).
    let typed_warning = (!problems.is_empty()).then(|| {
        format!(
            "the host accepted the prompt, but {}; do not send it again",
            problems.join("; ")
        )
    });
    let mut result = Map::new();
    result.insert("sent".into(), json!(accepted));
    if !accepted {
        result.insert(
            "waiting".into(),
            json!(if outcome == Outcome::Retry {
                "hook"
            } else {
                "uncertain"
            }),
        );
    } else if !structured {
        result.insert("via".into(), json!("codex-queue"));
        if stopped {
            result.insert("waiting".into(), json!("typed-turn"));
        }
    }
    result.insert("session".into(), json!(id));
    result.insert("project".into(), json!(project));
    result.insert("from".into(), from_id.clone());
    result.insert("chars".into(), json!(chars));
    if let Some(o) = override_ {
        result.insert("override".into(), json!(o));
    }
    if queued {
        result.insert("queued".into(), json!(true));
    }
    if let Some(w) = &typed_warning {
        result.insert("warning".into(), json!(w));
    }
    if let Some(wake_warning) = &woke {
        result.insert("woke".into(), json!(true));
        if let Some(w) = crate::sessions::start::launch::join_warnings(
            typed_warning.clone(),
            wake_warning.clone(),
        ) {
            result.insert("warning".into(), json!(w));
        }
    }
    // recorder.ts `succeeded`: an override, or a send from another surface, keeps the send's
    // receipt (keepSuccess).
    let mut kept = Value::Null;
    let mut receipt_warning = None;
    if let Some((_, argv, vault, _, profile)) = receipt
        .clone()
        .filter(|_| override_.is_some() || via.is_some())
    {
        let verb = if structured { "Sent" } else { "Queued" };
        let mut summary = format!("{verb} {chars} characters to session {id}");
        if let Some(from) = from_id.as_str() {
            summary.push_str(&format!(" from {from}"));
        }
        let mut outputs = json!({"chars": chars, "from": from_id});
        if woke.is_some() {
            outputs["woke"] = json!(true);
        }
        if queued {
            outputs["queued"] = json!(true);
        }
        if let Some(o) = override_ {
            outputs["override"] = json!(o);
        }
        if let Some(via) = via {
            outputs["via"] = json!(via);
        }
        if let Some(a) = action(summary, "", outputs) {
            (kept, receipt_warning) = crate::receipts::write::kept(vault, &profile, &argv, a);
        }
    }
    let pending = match outcome {
        Outcome::Accepted => stopped.then(|| CODEX_STOPPED.to_owned()),
        Outcome::Uncertain => Some(UNCERTAIN.to_owned()),
        Outcome::Retry => Some(format!(
            "Waiting for an agent hook. Check mesa queue list {id} --json. If still queued, check mesa hooks status and start a turn."
        )),
    };
    let warnings: Vec<String> = pending
        .into_iter()
        .chain(typed_warning)
        .chain(woke.flatten())
        .chain(receipt_warning)
        .collect();
    Some(Ok(Delivered {
        result,
        receipt: kept,
        warning: (!warnings.is_empty()).then(|| warnings.join("; ")),
    }))
}

/// Only the host or a successful hook write counts as a send. A cancelled queue entry does not.
pub(super) fn recorded(
    dir: &Path,
    id: &str,
    sender: Option<&str>,
    chars: usize,
    task: Option<&str>,
    labelled: bool,
) -> (bool, Vec<String>) {
    let at = crate::shared::state::now_iso();
    let mut problems = Vec::new();
    let mut event = json!({"type":"send", "at":at, "chars":chars});
    if let Some(task) = task {
        event["task"] = json!(task);
    }
    // The person's words, which the agent was told are not the person's.
    if labelled {
        event["labelled"] = json!(true);
    }
    if let Some(sender) = sender {
        event["from"] = json!(sender);
    }
    let received = add_event(dir, id, event, &mut problems);
    if let Some(sid) = sender {
        if received {
            let sent = json!({"type": "sent", "at": at, "chars": chars, "to": id});
            add_event(dir, sid, sent, &mut problems);
        } else {
            problems.push(format!("no sent event on {sid}"));
        }
    }
    (received, problems)
}

/// send.ts `addEvent`: one event onto record `id` under its lock, or why not as a problem.
pub fn add_event(dir: &Path, id: &str, event: Value, problems: &mut Vec<String>) -> bool {
    let kind = event["type"].as_str().unwrap_or_default().to_owned();
    let added = crate::sessions::record::store::update(dir, id, |current| {
        let mut events = current
            .get("events")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        events.push(event);
        vec![("events", Some(Value::Array(events)))]
    });
    let why = match added {
        Some(Ok(_)) => return true,
        Some(Err(message)) => message,
        None => "its record is locked by another mesa process".to_owned(),
    };
    problems.push(format!("no {kind} event on {id} ({why})"));
    false
}
