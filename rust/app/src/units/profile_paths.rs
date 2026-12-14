//! Glue from the front door to `profile-paths`: the profile's config and projects (config.rs,
//! projects.rs), and a session command (show, send, stop, fork and the rest) given an id no session
//! record has. Each command here reads the record first (`store.get`, or `store.find` for read and
//! unread) and does nothing before it that shows, so the answer is core's `not_found`. A call no
//! module answers is unanswered.rs's error.

use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;

use crate::dispatch::{self, Call, Step};
use crate::output::{fail, say_data, usage_error};
use serde_json::{Value, json};

pub fn run(_command: &str, _matches: &ArgMatches) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::argv().and_then(|args| dispatch::prelude(&args)) {
        Some(Step::Answered(code)) => code,
        Some(Step::Run(call)) => answer(&call).unwrap_or_else(|| crate::unanswered::run(&argv)),
        None => crate::unanswered::run(&argv),
    }
}

/// `mesa <args>` answered in this process with its JSON envelope kept, not printed (a phone call
/// answered through a command's owner); `None` where no module answers it.
/// `extra` options are set beside the parsed ones (Parsed::with).
pub fn captured(args: &[String], extra: &[(&str, &str)]) -> Option<Value> {
    crate::output::captured(|| match dispatch::prelude(args)? {
        Step::Answered(code) => Some(code),
        Step::Run(mut call) => {
            for (name, value) in extra {
                call.values = call.values.with(name, value);
            }
            // The units the front door routes by first word (mod.rs dispatch).
            match call.name.split(' ').next() {
                Some("git") => super::git_path::answer(&call),
                Some("tasks" | "gates") => super::format::answer(&call),
                _ => answer(&call),
            }
        }
    })
}

/// What `store.get(id)` throws for a record that does not read: not_found with no file, else
/// readJson's or `own`'s message as store.unreadable() words it, else a plain invalid_config.
pub fn unreadable(dir: &Path, id: &str) -> crate::output::Failure {
    let path = dir.join(format!("{id}.json"));
    if !path.exists() {
        return crate::output::Failure::new("not_found", format!("no session {id}"));
    }
    let file = path.display().to_string();
    let message = crate::records::reasons(dir)
        .unwrap_or_default()
        .into_iter()
        .find(|r| r.starts_with(&format!("{file}: ")))
        .unwrap_or_else(|| format!("{file}: not a session record"));
    crate::output::Failure::new("invalid_config", message)
}

/// Why `store.readable()` failed on the sessions folder: readdirSync's error in Node's words,
/// else a record file that does not read.
pub fn unlisted(dir: &str) -> String {
    match std::fs::read_dir(dir) {
        Err(e) => crate::state::node_error(&e, "scandir", dir),
        Ok(_) => format!("{dir}: a session record does not read"),
    }
}

/// agent-view.ts `agentRow`: a board row as an agent in a window reads it (a field the row
/// lacks stays out, as JSON.stringify drops undefined).
pub(crate) fn agent_row(s: &Value) -> Value {
    let managed = s["managed"] == true;
    let truthy = crate::js_json::truthy;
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
    if let Some(code) = crate::checks::refuse(call) {
        return Some(code);
    }
    let json = call.json;
    match call.name.as_str() {
        "config" => match crate::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => {
                let data = crate::config::redacted(config);
                let text = crate::yaml::write(&data, None);
                Some(say_data(json, &data, text.trim_end()))
            }
        },
        "projects" => {
            let config = match crate::config::loaded(call) {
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
            let file = crate::profile::path_of(call, "registry");
            let registry = match crate::projects::registry_read(Path::new(&file)) {
                Ok(registry) => registry,
                Err(failure) => return Some(failure.answer(json)),
            };
            let rows = match crate::projects::rows_read(&registry, &config) {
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
                let dir = crate::profile::path_of(call, "sessions");
                match crate::records::readable(Path::new(&dir)) {
                    Some(sessions) => sessions,
                    None => return Some(fail(json, "internal", &unlisted(&dir))),
                }
            } else {
                Vec::new()
            };
            let rows = if sort.is_empty() {
                rows
            } else {
                crate::projects::sorted(rows, &registry, &sessions, &sort)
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
                crate::columns::columns(&refs).join("\n")
            };
            Some(say_data(json, &Value::Array(rows), &text))
        }
        "usage" => crate::usage::usage(call),
        "rewind" => crate::rewind::rewind(call),
        "history" => crate::native_history::history(call),
        "history search" => crate::native_history::search(call),
        "panel" | "prompt" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::session_ops::answer(call)),
        "show" => {
            crate::lookups::session(call, call.arg("session")).or_else(|| crate::show::answer(call))
        }
        "goal" | "diff" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::session_ops::answer(call)),
        "interrupt" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::session_ops::answer(call)),
        "unarchive" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::session_ops::answer(call)),
        "archive" if call.rest("more").is_empty() => {
            crate::lookups::session(call, call.arg("session"))
                .or_else(|| crate::session_ops::answer(call))
        }
        "read" | "unread" => {
            // markEach: `store.find` on each id, an unknown one refusing them all, then each
            // id once marked; markedOutput prints the one mark, or each one's when several.
            let ids: Vec<&str> = std::iter::once(call.arg("session"))
                .chain(call.rest("more").iter().map(String::as_str))
                .collect();
            let dir = crate::profile::path_of(call, "sessions");
            let dir = Path::new(&dir);
            let mut unknown = Vec::new();
            for id in &ids {
                match crate::records::find(dir, id) {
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
            let now = crate::state::now_iso();
            let mut marks = Vec::new();
            for (i, id) in ids.iter().enumerate() {
                if ids[..i].contains(id) {
                    continue;
                }
                let written = match crate::records::update(dir, id, |_| {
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
        "search" => crate::search::answer(call),
        "sessions" => {
            // agentReads(): an agent in this profile's session window reads agent-view rows.
            let sessions = crate::profile::path_of(call, "sessions");
            let profile = crate::profile::current(call);
            let agent_view = !call.values.given("full")
                && match crate::records::caller(&profile, Path::new(&sessions)) {
                    Some((caller, _)) => caller.is_some(),
                    None => {
                        let id = crate::profile::window_id().unwrap_or_default();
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
                // An empty board (board.rs), else a look over the records (board_look.rs).
                let rows = match crate::board::empty(call) {
                    Some(()) => Vec::new(),
                    None => match crate::board_look::rows(call, scope) {
                        Some(Ok(rows)) => rows,
                        Some(Err(failed)) => return Some(failed.print(call.json)),
                        None => return Some(fail(json, "internal", &unlisted(&sessions))),
                    },
                };
                let rows = if call.values.given("tree") {
                    crate::board_look::tree(rows)
                } else {
                    rows
                };
                let text = if !rows.is_empty() {
                    // Every row boardLook gives has its id and state as strings.
                    crate::board_look::text(&rows, archived).unwrap_or_default()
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
            crate::lookups::session(call, id).or_else(|| crate::crew::answer(call, id, agent_view))
        }
        // Each reads the session's record first (`store.get`) and nothing before it shows.
        "force-start" => crate::force_start::answer(call),
        "files link" => crate::files::answer(call),
        "image preview" | "image send" => crate::image::answer(call),
        "review changes" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::change_review::changes(call)),
        "review notes"
        | "review notes add"
        | "review notes clear"
        | "review notes edit"
        | "review notes remove"
        | "review notes resolve"
        | "review notes send" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::review_notes::answer(call)),
        "sessions config" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::config_values::answer(call)),
        "sessions controls" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| Some(crate::session_controls::controls(call))),
        "sessions mode" | "sessions model" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| Some(crate::session_controls::set(call))),
        "sessions view" => match crate::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::switch_view::answer(call, config),
        },
        "vault capture" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::vault_capture::answer(call)),
        "browser external" => Some(match crate::browser_open::open_external(call.arg("url")) {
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
        }),
        "browser select"
        | "browser clear"
        | "browser annotate-preview"
        | "browser annotate-send" => crate::browser::answer(call),
        "review responses" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::responses::list(call)),
        "merge" => {
            crate::lookups::session(call, call.arg("child")).or_else(|| crate::merge::answer(call))
        }
        // openDeps() runs ctx.open() first: the config loads before the record is read.
        "fork" => match crate::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::fork::answer(call, config),
        },
        "wake" => match crate::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::wake::answer(call, config),
        },
        "swap" => match crate::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::swap::answer(call, config),
        },
        "handoff" => match crate::config::loaded(call) {
            Err(code) => Some(code),
            Ok(config) => crate::handoff::answer(call, config),
        },
        "rm" | "stop" => match crate::descendants::expected(call) {
            Err(code) => Some(code),
            // descendantOrder finds the session among every record itself.
            Ok(Some(expected)) if call.name == "stop" => crate::stop::descendants(call, &expected),
            Ok(Some(expected)) => crate::remove::descendants(call, &expected),
            Ok(None) if call.name == "rm" => crate::lookups::session(call, call.arg("session"))
                .or_else(|| crate::remove::answer(call)),
            Ok(None) => crate::lookups::session(call, call.arg("session"))
                .or_else(|| crate::session_ops::answer(call)),
        },
        // --tail is read first, and a source with a colon is a log source, not a session.
        "logs" => crate::lookups::answer(call)
            .or_else(|| crate::session_ops::answer(call))
            .or_else(|| crate::logs_read::answer(call)),
        "answer" => crate::answer::answer(call),
        "wait" => crate::wait::answer(call),
        "send" => {
            crate::lookups::session(call, call.arg("session")).or_else(|| crate::send::answer(call))
        }
        "keys" => crate::terminal_input::keys(call),
        "type" => crate::terminal_input::type_line(call),
        "rename" => crate::session_ops::rename(call),
        "projects set" => crate::projects_set::answer(call),
        // ctx.open(), then findProject: the first thing each does with the name.
        "unregister" => crate::projects::open_project(call, call.arg("name")).err(),
        "projects trust" => crate::project_trust::answer(call),
        "projects clone" => crate::project_clone::answer(call),
        "decisions place" => crate::decision_place::answer(call),
        // mesa.info(): the profile's name and folder, read from nothing.
        "profile" => {
            let name = crate::profile::current(call);
            let dir = crate::profile::path_of(call, "root");
            Some(say_data(json, &json!({"profile": name, "dir": dir}), &name))
        }
        "check" if !call.values.given("checkout") && !call.values.given("timeout") => {
            let project = call.arg("project");
            match crate::projects::open_project(call, project) {
                Err(code) => Some(code),
                Ok(()) => crate::projects::no_check(call, project),
            }
        }
        "instructions list" | "instructions read" | "instructions write" => {
            crate::instructions::answer(call)
        }
        "import list" | "import status" | "import goal" => crate::imports::answer(call),
        "import" | "import refresh" => crate::import_refresh::answer(call),
        // logs reads the registry without opening the profile.
        "logs sources" | "logs files" | "logs modules" | "logs file" | "logs run" | "logs add"
        | "logs remove" => crate::logs_local::answer(call),
        "logs request" => crate::logs_read::answer(call),
        // Cloud Logs reads logs.gcp first.
        "logs gcp" => crate::logs_gcp::answer(call),
        "logs volume" => crate::logs_volume::answer(call),
        "logs deploys" => crate::logs_deploys::answer(call),
        "logs counts" => crate::logs_metrics::answer(call),
        "logs errors samples" => crate::logs_errors::samples(call),
        "logs errors" => crate::logs_errors::errors(call),
        "logs query" => crate::logs_gcp::query(call),
        "files read" | "files open" | "files tree" | "files search" | "files write"
        | "files create" | "files rename" | "files delete" => crate::files::answer(call),
        "init" => crate::profile_init::init(call),
        "profile create" => crate::profile_init::profile_create(call),
        "projects update" => crate::project_update::update(call),
        "projects visit" => crate::project_update::visit(call),
        "register" => crate::project_register::answer(call),
        "adopt" | "grid" | "grid save" | "grid remove" | "projects discover" => {
            crate::opened::answer(call)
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
        | "backup restore" => crate::lookups::answer(call),
        "vault read" => crate::vault_read::answer(call),
        "vault search" => crate::vault_search::answer(call),
        "vault goals" => crate::session_goals::answer(call),
        "vault context" => crate::project_context::answer(call),
        "vault mcp" => crate::vault_mcp::answer(call),
        "automations add" => crate::automation_rules::answer(call),
        "worktrees rerun" => crate::worktree_rerun::answer(call),
        "logs projects" | "logs envs" | "logs setup" | "logs login" | "logs enable" => {
            crate::logs_cloud::answer(call)
        }
        "sidebar tabs" => crate::sidebar::answer(call),
        "open" | "worker" => crate::start::answer(call),
        "run" => crate::skill_run::answer(call),
        "automations approve"
        | "automations cancel"
        | "automations remove"
        | "automations enable"
        | "automations disable"
        | "queue remove" => crate::locked::answer(call),
        "prompts save" | "prompts remove" => crate::prompts::answer(call),
        "update channel" | "update check" | "update revoked" | "update install" => {
            crate::update::answer(call)
        }
        "windows" => crate::tmux::answer(call),
        "profile list" => crate::profiles::answer(call),
        "profile use" | "profile open" | "profile remove" => crate::profiles::admin(call),
        "profile rename" => crate::profiles::rename(call),
        "statusline" | "decide" | "decisions evaluate" => crate::piped::answer(call),
        "decisions log" => crate::decision_log::answer(call),
        "decisions mcp" => crate::decision_mcp::answer_call(call),
        "decisions status" => crate::decision_status::answer(call),
        "ports" => crate::ports::answer(call),
        "diagnostics" => crate::diagnostics::answer(call),
        "decisions off" | "decisions on" | "decisions prepare" | "decisions context"
        | "decisions advise" => crate::decision_session::answer(call),
        "log" => crate::daily::log(call),
        "daily" => crate::daily::daily(call),
        "worktrees list" => crate::worktrees::answer(call),
        "backup create" => crate::backup::create(call),
        "worktrees create" => crate::worktree_create::create(call),
        "skills list" | "skills sync" | "skills read" | "skills write" | "skills set" => {
            crate::skills::answer(call)
        }
        "sources list"
        | "decisions key list"
        | "phone status"
        | "decisions use"
        | "decisions key remove"
        | "sources disconnect"
        | "phone unpair" => crate::keyed::answer(call),
        "phone pair" => crate::phone_pair::start(call),
        "phone serve" => crate::phone_pair::serve(call),
        "attach" => crate::attach::answer(call),
        "serve" => crate::serve::answer(call),
        "phone beta" => crate::phone_beta::answer(call),
        "phone push-test" => crate::phone_push::test(call),
        "phone push" => crate::phone_push::push(call),
        "sources connect" => crate::source_connect::answer(call),
        "sources browse" => crate::browse::answer(call),
        "decisions key set" => crate::key_set::answer(call),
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
        | "tickets saved-views" => crate::tickets::answer(call),
        "tickets" => crate::ticket_views::answer(call).or_else(|| crate::tickets::answer(call)),
        "tickets show" | "tickets assign" | "tickets progress" => crate::ticket_item::answer(call),
        "tickets views"
        | "tickets views rename"
        | "tickets views remove"
        | "tickets follow"
        | "tickets unfollow"
        | "tickets tracker"
        | "tickets defaults"
        | "tickets prompt" => crate::ticket_views::answer(call),
        "obsidian vaults" => crate::obsidian::answer(call),
        "receipts" | "receipts show" => crate::receipt_list::answer(call),
        "config set" => crate::config_set::answer(call),
        "vault save note" => crate::vault_save::answer(call),
        "vault save decision" => crate::vault_save::answer(call),
        "vault save summary" => crate::vault_summary::answer(call),
        "logs star" => crate::logs_star::answer(call),
        "logs asks" | "logs asking" => crate::logs_asks::answer(call),
        "logs ask" => crate::logs_ask::ask(call),
        "logs session" => crate::logs_session::answer(call),
        "logs views export" | "logs views import" | "logs views import-metrics" => {
            crate::logs_views::answer(call)
        }
        "vault bases" => crate::vault_bases::answer(call),
        "vault status" | "vault init" => crate::vault_layout::answer(call),
        "vault list" => crate::vault_list::answer(call),
        "vault health" => crate::vault_health::answer(call),
        "impact" => crate::impact::report(call),
        "map" => crate::map::answer(call),
        "impact mark" => crate::lookups::answer(call).or_else(|| crate::impact_mark::answer(call)),
        "vault open" => crate::obsidian::open(call),
        "obsidian manager" => crate::obsidian::manager(call),
        "prs" => crate::prs::list(call),
        "prs setup" => crate::prs::setup(call),
        "prs merge" => crate::pr_merge::answer(call),
        "prs show" | "prs drafts" => crate::pr_show::answer(call),
        "prs diff" => crate::pr_diff::answer(call),
        "prs draft" => crate::pr_drafts::draft(call),
        "prs discard" => crate::pr_drafts::discard(call),
        "prs resolve" => crate::pr_resolve::answer(call),
        "prs start" => crate::pr_review_start::answer(call),
        "prs publish" => crate::pr_publish::publish(call),
        "prs verdict" => crate::pr_publish::verdict(call),
        "pr-events" => crate::pr_events::answer(call),
        "notifications"
        | "notifications read"
        | "notifications clear"
        | "notifications delivery"
        | "notifications deliver"
        | "notifications delivered" => crate::inbox::answer(call),
        "reports" => crate::child_reports::answer(call),
        "report" => crate::report::answer(call),
        "guardrail check" => crate::guardrail::answer(call),
        "hooks status" | "hooks install" | "hooks uninstall" => crate::hooks::answer(call),
        "automations status" | "automations install" | "automations uninstall" => {
            crate::scheduler::answer(call)
        }
        "doctor" => crate::doctor::answer(call),
        "doctor install" => crate::doctor::install(call),
        "installs" => crate::installs::answer(call),
        "feedback" => crate::feedback::answer(call),
        "host" => crate::host_session::host(call),
        "agents" => crate::agents::answer(call),
        "awake" | "sleep" => crate::session_ops::answer(call),
        "resize" => crate::lookups::session(call, call.arg("session"))
            .or_else(|| crate::session_ops::answer(call)),
        "discover" => crate::discover::answer(call),
        "resume" => crate::session_resume::resume(call),
        "dependency" => crate::dependency::answer(call),
        "workflow" => crate::session_resume::workflow(call),
        _ => crate::fresh::answer(call),
    }
}
