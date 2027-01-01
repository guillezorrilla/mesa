//! `mesa chat` without --follow (sessions/native/chat.ts sessionChat and chatMessages, over
//! sessions/native/responses.ts sessionResponses): a session's newest replies with the person's
//! prompts and commands among them and the runs of steps between, oldest first; a Structured
//! session's with its journal folded in (sessions/host/live_chat.rs).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::reading::turns::{Step, StepKind, in_folder};
use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::sessions::host::chat_merge::History;
use crate::sessions::native::responses::{Responses, Said};
use crate::shared::formats::schema::js_trim;

/// CHAT_COUNT and a step line's length.
const CHAT_COUNT: usize = 20;
const LINE: usize = 160;

/// One chat message; a news prompt of Child reports carries them read back (`reports`).
pub fn message(id: &str, at: Option<&str>, text: &str, from: &str) -> Value {
    let mut m = json!({"id": id, "at": at, "text": text, "from": from});
    if from == "you"
        && let Some(reports) = crate::reports::prompt::read_prompt(text)
    {
        m["reports"] = json!(reports);
    }
    m
}

/// `clip`: at most `max` code points, cut and ended with `...`.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let head: String = text.chars().take(max - 3).collect();
    format!(
        "{}...",
        head.trim_end_matches(crate::shared::formats::schema::is_js_space)
    )
}

/// stepLine: a step as its run lists it, with the workers its `mesa worker` call started.
fn step_line(step: &Step, workers: Vec<String>) -> Value {
    let mut line = plain_step_line(step);
    super::work::inspect(step, &mut line);
    if !workers.is_empty() {
        line["workers"] = json!(workers);
    }
    line
}

fn plain_step_line(step: &Step) -> Value {
    let (status, line) = match &step.kind {
        StepKind::Thought { text } => (
            step.status,
            crate::agents::reading::turns::first_line_of(text),
        ),
        StepKind::Edit {
            path,
            added,
            removed,
            ..
        } => (step.status, format!("Edited {path} +{added} -{removed}")),
        StepKind::Tool { kind: "script", .. } => (step.status, script_line(step)),
        StepKind::Tool { name, target, .. } => (
            step.status,
            js_trim(&format!(
                "{name} {}",
                crate::agents::reading::turns::first_line_of(target)
            ))
            .to_owned(),
        ),
    };
    let mut line = json!({"id": step.id, "status": status, "line": clip(&line, LINE)});
    if is_script(step) {
        line["script"] = json!(true);
    }
    line
}

/// What a Code Mode script set out to do, as the agent described it.
fn script_line(step: &Step) -> String {
    match &step.kind {
        StepKind::Tool { target, .. } if !target.is_empty() => clip(target, LINE),
        _ => "Ran a script".to_owned(),
    }
}

fn is_script(step: &Step) -> bool {
    matches!(step.kind, StepKind::Tool { kind: "script", .. })
}

/// step-words.ts runSentence: a run in one sentence, its clauses in first-seen order; a script
/// counts only when nothing it did is there to count, and one alone reads as what it set out to do.
fn run_sentence(steps: &[&Step]) -> String {
    let mut clauses: Vec<(&str, usize)> = Vec::new();
    let mut edited: Vec<&str> = Vec::new();
    if let [step] = steps
        && is_script(step)
    {
        return script_line(step);
    }
    let only_scripts = steps.iter().all(|s| is_script(s));
    for step in steps.iter().filter(|s| only_scripts || !is_script(s)) {
        let key = match &step.kind {
            StepKind::Tool { kind, .. } => kind,
            StepKind::Edit { path, .. } => {
                if !edited.contains(&path.as_str()) {
                    edited.push(path);
                }
                "edit"
            }
            StepKind::Thought { .. } => "thought",
        };
        match clauses.iter_mut().find(|(k, _)| *k == key) {
            Some(clause) => clause.1 += 1,
            None => clauses.push((key, 1)),
        }
    }
    let counted = |verb: &str, n: usize, one: &str, many: &str| {
        format!("{verb} {n} {}", if n == 1 { one } else { many })
    };
    let words: Vec<String> = clauses
        .iter()
        .map(|&(key, n)| match key {
            "edit" => counted("Edited", edited.len(), "file", "files"),
            "answer" => counted("Answered", n, "question", "questions"),
            "thought" if n == 1 => "Thought".to_owned(),
            "thought" => format!("Thought {n} times"),
            "plan" if n == 1 => "Updated the plan".to_owned(),
            _ => {
                let (done, one, many) = match key {
                    "read" => ("Read", "file", "files"),
                    "search" => ("Searched", "time", "times"),
                    "list" => ("Listed", "folder", "folders"),
                    "command" => ("Ran", "command", "commands"),
                    "web" => ("Searched the web", "time", "times"),
                    "agent" => ("Ran", "agent", "agents"),
                    "script" => ("Ran", "script", "scripts"),
                    "plan" => ("Updated the plan", "time", "times"),
                    _ => ("Used", "tool", "tools"),
                };
                counted(done, n, one, many)
            }
        })
        .collect();
    words
        .iter()
        .enumerate()
        .map(|(at, clause)| {
            if at == 0 {
                clause.clone()
            } else {
                let mut c = clause.chars();
                c.next()
                    .map(|f| f.to_lowercase().chain(c).collect())
                    .unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// chatRun: a run of steps (time order) as one item, none when there are none.
pub fn chat_run(steps: &[&Step], at: Option<&str>) -> Option<Value> {
    run_with_workers(steps, at, false, worker_ids(steps.iter().copied()))
}

fn worker_ids<'a>(steps: impl Iterator<Item = &'a Step>) -> Vec<Vec<String>> {
    let tools: Vec<_> = steps
        .map(|s| match &s.kind {
            StepKind::Tool { target, output, .. } => {
                Some((target.as_str(), output.as_str(), s.status))
            }
            _ => None,
        })
        .collect();
    super::worker_starts::by_step(&tools)
}

fn run_with_workers(
    steps: &[&Step],
    at: Option<&str>,
    live: bool,
    workers: impl IntoIterator<Item = Vec<String>>,
) -> Option<Value> {
    let first = steps.first()?;
    let mut lines = steps
        .iter()
        .zip(workers)
        .map(|(s, w)| step_line(s, w))
        .collect::<Vec<_>>();
    super::work::group(&mut lines, live);
    let mut run = json!({
        "id": format!("steps:{}", first.id),
        "at": at,
        "text": run_sentence(steps),
        "from": "steps",
        "steps": lines,
    });
    // sumFileEdits: one per file, its lines summed, in first-edit order.
    let mut edits: Vec<(String, usize, usize)> = Vec::new();
    for step in steps {
        if let StepKind::Edit {
            path,
            added,
            removed,
            ..
        } = &step.kind
            && step.status != "failed"
        {
            match edits.iter_mut().find(|e| &e.0 == path) {
                Some(e) => {
                    e.1 += added;
                    e.2 += removed;
                }
                None => edits.push((path.clone(), *added, *removed)),
            }
        }
    }
    if !edits.is_empty() {
        run["edits"] = edits
            .into_iter()
            .map(|(path, added, removed)| json!({"path": path, "added": added, "removed": removed}))
            .collect();
    }
    Some(run)
}

fn person_message(s: &Said) -> Value {
    let from = if s.command { "command" } else { "you" };
    let mut m = message(&s.source, s.at.as_deref(), &s.text, from);
    if let Some(output) = &s.output {
        if s.command
            && let Some(report) = crate::usage::limits::plan_usage::command_report(&s.text, output)
        {
            m["usage"] = report;
        }
        m["output"] = json!(output);
    }
    if s.error {
        m["error"] = json!(true);
    }
    m
}

/// Walk the transcript newest first. Each prompt or command separates work runs, even
/// when timestamps are absent or identical. Only agent replies count toward the page.
fn chat_messages(read: &Responses, count: usize, dated: bool) -> (Vec<Value>, bool) {
    let mut items = Vec::new();
    let mut said = read.said.iter().peekable();
    let mut remaining = read.steps.as_slice();
    let mut position = 0;
    let mut at = None;
    for newer in 0..=count.min(read.rows.len()) {
        // A poll after a prompt can complete a worker launch before it. Pair them before splitting runs.
        let (gap, rest) =
            remaining.split_at(remaining.partition_point(|(_, replies, _)| *replies == newer));
        remaining = rest;
        let mut workers = worker_ids(gap.iter().rev().map(|(step, _, _)| step));
        let mut steps = gap.iter().peekable();
        loop {
            let mut run = Vec::new();
            while let Some((step, _, _)) = steps.next_if(|(_, _, n)| *n == position) {
                run.push(step);
            }
            run.reverse();
            let when = if dated {
                run.last().and_then(|step| step.at.as_deref())
            } else {
                at
            };
            let live = position == 0 && run.iter().any(|s| s.status == "running");
            let first = workers.len() - run.len();
            items.extend(run_with_workers(&run, when, live, workers.drain(first..)));
            let Some(prompt) = said.next_if(|s| s.newer == newer) else {
                break;
            };
            at = prompt.at.as_deref();
            items.push(person_message(prompt));
            position += 1;
        }
        if newer == count {
            break;
        }
        let Some(row) = read.rows.get(newer) else {
            break;
        };
        at = row.at.as_deref();
        let mut item = message(&row.source, at, &row.text, "agent");
        if !row.footer.is_null() {
            item["footer"] = row.footer.clone();
        }
        items.push(item);
        position += 1;
    }
    (items, read.rows.len() > count)
}

/// The prompt owns its turn, even if several replies follow. At a page boundary the prompt
/// can be outside the window, in which case keep the item's own stable key.
pub(crate) fn identify(items: &mut Vec<Value>) {
    // Repeated terminal errors can arrive without a new prompt. Never fold across work or input.
    items.dedup_by(|next, first| {
        if first["from"] != "agent"
            || next["from"] != "agent"
            || !first["footer"]["error"].is_string()
            || first["footer"]["error"] != next["footer"]["error"]
            || first["text"] != next["text"]
        {
            return false;
        }
        let count = first["footer"]["repeated"].as_u64().unwrap_or(1) + 1;
        first["footer"] = next["footer"].clone();
        first["footer"]["repeated"] = json!(count);
        true
    });
    let mut turn = None;
    for item in items {
        if matches!(item["from"].as_str(), Some("you" | "command")) {
            turn = Some(item["id"].clone());
        }
        item["turnId"] = turn.clone().unwrap_or_else(|| item["id"].clone());
    }
}

/// What `mesa chat` read: the session's record, its transcript's chat (oldest first, before any
/// journal) and the chat as liveChat gives it.
pub struct Read {
    pub record: Map<String, Value>,
    pub history: History,
    pub data: Value,
}

/// The chat of the session `mesa chat` names, for a session whose record exists; `Err` when
/// refused, printed.
pub fn read(call: &Call) -> Option<Result<Read, ExitCode>> {
    Some(read_chat(call))
}

/// A session's chat, oldest first: its transcript's (`history`), and with its journal folded in.
pub(crate) struct Chat {
    history: History,
    pub messages: Vec<Value>,
    /// Whether older messages were left out.
    pub more: bool,
    suggestion: Option<String>,
    pub unavailable: Option<&'static str>,
}

fn unread(json: bool, id: &str, what: &str) -> ExitCode {
    let message = format!("session {id}: its {what} could not be read");
    crate::cli::output::fail(json, "internal", &message)
}

/// Antigravity's transcript does not say its folder, so its steps name files whole: here they are
/// named from the session's folder, as the other agents' are.
fn name_from_folder(call: &Call, record: &Map<String, Value>, read: &mut Responses) {
    if record.get("agent") != Some(&json!("antigravity")) {
        return;
    }
    let project = record
        .get("project")
        .and_then(Value::as_str)
        .filter(|p| *p != crate::sessions::record::store::GENERAL_PROJECT);
    let root = project
        .and_then(|p| crate::sessions::start::launch::project_dir(call, p)?.ok())
        .flatten();
    let Ok(folder) = crate::sessions::start::launch::folder_of(record, root.as_deref()) else {
        return;
    };
    for (step, _, _) in &mut read.steps {
        if let StepKind::Edit { path, .. }
        | StepKind::Tool {
            kind: "read" | "list",
            target: path,
            ..
        } = &mut step.kind
            && let Some(short) = in_folder(&folder, path)
        {
            *path = short;
        }
    }
}

/// Read through one extra reply to tell whether there is another page. A long tool result
/// or post-fork traffic can fill the initial tail. Without a page size keep the caller's
/// byte limit (a bounded share, or the whole transcript for Find).
fn read_page(
    call: &Call,
    record: &Map<String, Value>,
    id: &str,
    count: Option<usize>,
    mut bytes: u64,
    before: Option<&str>,
) -> Option<Result<Responses, ExitCode>> {
    let limit = match (count, before) {
        (Some(n), None) => n + 1,
        _ => usize::MAX,
    };
    loop {
        let mut page =
            crate::sessions::native::responses::read_last(record, id, limit, call.json, bytes)?;
        let Ok(read) = &mut page else {
            return Some(page);
        };
        let mut replies = read
            .rows
            .iter()
            .filter(|row| before.is_none_or(|cut| row.at.as_deref().is_some_and(|at| at < cut)));
        if !read.truncated || count.is_none_or(|n| replies.nth(n).is_some()) {
            name_from_folder(call, record, read);
            return Some(page);
        }
        bytes = bytes.saturating_mul(2);
    }
}

/// The newest `count` replies of session `id` and what is among them, from the last `bytes` of its
/// transcript; `Err` when refused, printed.
pub(crate) fn chat_of(
    call: &Call,
    record: &Map<String, Value>,
    id: &str,
    count: usize,
    bytes: u64,
) -> Result<Chat, ExitCode> {
    let json = call.json;
    let unread = |what: &str| unread(json, id, what);
    let size = (count != usize::MAX).then_some(count);
    let mut read =
        read_page(call, record, id, size, bytes, None).ok_or_else(|| unread("transcript"))??;
    let structured = record.get("view") == Some(&json!("structured"));
    let agent = record
        .get("agent")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let journal = if structured {
        let file = crate::sessions::host::session::journal_file(call, id);
        let folder = crate::sessions::host::live_chat::folder(call, record)
            .ok_or_else(|| unread("journal"))??;
        super::transcript::journal(|reader| reader.read(&file, &folder, agent))
            .ok_or_else(|| unread("journal"))?
    } else {
        Default::default()
    };
    let hosted = &journal.hosted;
    read.steps
        .retain(|(step, _, _)| !hosted.covers(step.at.as_deref()));
    let (mut messages, more) = chat_messages(&read, count, !hosted.never());
    messages.reverse();
    let mut more = more;
    let mut unavailable = read.unavailable;
    if !more && let Some(from) = forked_from(call, record) {
        let first = messages.iter().find_map(|m| m["at"].as_str());
        let started = record
            .get("forkCut")
            .or_else(|| record.get("startedAt"))
            .and_then(Value::as_str);
        let cut = first.into_iter().chain(started).min().unwrap_or_default();
        let left = size.map(|n| n.saturating_sub(read.rows.len()));
        let (mut earlier, older) =
            before_fork(call, &from, cut, left, bytes).ok_or_else(|| unread("transcript"))??;
        if !earlier.is_empty() {
            unavailable = None;
        }
        earlier.append(&mut messages);
        (messages, more) = (earlier, older);
    }
    let oldest = messages.iter().find_map(|m| m["at"].as_str());
    let since = oldest.filter(|_| more).map(str::to_owned);
    messages.retain(|m| m["from"] == "steps" || !hosted.covers(m["at"].as_str()));
    let history = History {
        items: messages.clone(),
        since,
    };
    let mut suggestion = None;
    if structured {
        (messages, suggestion) = journal
            .fold(agent, &history)
            .ok_or_else(|| unread("journal"))?;
    }
    if !structured {
        identify(&mut messages);
    }
    let nothing = messages.is_empty();
    Ok(Chat {
        history,
        messages,
        more: more || (count == usize::MAX && read.truncated),
        suggestion,
        // A journal may say what no transcript does.
        unavailable: unavailable.filter(|_| nothing),
    })
}

/// The session whose conversation `record`'s is a fork of, for an agent whose fork's transcript
/// starts at the fork (Codex, Antigravity); Claude Code's has the messages before it too.
pub(crate) fn fork_parent(dir: &Path, record: &Map<String, Value>) -> Option<Map<String, Value>> {
    let parent = record.get("parent")?.as_str()?;
    let native = record.get("forkOf")?;
    crate::sessions::record::store::get(dir, parent)
        .filter(|p| p.get("agentSessionId") == Some(native))
}

fn forked_from(call: &Call, record: &Map<String, Value>) -> Option<Map<String, Value>> {
    let native = record
        .get("forkOf")
        .filter(|_| record["agent"] != "claude")?;
    let sessions = crate::profile::context::path_of(call, "sessions");
    // Its parent may have been removed, or be in another conversation since: the transcript is there.
    let same = fork_parent(Path::new(&sessions), record);
    let mut from = same.unwrap_or_else(|| {
        let mut from = record.clone();
        from.shift_remove("forkOf");
        from
    });
    from.insert("agentSessionId".into(), native.clone());
    Some(from)
}

/// The newest `count` replies of session `from` before `cut`, when it was forked, with what is among
/// them, oldest first, and whether there are older ones.
#[allow(clippy::type_complexity)]
fn before_fork(
    call: &Call,
    from: &Map<String, Value>,
    cut: &str,
    count: Option<usize>,
    bytes: u64,
) -> Option<Result<(Vec<Value>, bool), ExitCode>> {
    let id = from.get("id").and_then(Value::as_str).unwrap_or_default();
    let read = match read_page(call, from, id, count, bytes, Some(cut))? {
        Ok(read) => read,
        Err(code) => return Some(Err(code)),
    };
    let (mut items, _) = chat_messages(&read, usize::MAX, true);
    items.reverse();
    items.retain(|m| m["at"].as_str().is_some_and(|at| at < cut));
    let replies = items.iter().filter(|m| m["from"] == "agent").count();
    if let Some(count) = count
        && replies > count
    {
        let mut drop = replies - count;
        let kept = items.iter().position(|m| {
            let past = drop == 0;
            drop -= usize::from(!past && m["from"] == "agent");
            past
        });
        items.drain(..kept.unwrap_or(items.len()));
        return Some(Ok((items, true)));
    }
    let Some(further) = forked_from(call, from) else {
        return Some(Ok((items, read.truncated && bytes < u64::MAX)));
    };
    let first = items.first().and_then(|m| m["at"].as_str());
    let started = from
        .get("forkCut")
        .or_else(|| from.get("startedAt"))
        .and_then(Value::as_str);
    let cut = first.into_iter().chain(started).min().unwrap_or_default();
    let (mut all, older) = match before_fork(
        call,
        &further,
        cut,
        count.map(|limit| limit - replies),
        bytes,
    )? {
        Ok(earlier) => earlier,
        Err(code) => return Some(Err(code)),
    };
    all.append(&mut items);
    Some(Ok((all, older)))
}

/// `read` with every answer printed: core's refusal, or an internal error naming what of the
/// session's transcript or journal did not read.
fn read_chat(call: &Call) -> Result<Read, ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let unread = |what: &str| unread(json, id, what);
    let count = match call.values.value("count") {
        Some("all") => usize::MAX,
        // wholeNumber: a safe integer of digits.
        Some(value) => match crate::sessions::record::lookups::whole(value) {
            Some(n) => usize::try_from(n).unwrap_or(usize::MAX - 1),
            None => {
                let message = format!("--count must be a whole number, not {value}");
                return Err(crate::cli::output::usage_error(json, &message));
            }
        },
        None => CHAT_COUNT,
    };
    let sessions = crate::profile::context::path_of(call, "sessions");
    let Some(record) = crate::sessions::record::store::get(Path::new(&sessions), id) else {
        let failure = crate::cli::commands::unreadable(Path::new(&sessions), id);
        return Err(failure.answer(json));
    };
    let Chat {
        history,
        messages,
        more,
        suggestion,
        unavailable,
    } = chat_of(
        call,
        &record,
        id,
        count,
        if count == usize::MAX {
            u64::MAX
        } else {
            crate::agents::reading::turns::TAIL
        },
    )?;
    let mut data = json!({"messages": messages, "count": messages.len(), "more": more});
    if record.get("view").and_then(Value::as_str) == Some("structured") {
        let queue =
            crate::sessions::input::chat::queue(&crate::sessions::input::chat::path(call, id))
                .map_err(|e| e.answer(json))?;
        if queue.as_array().is_some_and(|q| !q.is_empty()) {
            data["queue"] = queue;
        }
        data["delivery"] = match record["agent"].as_str() {
            Some("codex") => json!("steer"),
            Some("claude") => json!("midTurn"),
            _ => json!("next"),
        };
        data["profile"] = json!(crate::profile::context::current(call));
    }
    if let Some(why) = unavailable {
        data["unavailable"] = json!(why);
    }
    if let Some(suggestion) = suggestion {
        data["suggestion"] = json!(suggestion);
    }
    let record = Value::Object(record);
    let shown = data["messages"].as_array().map_or(&[][..], Vec::as_slice);
    // The chat reads even when the bot's items or runs do not: their own commands say why.
    if let Ok(Some(activity)) = crate::bots::items::home_activity::of(call, &record, shown, more) {
        data["activity"] = json!(activity);
    }
    let Value::Object(record) = record else {
        return Err(unread("record"));
    };
    Ok(Read {
        record,
        history,
        data,
    })
}

/// `mesa chat <session>` for a session whose record exists; `None` when unsure.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let data = match read_chat(call) {
        Ok(read) => read.data,
        Err(code) => return Some(code),
    };
    if let Some(why) = data["unavailable"].as_str() {
        return Some(say_data(json, &data, why));
    }
    let empty = Vec::new();
    let messages = data["messages"].as_array().unwrap_or(&empty);
    let more = data["more"] == json!(true);
    let said: Vec<String> = messages
        .iter()
        .map(|m| {
            let text = m["text"].as_str().unwrap_or("");
            match m["from"].as_str() {
                Some("command") => match m["output"].as_str().filter(|o| !o.is_empty()) {
                    Some(output) => format!(
                        "Command: {text}\n{}",
                        crate::sessions::window::terminal_text::plain_text(output)
                    ),
                    None => format!("Command: {text}"),
                },
                Some("you") => format!("You:\n{text}"),
                Some("agent") => format!("Agent:\n{text}"),
                _ => format!("Steps:\n{text}"),
            }
        })
        .collect();
    let more_line = more.then(|| "(older replies: --count to see more)".to_owned());
    let text = more_line
        .into_iter()
        .chain(said)
        .collect::<Vec<_>>()
        .join("\n\n");
    Some(say_data(json, &data, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_and_sentences() {
        assert_eq!(clip("abcdef", 5), "ab...");
        let tool = |kind| Step {
            id: "t".into(),
            status: "done",
            kind: StepKind::Tool {
                kind,
                name: "x".into(),
                target: String::new(),
                output: String::new(),
            },
            inspect: Default::default(),
            at: None,
        };
        let script = tool("script");
        assert_eq!(run_sentence(&[&script]), "Ran a script");
        assert_eq!(run_sentence(&[&script, &script]), "Ran 2 scripts");
        let (a, b, c) = (tool("command"), tool("command"), tool("plan"));
        assert_eq!(run_sentence(&[&script, &a]), "Ran 1 command");
        assert_eq!(
            run_sentence(&[&a, &b, &c]),
            "Ran 2 commands, updated the plan"
        );
    }
}
