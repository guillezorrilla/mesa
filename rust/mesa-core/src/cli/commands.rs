//! Glue from the front door to `profile-paths`: the profile's config and projects (profile/config.rs,
//! projects/registry.rs), and a session command (show, send, stop, fork and the rest) given an id no session
//! record has. Each command here reads the record first (`store.get`, or `store.find` for read and
//! unread) and does nothing before it that shows, so the answer is core's `not_found`. A call no
//! module answers is cli/unanswered.rs's error.

use std::path::Path;
use std::process::ExitCode;

use crate::cli::dispatch::{self, Call, Step};
use crate::cli::output::{fail, say_data, usage_error};
use crate::profile::managed::receipt;
use serde_json::{Value, json};

pub fn run(_command: &str) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::argv().and_then(|args| dispatch::prelude(&args)) {
        Some(Step::Answered(code)) => code,
        Some(Step::Run(call)) => receipt::after(&call, answer(&call))
            .unwrap_or_else(|| crate::cli::unanswered::run(&argv)),
        None => crate::cli::unanswered::run(&argv),
    }
}

/// `mesa <args>` answered in this process with its JSON envelope kept, not printed (a phone call
/// answered through a command's owner); `None` where no module answers it.
/// `extra` options are set beside the parsed ones (Parsed::with).
pub fn captured(args: &[String], extra: &[(&str, &str)]) -> Option<Value> {
    crate::cli::output::captured(|| match dispatch::prelude(args)? {
        Step::Answered(code) => Some(code),
        Step::Run(mut call) => {
            for (name, value) in extra {
                call.values = call.values.with(name, value);
            }
            // The units the front door routes by first word (mod.rs dispatch).
            let answered = match call.name.split(' ').next() {
                Some("git") => crate::git::commands::answer(&call),
                Some("tasks" | "gates") => crate::tasks::commands::answer(&call),
                _ => answer(&call),
            };
            receipt::after(&call, answered)
        }
    })
}

/// What `store.get(id)` throws for a record that does not read: not_found with no file, else
/// readJson's or `own`'s message as store.unreadable() words it, else a plain invalid_config.
pub fn unreadable(dir: &Path, id: &str) -> crate::cli::output::Failure {
    let path = dir.join(format!("{id}.json"));
    if !path.exists() {
        return crate::cli::output::Failure::new("not_found", format!("no session {id}"));
    }
    let file = path.display().to_string();
    let message = crate::sessions::record::store::reasons(dir)
        .unwrap_or_default()
        .into_iter()
        .find(|r| r.starts_with(&format!("{file}: ")))
        .unwrap_or_else(|| format!("{file}: not a session record"));
    crate::cli::output::Failure::new("invalid_config", message)
}

/// Why `store.readable()` or a look failed on the sessions folder: readdirSync's error in Node's
/// words, else a record file that does not read, and when each does, a trouble that passes.
pub fn unlisted(dir: &str) -> String {
    match std::fs::read_dir(dir) {
        Err(e) => crate::shared::state::node_error(&e, "scandir", dir),
        Ok(_) if crate::sessions::record::store::scan(Path::new(dir)).is_none() => {
            format!("{dir}: a session record does not read")
        }
        Ok(_) => "the sessions could not be looked at just now; try again".to_owned(),
    }
}

/// agent-view.ts `agentRow`: a board row as an agent in a window reads it (a field the row
/// lacks stays out, as JSON.stringify drops undefined).
pub(crate) fn agent_row(s: &Value) -> Value {
    let managed = s["managed"] == true;
    let truthy = crate::shared::formats::js_json::truthy;
    let mut row = serde_json::Map::new();
    let mut put = |key: &str, v: Option<&Value>| {
        if let Some(v) = v {
            row.insert(key.into(), v.clone());
        }
    };
    let field = |key: &str| s.get(key);
    let given = |key: &str| s.get(key).filter(|v| truthy(v));
    put("id", field("id"));
    put("name", given("name"));
    put("project", field("project"));
    put("agent", field("agent"));
    put("kind", field("kind").filter(|_| managed));
    put("state", s.pointer("/lastState/state"));
    put("confidence", s.pointer("/lastState/confidence"));
    put("parent", given("parent").filter(|_| managed));
    put("bot", given("bot").filter(|_| managed));
    put("slack", given("slack").filter(|_| managed));
    put("botChat", given("botChat").filter(|_| managed));
    put("botGroup", given("botGroup").filter(|_| managed));
    // labels.ts `sessionBranch`.
    let branch = [
        &s["gitBranch"],
        &s["worktree"]["branch"],
        &s["pending"]["branch"],
    ]
    .into_iter()
    .find(|b| truthy(b))
    .filter(|_| managed);
    put("branch", branch);
    put("alive", field("alive"));
    put("startedAt", field("startedAt"));
    put("endedAt", given("endedAt").filter(|_| managed));
    put("progress", given("progress").filter(|_| managed));
    put("depth", field("depth").filter(|d| d.is_number()));
    Value::Object(row)
}

fn answer(call: &Call) -> Option<ExitCode> {
    if let Some(code) = crate::cli::checks::refuse(call) {
        return Some(code);
    }
    let json = call.json;
    if let Err(failure) = crate::bots::crew::guard::check(call) {
        return Some(failure.answer(json));
    }
    match call.name.as_str() {
        "api extract" => crate::sessions::ops::extract_ask(call),
        name if name.starts_with("api ") => Some(crate::api::answer(call)),
        "config" => match crate::profile::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => {
                let mut data = crate::profile::config::redacted(config);
                if let Err(failure) = crate::profile::managed::shown(&mut data) {
                    return Some(failure.answer(json));
                }
                let text = crate::shared::formats::yaml::write(&data, None);
                Some(say_data(json, &data, text.trim_end()))
            }
        },
        "projects" => {
            let config = match crate::profile::config::loaded(call) {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            let sort = call.values.value("sort").map(str::to_owned);
            let sort = sort.unwrap_or_else(|| {
                config["projects"]["sort"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            });
            let file = crate::profile::context::path_of(call, "registry");
            let registry = match crate::projects::registry::registry_read(Path::new(&file)) {
                Ok(registry) => registry,
                Err(failure) => return Some(failure.answer(json)),
            };
            let rows = match crate::projects::registry::rows_read(&registry, &config) {
                Ok(rows) => rows,
                Err(failure) => return Some(failure.answer(json)),
            };
            const SORTS: [&str; 5] = [
                "name",
                "recent",
                "last-session",
                "active-sessions",
                "most-visited",
            ];
            // `list(sort)` keeps the registry's order for an empty --sort.
            if !sort.is_empty() && !SORTS.contains(&sort.as_str()) {
                return Some(usage_error(
                    json,
                    &format!("--sort must be {}", SORTS.join(", ")),
                ));
            }
            let sessions = if sort == "last-session" || sort == "active-sessions" {
                let dir = crate::profile::context::path_of(call, "sessions");
                match crate::sessions::record::store::readable(Path::new(&dir)) {
                    Some(sessions) => sessions,
                    None => return Some(fail(json, "internal", &unlisted(&dir))),
                }
            } else {
                Vec::new()
            };
            let rows = if sort.is_empty() {
                rows
            } else {
                crate::projects::registry::sorted(rows, &registry, &sessions, &sort)
            };
            let text = if rows.is_empty() {
                "no projects registered; run mesa register <path>".to_owned()
            } else {
                let cells: Vec<Vec<String>> = rows
                    .iter()
                    .map(|p| {
                        let cell = |v: &Value| {
                            v.as_str().map_or_else(
                                || {
                                    if v.is_null() {
                                        String::new()
                                    } else {
                                        v.to_string()
                                    }
                                },
                                str::to_owned,
                            )
                        };
                        let missing = if p["exists"] == true { "" } else { "(missing)" };
                        vec![
                            cell(&p["name"]),
                            cell(&p["path"]),
                            cell(&p["agent"]),
                            cell(&p["priority"]),
                            missing.to_owned(),
                        ]
                    })
                    .collect();
                let refs: Vec<Vec<&str>> = cells
                    .iter()
                    .map(|r| r.iter().map(String::as_str).collect())
                    .collect();
                crate::cli::columns::columns(&refs).join("\n")
            };
            Some(say_data(json, &Value::Array(rows), &text))
        }
        "usage" => crate::usage::service::usage(call),
        "usage limits" => crate::usage::limits::answer(call),
        "usage reset" => crate::usage::reset::answer(call),
        "rewind" => crate::usage::rewind::rewind(call),
        "history" => crate::sessions::native::history::history(call),
        "history search" => crate::sessions::native::history::search(call),
        "panel" | "prompt" | "scrollback" => {
            crate::sessions::record::lookups::session(call, call.arg("session"))
                .or_else(|| crate::sessions::ops::answer(call))
        }
        "show" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::sessions::show::answer(call)),
        "goal" | "diff" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::sessions::ops::answer(call)),
        "interrupt" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::sessions::ops::answer(call)),
        "unarchive" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::sessions::ops::answer(call)),
        "archive" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::sessions::ops::answer(call)),
        "read" | "unread" => {
            // markEach: `store.find` on each id, an unknown one refusing them all, then each
            // id once marked; markedOutput prints the one mark, or each one's when several.
            let ids: Vec<&str> = std::iter::once(call.arg("session"))
                .chain(call.rest("more").iter().map(String::as_str))
                .collect();
            let dir = crate::profile::context::path_of(call, "sessions");
            let dir = Path::new(&dir);
            let mut unknown = Vec::new();
            for id in &ids {
                match crate::sessions::record::store::find(dir, id) {
                    Some(Ok(None)) => unknown.push(*id),
                    Some(Ok(Some(_))) => {}
                    _ => return Some(unreadable(dir, id).answer(json)),
                }
            }
            if !unknown.is_empty() {
                let message = format!("no session {}", unknown.join(", "));
                return Some(fail(json, "not_found", &message));
            }
            let unread = call.name == "unread";
            let now = crate::shared::state::now_iso();
            let mut marks = Vec::new();
            for (i, id) in ids.iter().enumerate() {
                if ids[..i].contains(id) {
                    continue;
                }
                let written = match crate::sessions::record::store::update(dir, id, |_| {
                    if unread {
                        vec![("unread", Some(json!(true)))]
                    } else {
                        vec![("unread", None), ("seenAt", Some(json!(now)))]
                    }
                }) {
                    Some(Ok(written)) => written,
                    Some(Err(message)) => return Some(fail(json, "not_found", &message)),
                    None => return Some(unreadable(dir, id).answer(json)),
                };
                marks.push(json!({"id": written["id"], "unread": unread}));
            }
            let shown: Vec<&str> = marks.iter().filter_map(|m| m["id"].as_str()).collect();
            let several = marks.len() > 1;
            let text = format!(
                "{} {} {}",
                shown.join(", "),
                if several { "are" } else { "is" },
                if unread { "unread" } else { "read" }
            );
            let data = if several {
                json!(marks)
            } else {
                marks[0].clone()
            };
            Some(say_data(json, &data, &text))
        }
        "search" => crate::search::command::answer(call),
        "sessions" => {
            // agentReads(): an agent in this profile's session window reads agent-view rows.
            let sessions = crate::profile::context::path_of(call, "sessions");
            let profile = crate::profile::context::current(call);
            let agent_view = !call.values.given("full")
                && match crate::sessions::record::store::caller(&profile, Path::new(&sessions)) {
                    Some((caller, _)) => caller.is_some(),
                    None => {
                        let id = crate::profile::context::window_id().unwrap_or_default();
                        return Some(unreadable(Path::new(&sessions), &id).answer(json));
                    }
                };
            let id = call.one("id");
            let children = call.values.given("children");
            if id.is_none() && !children {
                let archived = call.values.given("archived");
                if call.values.given("all") && archived {
                    return Some(usage_error(json, "pass --all or --archived, not both"));
                }
                let scope = if archived {
                    "archived"
                } else if call.values.given("all") {
                    "all"
                } else {
                    "board"
                };
                // An empty board (sessions/board/list.rs), else a look over the records (sessions/board/look.rs).
                let rows = match crate::sessions::board::list::empty(call) {
                    Some(()) => Vec::new(),
                    // What stops a look is mostly over by the next one.
                    None => match crate::sessions::board::look::rows(call, scope)
                        .or_else(|| crate::sessions::board::look::rows(call, scope))
                    {
                        Some(Ok(rows)) => rows,
                        Some(Err(failed)) => return Some(failed.print(call.json)),
                        None => return Some(fail(json, "internal", &unlisted(&sessions))),
                    },
                };
                let rows = match crate::bots::crew::marked(call, rows, call.values.given("bots")) {
                    Ok(rows) => rows,
                    Err(failure) => return Some(failure.answer(json)),
                };
                let rows = if call.values.given("tree") {
                    crate::sessions::board::tree::tree(rows)
                } else {
                    rows
                };
                let text = if !rows.is_empty() {
                    // Every row boardLook gives has its id and state as strings.
                    crate::sessions::board::table::text(&rows, archived).unwrap_or_default()
                } else if archived {
                    "no archived sessions".into()
                } else {
                    "no sessions; run mesa open <project>".into()
                };
                let data: Vec<Value> = if agent_view {
                    rows.iter().map(agent_row).collect()
                } else {
                    rows
                };
                return Some(say_data(json, &json!(data), &text));
            }
            let crew = id.filter(|_| {
                children
                    && !call.values.given("all")
                    && !call.values.given("archived")
                    && !call.values.given("tree")
            });
            let Some(id) = crew else {
                return Some(usage_error(
                    json,
                    "list a crew with mesa sessions <id> --children",
                ));
            };
            crate::sessions::record::lookups::session(call, id)
                .or_else(|| crate::sessions::board::crew::answer(call, id, agent_view))
        }
        // Each reads the session's record first (`store.get`) and nothing before it shows.
        "force-start" => crate::sessions::start::queue::force_start::answer(call),
        "files link" => crate::projects::files::answer(call),
        "image preview" | "image send" => crate::sessions::input::image::answer(call),
        "review changes" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::sessions::input::change_review::changes(call)),
        "review notes"
        | "review notes add"
        | "review notes clear"
        | "review notes edit"
        | "review notes remove"
        | "review notes resolve"
        | "review notes send" => {
            crate::sessions::record::lookups::session(call, call.arg("session"))
                .or_else(|| crate::sessions::input::review_notes::answer(call))
        }
        "sessions config" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::agents::claude::config_values::answer(call)),
        "sessions continue-limited" => crate::sessions::input::continue_limited::answer(call),
        "sessions controls" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| Some(crate::sessions::host::controls::controls(call))),
        "sessions mode" | "sessions model" => {
            crate::sessions::record::lookups::session(call, call.arg("session"))
                .or_else(|| Some(crate::sessions::host::controls::set(call)))
        }
        "sessions view" => match crate::profile::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::sessions::start::switch_view::answer(call, config),
        },
        "vault capture" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::vault::capture::by_hand::answer(call)),
        "browser external" => Some(
            match crate::sessions::input::browser_open::open_external(call.arg("url")) {
                Some(Ok(url)) => {
                    let text = format!("opened {url}");
                    say_data(json, &json!({"url": url, "opened": true}), &text)
                }
                Some(Err(failure)) => failure.answer(json),
                None => fail(
                    json,
                    "usage",
                    "default browser did not open: /usr/bin/open did not answer within 5 s",
                ),
            },
        ),
        "browser select"
        | "browser clear"
        | "browser annotate-preview"
        | "browser annotate-send" => crate::sessions::input::browser::answer(call),
        "review responses" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::sessions::native::responses::list(call)),
        "merge preview" => Some(crate::sessions::preview::answer(call)),
        "merge" => crate::sessions::record::lookups::session(call, call.arg("child"))
            .or_else(|| crate::sessions::merge::answer(call)),
        // openDeps() runs ctx.open() first: the config loads before the record is read.
        "fork" => match crate::profile::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::sessions::start::fork::answer(call, config),
        },
        "wake" => match crate::profile::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::sessions::start::resume::wake::answer(call, config),
        },
        "swap" => match crate::profile::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::sessions::start::swap::answer(call, config),
        },
        "handoff" => match crate::profile::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::sessions::start::handoff::answer(call, config),
        },
        "rm" | "stop" => match crate::sessions::end::descendants::expected(call) {
            Err(code) => Some(code),
            // descendantOrder finds the session among every record itself.
            Ok(Some(expected)) if call.name == "stop" => {
                crate::sessions::end::stop::descendants(call, &expected)
            }
            Ok(Some(expected)) => crate::sessions::end::remove::descendants(call, &expected),
            Ok(None) if call.name == "rm" => {
                crate::sessions::record::lookups::session(call, call.arg("session"))
                    .or_else(|| crate::sessions::end::remove::answer(call))
            }
            Ok(None) => crate::sessions::record::lookups::session(call, call.arg("session"))
                .or_else(|| crate::sessions::ops::answer(call)),
        },
        // --tail is read first, and a source with a colon is a log source, not a session.
        "logs" => crate::sessions::record::lookups::answer(call)
            .or_else(|| crate::sessions::ops::answer(call))
            .or_else(|| crate::logs::local::read::answer(call)),
        "answer" => crate::sessions::answer::command::answer(call),
        "wait" => crate::sessions::wait::answer(call),
        "send" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::sessions::input::send::answer(call)),
        "keys" => crate::sessions::input::terminal_input::keys(call),
        "type" => crate::sessions::input::terminal_input::type_line(call),
        "rename" => crate::sessions::ops::rename(call),
        "progress" => crate::sessions::ops::progress(call),
        "projects set" => crate::projects::set::answer(call),
        // ctx.open(), then findProject: the first thing each does with the name.
        "unregister" => crate::projects::registry::unregister(call, call.arg("name")),
        "projects trust" => crate::projects::trust::answer(call),
        "projects clone" => crate::projects::clone::answer(call),
        "decisions place" => crate::decisions::place::answer(call),
        // mesa.info(): the profile's name and folder, read from nothing.
        "profile" => {
            let name = crate::profile::context::current(call);
            let dir = crate::profile::context::path_of(call, "root");
            Some(say_data(json, &json!({"profile": name, "dir": dir}), &name))
        }
        "check" => crate::projects::check::answer(call),
        "worktrees preview" => crate::worktrees::preview::answer(call),
        "worktrees apply" => crate::worktrees::apply::answer(call),
        "instructions list" | "instructions read" | "instructions write" => {
            crate::agents::instructions::answer(call)
        }
        "import list" | "import status" | "import goal" => crate::sources::imports::answer(call),
        "import" | "import refresh" => crate::sources::imports::refresh::answer(call),
        // logs reads the registry without opening the profile.
        "logs sources" | "logs files" | "logs modules" | "logs file" | "logs run" | "logs add"
        | "logs remove" => crate::logs::local::answer(call),
        "logs request" => crate::logs::local::read::answer(call),
        // Cloud Logs reads logs.gcp first.
        "logs gcp" => crate::logs::cloud::gcp::answer(call),
        "logs volume" => crate::logs::cloud::counts::volume::answer(call),
        "logs deploys" => crate::logs::cloud::deploys::answer(call),
        "logs counts" => crate::logs::cloud::counts::metrics::answer(call),
        "logs errors samples" => crate::logs::cloud::errors::samples(call),
        "logs errors" => crate::logs::cloud::errors::errors(call),
        "logs query" => crate::logs::cloud::gcp::query(call),
        "files editors" | "files open" => crate::projects::open_file::answer(call),
        "files read" | "files tree" | "files write" | "files create" | "files rename"
        | "files delete" => crate::projects::files::answer(call),
        "files list" | "files find" | "files search" | "files show" | "files preview"
        | "files table" | "files import" | "files reveal" | "files launch" | "files copy" => {
            Some(crate::files::answer(call))
        }
        "init" => crate::profile::init::init(call),
        "profile create" => crate::profile::init::profile_create(call),
        "projects update" => crate::projects::update::update(call),
        "projects visit" => crate::projects::update::visit(call),
        "register" => crate::projects::register::answer(call),
        "adopt" | "grid" | "grid save" | "grid remove" | "projects discover" => {
            crate::sessions::record::opened::answer(call)
        }
        "commands"
        | "chat"
        | "view"
        | "review preview"
        | "review send"
        | "review change-preview"
        | "review change-send"
        | "reports reply"
        | "discover adopt"
        | "backup restore" => crate::sessions::record::lookups::answer(call),
        "vault read" => crate::vault::reading::read::answer(call),
        "vault search" => crate::vault::reading::search::answer(call),
        "vault goals" => crate::vault::reading::session_goals::answer(call),
        "vault context" => crate::vault::reading::project_context::answer(call),
        "vault mcp" => crate::vault::mcp::answer(call),
        "automations plan" | "automations run" => Some(crate::automations::manual::answer(call)),
        "automations add" => crate::automations::rules::answer(call),
        "automations pulls" => {
            let done = crate::automations::triggers::open_pulls::answer(call);
            Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
        }
        "automations edit" => {
            let done = crate::automations::rules::edit(call);
            Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
        }
        name if name.starts_with("bots ") => crate::bots::command::answer(call),
        name if name.starts_with("advisor ") => {
            let done = crate::bots::advisor::command::answer(call);
            Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
        }
        name if name.starts_with("slack ") => {
            let done = crate::slack::command::answer(call);
            Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
        }
        name if name == "profile move" || name.starts_with("profile moves") => {
            let done = crate::profile::moves::command::answer(call);
            Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
        }
        name if name.starts_with("audit ") => {
            let done = crate::audit::command::answer(call);
            Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
        }
        name if name == "company" || name.starts_with("company ") => {
            let done = crate::company::command::answer(call);
            Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
        }
        name if name.starts_with("library ") => {
            let done = crate::library::command::answer(call);
            Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
        }
        name if name == "share" || name.starts_with("share ") => {
            Some(crate::sessions::share::command::answer(call))
        }
        "worktrees rerun" => crate::worktrees::rerun::answer(call),
        "logs projects" | "logs envs" | "logs setup" | "logs login" | "logs enable" => {
            crate::logs::cloud::setup::answer(call)
        }
        "open" | "worker" => crate::sessions::start::open_command::answer(call),
        "run" => crate::sessions::run::skill::answer(call),
        "automations approve"
        | "automations cancel"
        | "automations remove"
        | "automations enable"
        | "automations disable"
        | "queue remove" => crate::shared::locked::answer(call),
        "prompts save" | "prompts remove" => crate::profile::prompts::answer(call),
        "update channel" | "update check" | "update revoked" | "update install" => {
            crate::release::update::answer(call)
        }
        "windows" => crate::sessions::window::tmux::answer(call),
        "profile list" => crate::profile::profiles::answer(call),
        "profile use" | "profile open" | "profile remove" => crate::profile::profiles::admin(call),
        "profile rename" => crate::profile::profiles::rename(call),
        "statusline" | "decide" | "decisions evaluate" => crate::cli::piped::answer(call),
        "decisions log" => crate::decisions::log::answer(call),
        "decisions mcp" => crate::decisions::mcp::answer_call(call),
        "decisions status" => crate::decisions::status::answer(call),
        "ports" => crate::sessions::window::ports::answer(call),
        "diagnostics" => crate::doctor::diagnostics::answer(call),
        "decisions off" | "decisions on" | "decisions prepare" | "decisions context"
        | "decisions advise" => crate::decisions::session::answer(call),
        "log" => crate::vault::daily::log(call),
        "daily" => crate::vault::daily::daily(call),
        "worktrees list" => crate::worktrees::list::answer(call),
        "worktrees stale" => crate::worktrees::cleanup::stale::answer(call),
        "worktrees pin" | "worktrees unpin" | "worktrees visit" => {
            crate::worktrees::marks::answer(call)
        }
        "worktrees sweep" => crate::worktrees::cleanup::sweep::answer(call),
        "worktrees progress" => crate::worktrees::cleanup::progress::answer(call),
        "backup create" => crate::profile::backup::create(call),
        "worktrees create" => crate::worktrees::create::create(call),
        "skills list" | "skills sync" | "skills read" | "skills write" | "skills set" => {
            crate::skills::service::answer(call)
        }
        "sources list"
        | "decisions key list"
        | "phone status"
        | "decisions use"
        | "decisions key remove"
        | "sources disconnect"
        | "phone unpair" => crate::profile::keyed::answer(call),
        "phone pair" => crate::phone::pair::start(call),
        "phone serve" => crate::phone::pair::serve(call),
        "attach" => crate::sessions::window::attach::answer(call),
        "serve" => crate::serve::server::answer(call),
        "machines"
        | "machines list"
        | "machines add"
        | "machines connect"
        | "machines install"
        | "machines create"
        | "machines delete"
        | "machines let-in"
        | "machines test"
        | "machines remove"
        | "machines hosts"
        | "machines terminal"
        | "machines setup"
        | "machines sign-in"
        | "machines welcome"
        | "machines code"
        | "machines vault new"
        | "machines vault send"
        | "machines vault sync"
        | "machines vault open"
        | "machines move"
        | "machines moves"
        | "machines moves undo"
        | "machines moves use"
        | "machines arrive" => crate::machines::command::answer(call),
        "code" | "code sign-in" | "code sign-out" | "code use" | "code identity"
        | "code credential" | "code gh" => crate::code::command::answer(call),
        "phone beta" => crate::phone::beta::answer(call),
        "phone push-test" => crate::phone::push::test(call),
        "phone push" => crate::phone::push::push(call),
        "sources connect" => crate::sources::connect::answer(call),
        "sign-in" | "sign-in status" | "sign-in cancel" | "sign-out" => {
            let done = crate::signin::command::answer(call);
            Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
        }
        "sources browse" => crate::sources::browse::answer(call),
        "decisions key set" => crate::decisions::key_set::answer(call),
        "tickets boards"
        | "tickets filters"
        | "tickets fields"
        | "tickets fields set"
        | "tickets views add"
        | "tickets preview"
        | "tickets repos"
        | "tickets repo"
        | "tickets teams"
        | "tickets team"
        | "tickets locations"
        | "tickets saved-views" => crate::tickets::service::answer(call),
        "tickets" if call.one("project").is_none() => crate::tickets::across::answer(call),
        "tickets scopes" => crate::tickets::scopes::answer(call),
        "tickets last-project" => crate::tickets::last_project::answer(call),
        "tickets" => crate::tickets::views::commands::answer(call)
            .or_else(|| crate::tickets::service::answer(call)),
        "tickets show" | "tickets assign" | "tickets progress" | "tickets statuses"
        | "tickets move" | "tickets comment" | "tickets activity" => {
            crate::tickets::item::answer(call)
        }
        "tickets views"
        | "tickets views rename"
        | "tickets views remove"
        | "tickets follow"
        | "tickets unfollow"
        | "tickets tracker"
        | "tickets defaults"
        | "tickets prompt" => crate::tickets::views::commands::answer(call),
        "obsidian vaults" => crate::vault::obsidian::answer(call),
        "receipts" | "receipts show" => crate::receipts::list::answer(call),
        "config set" => crate::profile::config_set::answer(call),
        "vault save note" => crate::vault::save::answer(call),
        "vault save decision" => crate::vault::save::answer(call),
        "vault save summary" => crate::vault::summary::answer(call),
        "logs star" => crate::logs::cloud::star::answer(call),
        "logs queries" => crate::logs::cloud::queries::answer(call),
        "logs asks" | "logs asking" => crate::logs::cloud::ask::kept::answer(call),
        "logs ask" => crate::logs::cloud::ask::ask(call),
        "logs session" => crate::logs::cloud::session::answer(call),
        "logs views export" | "logs views import" | "logs views import-metrics" => {
            crate::logs::cloud::views::answer(call)
        }
        "vault bases" => crate::vault::bases::answer(call),
        "vault status" | "vault init" => crate::vault::layout::answer(call),
        "vault history" => Some(crate::vault::history::answer(call)),
        "vault list" => crate::vault::reading::list::answer(call),
        "vault health" => crate::vault::health::answer(call),
        "vault cite" | "vault review" => crate::vault::tidy::review::answer(call),
        "vault tidy" => crate::vault::tidy::answer(call),
        "vault archive" | "vault restore" => crate::vault::tidy::archive::answer(call),
        "impact" => crate::impact::report::report(call),
        "map" => crate::vault::map::answer(call),
        "impact mark" => crate::sessions::record::lookups::answer(call)
            .or_else(|| crate::impact::mark::answer(call)),
        "vault open" => crate::vault::obsidian::open(call),
        "obsidian manager" => crate::vault::obsidian::manager(call),
        "prs" => crate::prs::list::answer(call),
        "prs setup" => crate::prs::setup::answer(call),
        "prs merge" => crate::prs::merge::answer(call),
        "prs show" | "prs drafts" => crate::prs::show::answer(call),
        "prs diff" => crate::prs::changes::diff::answer(call),
        "prs file" => crate::prs::changes::file::answer(call),
        "prs checks" => crate::prs::checks::answer(call),
        "prs log" => crate::prs::checks::log::answer(call),
        "prs send" => crate::prs::checks::send::answer(call),
        "prs create" => crate::prs::create::answer(call),
        "prs draft" => crate::prs::drafts::draft(call),
        "prs edit-draft" => crate::prs::drafts::edit::answer(call),
        "prs discard" => crate::prs::drafts::discard::answer(call),
        "prs ask" => crate::prs::ask::answer(call),
        "prs keep" => crate::prs::drafts::keep::answer(call),
        "prs finish" => crate::prs::finish::answer(call),
        "prs resolve" => crate::prs::resolve::answer(call),
        "prs start" => crate::prs::review::start::answer(call),
        "prs defaults" => crate::prs::review::defaults::answer(call),
        "prs publish" => crate::prs::review::publish::publish(call),
        "prs verdict" => crate::prs::review::verdicts::verdict(call),
        "pr-events" => crate::pr_events::scan::answer(call),
        "notifications"
        | "notifications read"
        | "notifications clear"
        | "notifications delivery"
        | "notifications deliver"
        | "notifications delivered" => crate::notifications::inbox::answer(call),
        "reports" => crate::reports::list::answer(call),
        "reports deny" | "reports allow" => crate::reports::coordinator::answer(call),
        "report" => crate::reports::report::answer(call),
        "guardrail check" => crate::decisions::guardrail::answer(call),
        "hooks status" | "hooks install" | "hooks uninstall" => crate::hooks::install::answer(call),
        "automations status" | "automations install" | "automations uninstall" => {
            crate::automations::scheduler::answer(call)
        }
        "doctor" => crate::doctor::run::answer(call),
        "doctor install" => crate::doctor::run::install(call),
        "installs" => crate::release::installs::answer(call),
        "feedback" => crate::doctor::feedback::answer(call),
        "host" => crate::sessions::host::session::host(call),
        "agents" => crate::agents::capabilities::answer(call),
        "agents accounts" => Some(crate::agents::sign_in::command::accounts(call)),
        "agents sign-in" => Some(crate::agents::sign_in::command::sign_in(call)),
        "agents trust" => Some(crate::agents::first_run::trust::answer(call)),
        "agents welcome" => Some(crate::agents::first_run::welcome::answer(call)),
        "agents models" => Some(crate::agents::models::answer(call)),
        "awake" | "sleep" => crate::sessions::ops::answer(call),
        "resize" => crate::sessions::record::lookups::session(call, call.arg("session"))
            .or_else(|| crate::sessions::ops::answer(call)),
        "discover" => crate::sessions::native::discover::answer(call),
        "resume" => crate::sessions::start::resume::command::resume(call),
        "dependency" => crate::sessions::start::queue::dependency::answer(call),
        "workflow" => crate::sessions::start::resume::command::workflow(call),
        _ => crate::profile::fresh::answer(call),
    }
}
