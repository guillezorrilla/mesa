//! Glue from the front door to `profile-paths`: the profile's config and projects (config.rs,
//! projects.rs), and a session command (show, send, stop, fork and the rest) given an id no session
//! record has. Each command here reads the record first (`store.get`, or `store.find` for read and
//! unread) and does nothing before it that shows, so the answer is core's `not_found`; an id
//! whose record file exists, and every other call, goes to the original.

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
        Some(Step::Run(call)) => answer(&call).unwrap_or_else(|| crate::original::run(&argv)),
        None => crate::original::run(&argv),
    }
}

fn answer(call: &Call) -> Option<ExitCode> {
    if let Some(code) = crate::checks::refuse(call) {
        return Some(code);
    }
    let json = call.json;
    match call.name.as_str() {
        "config" => {
            // Printed as YAML (the `yaml` package's stringify) only by the original.
            match crate::config::open(call)? {
                Err(code) => Some(code),
                Ok(config) if json => Some(say_data(json, &crate::config::redacted(config), "")),
                Ok(_) => None,
            }
        }
        "projects" => {
            let config = match crate::config::open(call)? {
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
            let file = crate::profile::path(call, "registry")?;
            let rows =
                crate::projects::rows(&crate::projects::registry(Path::new(&file))?, &config)?;
            const SORTS: [&str; 5] = [
                "name",
                "recent",
                "last-session",
                "active-sessions",
                "most-visited",
            ];
            if !SORTS.contains(&sort.as_str()) {
                return Some(usage_error(
                    json,
                    &format!("--sort must be {}", SORTS.join(", ")),
                ));
            }
            let rows = if sort == "name" {
                crate::projects::by_name(rows)?
            } else {
                return None;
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
        "panel" | "prompt" => crate::lookups::session(call, call.one("session")?)
            .or_else(|| crate::session_ops::answer(call)),
        "show" | "goal" | "diff" => crate::lookups::session(call, call.one("session")?),
        "interrupt" => crate::lookups::session(call, call.one("session")?)
            .or_else(|| crate::session_ops::answer(call)),
        "unarchive" => crate::lookups::session(call, call.one("session")?)
            .or_else(|| crate::session_ops::answer(call)),
        "archive" if call.rest("more").is_empty() => {
            crate::lookups::session(call, call.one("session")?)
                .or_else(|| crate::session_ops::answer(call))
        }
        "read" | "unread" => {
            // markEach: `store.find` on each id, an unknown one refusing them all.
            let ids: Vec<&str> = std::iter::once(call.one("session")?)
                .chain(call.rest("more").iter().map(String::as_str))
                .collect();
            if ids
                .iter()
                .any(|id| crate::profile::has_record(call, id) != Some(false))
            {
                return None;
            }
            Some(fail(
                json,
                "not_found",
                &format!("no session {}", ids.join(", ")),
            ))
        }
        "search" => crate::search::answer(call),
        "sessions" => {
            // agentReads() reads the caller's record first, which the original does.
            if crate::profile::window_id().is_some() {
                return None;
            }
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
                    None => crate::board_look::rows(call, scope)?,
                };
                let rows = if call.values.given("tree") {
                    crate::board_look::tree(rows)
                } else {
                    rows
                };
                let text = if !rows.is_empty() {
                    crate::board_look::text(&rows, archived)?
                } else if archived {
                    "no archived sessions".into()
                } else {
                    "no sessions; run mesa open <project>".into()
                };
                return Some(say_data(json, &json!(rows), &text));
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
            crate::lookups::session(call, id)
        }
        // Each reads the session's record first (`store.get`) and nothing before it shows.
        "force-start" => crate::force_start::answer(call),
        "files link"
        | "image preview"
        | "image send"
        | "review changes"
        | "review notes"
        | "review notes clear"
        | "review notes edit"
        | "review notes remove"
        | "review notes resolve"
        | "review notes send"
        | "review responses"
        | "sessions config"
        | "sessions controls"
        | "sessions mode"
        | "sessions model"
        | "vault capture"
        | "browser annotate-preview"
        | "browser annotate-send"
        | "browser select" => crate::lookups::session(call, call.one("session")?),
        "merge" => {
            crate::lookups::session(call, call.one("child")?).or_else(|| crate::merge::answer(call))
        }
        // openDeps() runs ctx.open() first: the config loads before the record is read.
        "fork" => match crate::config::open(call)? {
            Err(code) => Some(code),
            Ok(config) => crate::fork::answer(call, config),
        },
        "wake" => match crate::config::open(call)? {
            Err(code) => Some(code),
            Ok(config) => crate::wake::answer(call, config),
        },
        "swap" => match crate::config::open(call)? {
            Err(code) => Some(code),
            Ok(config) => crate::swap::answer(call, config),
        },
        "handoff" => match crate::config::open(call)? {
            Err(code) => Some(code),
            Ok(config) => crate::handoff::answer(call, config),
        },
        "rm" | "stop" => match crate::descendants::expected(call) {
            Err(code) => Some(code),
            // descendantOrder finds the session among every record itself.
            Ok(Some(expected)) if call.name == "stop" => crate::stop::descendants(call, &expected),
            Ok(Some(expected)) => crate::remove::descendants(call, &expected),
            Ok(None) if call.name == "rm" => crate::lookups::session(call, call.one("session")?)
                .or_else(|| crate::remove::answer(call)),
            Ok(None) => crate::lookups::session(call, call.one("session")?)
                .or_else(|| crate::session_ops::answer(call)),
        },
        // --tail is read first, and a source with a colon is a log source, not a session.
        "logs" => crate::lookups::answer(call).or_else(|| crate::session_ops::answer(call)),
        "answer" => crate::answer::answer(call),
        "wait" => crate::wait::answer(call),
        "send" => crate::lookups::session(call, call.one("session")?)
            .or_else(|| crate::send::answer(call)),
        // pressKeys checks the keys before the window: store.find of a missing record shows nothing.
        "keys" if crate::profile::has_record(call, call.one("session")?) == Some(false) => {
            let named = ["Escape", "Tab", "Enter", "Up", "Down", "Left", "Right"];
            let key = |k: &&String| {
                named.contains(&k.as_str())
                    || (k.len() == 3 && k.starts_with("C-") && k.as_bytes()[2].is_ascii_lowercase())
            };
            let keys = call.rest("keys");
            let bad: Vec<&str> = keys
                .iter()
                .filter(|k| !key(k))
                .map(String::as_str)
                .collect();
            // Good keys meet the person-only check next, which reads the window's environment.
            if !keys.is_empty() && bad.is_empty() {
                return None;
            }
            let what = if bad.is_empty() {
                "no keys".to_owned()
            } else {
                format!("unknown keys {}", bad.join(", "))
            };
            let message =
                format!("{what}: pass Escape, Tab, Enter, Up, Down, Left, Right or C-<letter>");
            Some(usage_error(json, &message))
        }
        // ctx.open(), then findProject: the first thing each does with the name.
        "unregister" => crate::projects::opened(call, call.one("name")?)?.err(),
        // tickets.follow: the project, then the view, under tickets.yaml's lock: none with no file.
        "tickets follow" => {
            if let Err(code) = crate::projects::opened(call, call.one("project")?)? {
                return Some(code);
            }
            let file = crate::profile::path(call, "tickets")?;
            let file = Path::new(&file);
            if !crate::state::locked(file, || !file.exists())? {
                return None;
            }
            let message = format!(
                "no ticket view {}; see mesa tickets views",
                call.one("view")?
            );
            Some(fail(json, "not_found", &message))
        }
        // ticketViews' update before tickets.yaml holds anything: nothing followed, the empty file
        // written.
        "tickets unfollow" => {
            let project = call.one("project")?;
            if let Err(code) = crate::projects::opened(call, project)? {
                return Some(code);
            }
            let file = crate::profile::path(call, "tickets")?;
            let file = Path::new(&file);
            let empty = serde_json::json!({"views": [], "follows": {}, "trackers": {}, "prompts": {}, "defaults": {}, "fields": []});
            let header =
                "Mesa ticket views: what each project Tickets tab lists. Managed by mesa tickets.";
            let text = crate::yaml_out::document(&empty, Some(header))?;
            // A file as this one writes it follows nothing either; any other is the original's.
            let written = || {
                let same = std::fs::read_to_string(file).is_ok_and(|t| t == text);
                (!file.exists() || same)
                    .then(|| crate::state::write_atomic(file, text.as_bytes(), 0o600))?
            };
            crate::state::locked(file, written)??;
            let data = serde_json::json!({"project": project, "following": []});
            let text = format!("{project} follows no ticket views");
            Some(crate::output::say_data(json, &data, &text))
        }
        // tickets.list: ctx.open() and findProject, then tickets.yaml; none yet follows no views.
        "tickets" => {
            let name = call.one("project")?;
            if let Err(code) = crate::projects::opened(call, name)? {
                return Some(code);
            }
            if Path::new(&crate::profile::path(call, "tickets")?).exists() {
                return None;
            }
            let defaults =
                json!({"notes": false, "assign": true, "progress": false, "start": "worktree"});
            let data = json!({
                "project": name,
                "tracker": null,
                "prompt": null,
                "projectPrompt": null,
                "defaults": defaults,
                "views": [],
                "tickets": [],
            });
            let text = format!("{name} follows no ticket views; see mesa tickets follow");
            Some(say_data(json, &data, &text))
        }
        // pendingScripts: a mesa.yaml naming no setup, teardown or check has none to approve.
        "projects trust" if !call.values.given("expect") => {
            let name = call.one("project")?;
            if let Err(code) = crate::projects::opened(call, name)? {
                return Some(code);
            }
            let registry =
                crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
            let dir = registry.iter().find(|e| e["name"] == name)?["path"].as_str()?;
            let file = crate::projects::project(dir)?;
            let worktrees = &file["worktrees"];
            if !file["check"].is_null()
                || !worktrees["setup"].is_null()
                || !worktrees["teardown"].is_null()
            {
                return None;
            }
            let text =
                format!("{name}'s mesa.yaml has no setup, teardown or check waiting for approval");
            Some(say_data(json, &json!({"project": name}), &text))
        }
        // placeUnsure: with no model (decisions.model none) nothing is asked or claimed.
        "decisions place" => match crate::config::open(call)? {
            Ok(config) if config["decisions"]["model"] == "none" => {
                Some(say_data(json, &json!({"placed": []}), "nothing to place"))
            }
            _ => None,
        },
        // ctx.open() and findProject, then tickets.yaml: none yet means no tracker and the defaults.
        "tickets tracker" | "tickets defaults"
            if call.one("provider").is_none()
                && !["notes", "assign", "progress", "start"]
                    .iter()
                    .any(|f| call.values.given(f)) =>
        {
            let name = call.one("project")?;
            if let Err(code) = crate::projects::opened(call, name)? {
                return Some(code);
            }
            if Path::new(&crate::profile::path(call, "tickets")?).exists() {
                return None;
            }
            Some(if call.name == "tickets tracker" {
                let text =
                    format!("{name} has no tracker yet; see mesa tickets tracker {name} jira");
                say_data(json, &json!({"project": name, "tracker": null}), &text)
            } else {
                let data =
                    json!({"notes": false, "assign": true, "progress": false, "start": "worktree"});
                say_data(
                    json,
                    &data,
                    "notes off, assign on, progress off, start in a new worktree",
                )
            })
        }
        // mesa.info(): the profile's name and folder, read from nothing.
        "profile" => {
            let name = crate::profile::name(call)?;
            let dir = crate::profile::path(call, "root")?;
            Some(say_data(json, &json!({"profile": name, "dir": dir}), &name))
        }
        "check" if !call.values.given("checkout") && !call.values.given("timeout") => {
            let project = call.one("project")?;
            match crate::projects::opened(call, project)? {
                Err(code) => Some(code),
                Ok(()) => crate::projects::no_check(call, project),
            }
        }
        "instructions list" => crate::instructions::answer(call),
        "import list" | "import status" => {
            crate::projects::opened(call, call.values.value("project")?)?.err()
        }
        "import refresh" if call.rest("ids").is_empty() => {
            crate::projects::opened(call, call.values.value("project")?)?.err()
        }
        // logs reads the registry without opening the profile.
        "logs sources" | "logs files" | "logs modules" => {
            crate::projects::logs_project(call, call.one("project"))?.err()
        }
        "logs request" | "logs file" => {
            crate::projects::logs_project(call, call.values.value("project"))?.err()
        }
        // Cloud Logs reads logs.gcp first; a config that has it is one config.rs leaves to the
        // original, so an opened one has none. queryOf's own checks stay the original's.
        "logs errors"
        | "logs volume"
        | "logs deploys"
        | "logs gcp"
        | "logs query"
        | "logs errors samples"
            if !["field", "severity", "limit"]
                .iter()
                .any(|f| call.values.given(f)) =>
        {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let message = "Cloud Logs has no GCP project yet: run mesa logs setup --project <id>";
            let details = Some(serde_json::json!({"reason": "not_configured"}));
            Some(crate::output::fail_with(
                call.json,
                "not_found",
                message,
                details,
            ))
        }
        // No GCP project to ask gcloud about: no suggestions, and the profile is never opened.
        "logs envs" if !call.values.given("project") => Some(crate::output::say_data(
            call.json,
            &serde_json::json!({"suggestions": []}),
            "no GKE clusters or suffixed Cloud Run services found",
        )),
        "files read" | "files open" | "files tree" | "files search" | "files write"
        | "files create" | "files rename" | "files delete" => crate::files::answer(call),
        "profile create" | "profile rename" | "projects update" | "adopt" | "grid save"
        | "grid remove" | "projects discover" | "logs views import" | "logs add"
        | "logs remove" => crate::opened::answer(call),
        "browser clear"
        | "commands"
        | "chat"
        | "view"
        | "vault save summary"
        | "review preview"
        | "review send"
        | "review change-preview"
        | "review change-send"
        | "reports reply"
        | "projects visit"
        | "register"
        | "discover adopt"
        | "backup restore"
        | "instructions read"
        | "instructions write"
        | "skills read"
        | "skills write"
        | "type"
        | "import goal"
        | "automations add"
        | "vault read"
        | "vault search" => crate::lookups::answer(call),
        "worktrees rerun" => crate::opened::answer(call),
        "logs projects" | "logs views import-metrics" => crate::gcloud::answer(call),
        // gcpSetup parses logs.gcp before it writes: no project fails its min(1).
        "logs setup" if !call.values.given("project") && !call.values.given("env") => {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let message = "must name at least one GCP project";
            let details = json!({"issues": [{"path": "projects", "message": message}]});
            Some(crate::output::fail_with(
                json,
                "invalid_config",
                &format!("logs.gcp: projects: {message}"),
                Some(details),
            ))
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
        "update channel" => crate::update::answer(call),
        "windows" => crate::tmux::answer(call),
        "profile list" => crate::profiles::answer(call),
        "statusline" | "decide" | "decisions evaluate" => crate::piped::answer(call),
        "log" => crate::daily::log(call),
        "daily" => crate::daily::daily(call),
        "worktrees list" => crate::worktrees::answer(call),
        "backup create" => crate::backup::create(call),
        "worktrees create" => crate::worktree_create::create(call),
        "skills list" | "skills sync" => crate::skills::answer(call),
        "sources list"
        | "decisions key list"
        | "phone status"
        | "tickets boards"
        | "tickets filters"
        | "tickets fields"
        | "tickets views add"
        | "tickets preview"
        | "tickets locations"
        | "tickets saved-views"
        | "tickets repos"
        | "tickets teams"
        | "tickets team"
        | "decisions use"
        | "phone unpair" => crate::keyed::answer(call),
        // ticketViews' update: the profile, then the view, under tickets.yaml's lock.
        "tickets views remove" | "tickets views rename" => {
            if let Err(code) = crate::config::open(call)? {
                return Some(code);
            }
            let file = crate::profile::path(call, "tickets")?;
            let file = Path::new(&file);
            if !crate::state::locked(file, || !file.exists())? {
                return None;
            }
            let message = format!(
                "no ticket view {}; see mesa tickets views",
                call.one("name")?
            );
            Some(fail(json, "not_found", &message))
        }
        "obsidian vaults" => crate::obsidian::answer(call),
        "receipts" | "receipts show" => crate::receipt_list::answer(call),
        "config set" => crate::config_set::answer(call),
        "vault save note" => crate::vault_save::answer(call),
        "vault save decision" => {
            crate::lookups::answer(call).or_else(|| crate::vault_save::answer(call))
        }
        "logs star" => crate::logs_star::answer(call),
        "logs views export" => crate::logs_views::answer(call),
        "vault bases" => crate::vault_bases::answer(call),
        "vault list" => crate::vault_list::answer(call),
        "vault health" => crate::vault_health::answer(call),
        "impact" => crate::impact::report(call),
        "map" => crate::map::answer(call),
        "impact mark" => crate::lookups::answer(call).or_else(|| crate::impact_mark::answer(call)),
        "vault open" => crate::obsidian::open(call),
        "obsidian manager" => crate::obsidian::manager(call),
        "prs" => crate::prs::list(call),
        "prs setup" => crate::prs::setup(call),
        "pr-events" => crate::pr_events::answer(call),
        "notifications"
        | "notifications read"
        | "notifications clear"
        | "notifications delivery"
        | "notifications deliver"
        | "notifications delivered" => crate::inbox::answer(call),
        "reports" => crate::child_reports::answer(call),
        "guardrail check" => crate::guardrail::answer(call),
        "hooks status" | "hooks install" | "hooks uninstall" => crate::hooks::answer(call),
        "automations status" | "automations install" | "automations uninstall" => {
            crate::scheduler::answer(call)
        }
        "doctor" => crate::doctor::answer(call),
        "agents" => crate::agents::answer(call),
        "awake" | "sleep" => crate::session_ops::answer(call),
        "discover" => crate::discover::answer(call),
        _ => crate::fresh::answer(call),
    }
}
