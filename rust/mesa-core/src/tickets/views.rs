//! tickets/views.ts `ticketViews`: the profile's tickets.yaml (its ticket views, each project's
//! follows, tracker, ticket prompt and defaults, the project each scope's tickets last started in,
//! and the Jira fields panels show) read and changed as core does (views/commands.rs has the commands that need
//! nothing but it): a file the schema refuses answers parseWith's issues, and a lock another mesa
//! holds is waited for, then refused.

pub mod commands;

use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, usage_error};
use crate::shared::formats::schema::{
    self, Bool, Disc, Enum, Items, Pattern, Pipe, PosInt, S, Text, Then, Union, def, list, obj,
    opt, record, refine, text,
};
use crate::sources::items::links::is_clickup_id;
use crate::tickets::github::is_repo_name;
use crate::tickets::start::TICKET_STARTS;

pub const HEADER: &str = "Mesa ticket views: what each project follows. Managed by mesa tickets.";

/// PROVIDERS' ids and names, in PROVIDER_IDS' order.
pub const PROVIDERS: [(&str, &str); 4] = [
    ("jira", "Jira"),
    ("github", "GitHub Issues"),
    ("clickup", "ClickUp"),
    ("linear", "Linear"),
];

/// DEFAULTS: what a project's ticket sessions use until it changes them.
fn defaults_base() -> Value {
    json!({"notes": false, "assign": true, "progress": false, "start": "worktree", "kind": "session"})
}

fn empty() -> Value {
    json!({"views": [], "follows": {}, "trackers": {}, "prompts": {}, "defaults": {}, "lastProjects": {}, "fields": []})
}

fn name() -> S {
    Text {
        trim: true,
        min: 1,
        max: 60,
    }
}
fn filled() -> S {
    Text {
        trim: false,
        min: 1,
        max: usize::MAX,
    }
}
fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// One view of each provider's (JiraViewSchema and the rest), by its `provider`.
fn view_schema() -> S {
    let narrowing = || [("everyone", opt(Bool)), ("showDone", opt(Bool))];
    let trimmed = |max| Text {
        trim: true,
        min: 1,
        max,
    };
    let mut jira = vec![
        ("name", name()),
        ("provider", Enum(&["jira"])),
        ("site", filled()),
        ("siteName", opt(text())),
        ("board", opt(PosInt)),
        ("boardName", opt(text())),
        ("sprint", opt(Enum(&["current", "next"]))),
        (
            "filter",
            opt(Pattern(
                digits,
                "Invalid string: must match pattern /^\\d+$/",
            )),
        ),
        ("filterName", opt(text())),
        ("jql", opt(trimmed(2000))),
    ];
    jira.extend(narrowing());
    let jira = refine(
        obj(jira),
        vec![
            (
                |v| one_of(v, ["board", "filter", "jql"]),
                "a view names exactly one of a board, a saved filter, or JQL",
                &[],
            ),
            (
                |v| v.get("sprint").is_none() || v.get("board").is_some(),
                "only a board view has a sprint",
                &[],
            ),
        ],
    );
    let mut github = vec![
        ("name", name()),
        ("provider", Enum(&["github"])),
        (
            "repo",
            Pattern(is_repo_name, "a GitHub view names its repo as owner/repo"),
        ),
        (
            "labels",
            opt(Items(Box::new(trimmed(usize::MAX)), 1, usize::MAX)),
        ),
        ("milestone", opt(Union(vec![PosInt, Enum(&["none"])]))),
        ("milestoneTitle", opt(text())),
    ];
    github.extend(narrowing());
    let mut clickup = vec![
        ("name", name()),
        ("provider", Enum(&["clickup"])),
        (
            "workspace",
            Pattern(
                is_clickup_id,
                "Invalid string: must match pattern /^[\\w-]+$/",
            ),
        ),
        ("kind", Enum(&["list", "folder", "space", "view"])),
        (
            "id",
            Pattern(
                is_clickup_id,
                "a ClickUp id is letters, digits, dashes and underscores",
            ),
        ),
        ("title", opt(text())),
        ("path", opt(text())),
        ("viewType", opt(text())),
    ];
    clickup.extend(narrowing());
    let mut linear = vec![
        ("name", name()),
        ("provider", Enum(&["linear"])),
        ("team", opt(filled())),
        ("teamKey", opt(text())),
        ("teamName", opt(text())),
        ("cycle", opt(Enum(&["current", "next"]))),
        ("project", opt(filled())),
        ("projectName", opt(text())),
        ("customView", opt(filled())),
        ("customViewName", opt(text())),
    ];
    linear.extend(narrowing());
    let linear = refine(
        obj(linear),
        vec![
            (
                |v| one_of(v, ["team", "project", "customView"]),
                "a Linear view names exactly one of a team, a project, or a custom view",
                &[],
            ),
            (
                |v| v.get("cycle").is_none() || v.get("team").is_some(),
                "only a team view has a cycle",
                &[],
            ),
        ],
    );
    Pipe(
        as_jira,
        Box::new(Disc(
            "provider",
            vec![
                ("jira", jira),
                ("github", obj(github)),
                ("clickup", obj(clickup)),
                ("linear", linear),
            ],
        )),
    )
}

/// A refinement's `[a, b, c].filter((q) => q !== undefined).length === 1`.
fn one_of(view: &Value, keys: [&str; 3]) -> bool {
    keys.iter().filter(|k| view.get(**k).is_some()).count() == 1
}

/// TicketViewSchema's preprocess: a view (any object) naming no provider is Jira's.
fn as_jira(value: Option<Value>) -> Option<Value> {
    let mut map = match value {
        Some(Value::Object(map)) if !map.contains_key("provider") => map,
        Some(Value::Array(items)) => items
            .into_iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        other => return other,
    };
    map.insert("provider".into(), json!("jira"));
    Some(Value::Object(map))
}

/// `parseView`: `input` as a view, or parseWith's usage message, its first issue's.
pub fn checked_view(input: &Value) -> Result<Value, String> {
    match schema::check(&view_schema(), Some(input)) {
        Ok(view) => view.ok_or_else(|| "invalid ticket view".to_owned()),
        Err(issues) => Err(issues[0].message.clone()),
    }
}

/// TicketsSchema.
fn tickets_schema() -> S {
    let defaults = Then(
        Box::new(obj(vec![
            ("notes", opt(Bool)),
            ("assign", opt(Bool)),
            ("progress", opt(Bool)),
            ("start", opt(Enum(&["worktree", "checkout"]))),
            ("kind", opt(Enum(&TICKET_STARTS))),
            ("review", opt(Enum(&crate::prs::review::defaults::MODES))),
            ("untilDone", opt(Bool)),
        ])),
        |mut set| {
            if let Value::Object(map) = &mut set {
                map.remove("untilDone");
            }
            set
        },
    );
    obj(vec![
        ("views", def(list(view_schema()), json!([]))),
        ("follows", def(record(list(text())), json!({}))),
        (
            "trackers",
            def(
                record(Enum(&["jira", "github", "clickup", "linear"])),
                json!({}),
            ),
        ),
        ("prompt", opt(text())),
        ("prompts", def(record(text()), json!({}))),
        ("defaults", def(record(defaults), json!({}))),
        ("lastProjects", def(record(text()), json!({}))),
        (
            "fields",
            def(
                list(obj(vec![("id", filled()), ("name", text())])),
                json!([]),
            ),
        ),
    ])
}

/// TicketsSchema's output for `raw`, or its issues.
fn parse_file(raw: &Value) -> Result<Value, Vec<schema::Issue>> {
    schema::check(&tickets_schema(), Some(raw)).map(|out| out.unwrap_or(Value::Null))
}

fn file(call: &Call) -> PathBuf {
    PathBuf::from(crate::profile::context::path_of(call, "tickets"))
}

/// `readYaml(file, TicketsSchema)`, or EMPTY with no file: parseWith's invalid_config for a file
/// the schema refuses, readDocument's for one that is not YAML, or the read's own error.
fn load(file: &std::path::Path) -> Result<Value, Failure> {
    if !file.exists() {
        return Ok(empty());
    }
    let Some(text) = std::fs::read(file)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
    else {
        return Err(crate::profile::fresh::unread(file));
    };
    let read = crate::shared::formats::yaml::read(file, &text)?;
    parse_file(&read).map_err(|issues| schema::invalid_config(&file.display().to_string(), &issues))
}

/// The profile's tickets.yaml as `load` reads it, for a caller that answers its failure itself.
pub(crate) fn loaded(call: &Call) -> Result<Value, Failure> {
    load(&file(call))
}

/// `read`: ctx.open(), then the file, or EMPTY with none.
pub fn read(call: &Call) -> Option<Result<Value, ExitCode>> {
    if let Err(code) = crate::profile::config::loaded(call) {
        return Some(Err(code));
    }
    Some(load(&file(call)).map_err(|f| f.answer(call.json)))
}

/// `update`: ctx.open(), then under tickets.yaml's lock the change, the result parsed again and
/// written whole, 0600, under its header. A change that refuses (`Err`, its answer) writes
/// nothing.
pub fn update<R>(
    call: &Call,
    change: impl FnOnce(&mut Value) -> Result<R, ExitCode>,
) -> Result<R, ExitCode> {
    crate::profile::config::loaded(call)?;
    let file = file(call);
    let lock = PathBuf::from(format!("{}.lock", file.display()));
    let done = crate::shared::state::waited(&lock, 400, 5, || {
        let mut current = load(&file).map_err(|f| f.answer(call.json))?;
        let result = change(&mut current)?;
        let next = parse_file(&current).map_err(|issues| {
            schema::invalid_config(&file.display().to_string(), &issues).answer(call.json)
        })?;
        let text = crate::shared::formats::yaml::write(&next, Some(HEADER));
        crate::shared::state::written(&file, text.as_bytes(), 0o600)
            .map_err(|f| f.answer(call.json))?;
        Ok(result)
    });
    match done {
        Some(Ok(done)) => done,
        // withFileLock: tickets.yaml held by another mesa through its wait.
        Some(Err(())) => {
            let failure = crate::shared::state::locked_by("tickets.yaml", &lock, "tickets.yaml");
            Err(failure.answer(call.json))
        }
        // A lock that cannot be taken: what its write throws.
        None => Err(crate::profile::fresh::unchanged(&file).answer(call.json)),
    }
}

/// A list TicketsSchema defaults to `[]`, to change in place.
fn list_mut(v: &mut Value) -> &mut Vec<Value> {
    if !v.is_array() {
        *v = json!([]);
    }
    v.as_array_mut().expect("INFALLIBLE: an array now")
}

/// A record TicketsSchema defaults to `{}`, to change in place.
fn record_mut(v: &mut Value) -> &mut Map<String, Value> {
    if !v.is_object() {
        *v = json!({});
    }
    v.as_object_mut().expect("INFALLIBLE: an object now")
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// `same`: names compared trimmed and lowercased.
pub fn same(a: &str, b: &str) -> bool {
    schema::js_trim(a).to_lowercase() == schema::js_trim(b).to_lowercase()
}

/// `followedViews`: the views `key` follows, in its order, those since removed left out.
pub fn followed(tickets: &Value, key: &str) -> Vec<Value> {
    let names = tickets["follows"][key]
        .as_array()
        .cloned()
        .unwrap_or_default();
    names
        .iter()
        .filter_map(|n| {
            let n = n.as_str()?;
            tickets["views"]
                .as_array()?
                .iter()
                .find(|v| v["name"].as_str().is_some_and(|m| same(m, n)))
                .cloned()
        })
        .collect()
}

/// The project's tracker and the followed views it reads, as `tickets.list` takes them.
pub fn read_views(tickets: &Value, key: &str) -> (Option<String>, Vec<Value>) {
    let tracker = tracker_of(tickets, key);
    let views = followed(tickets, key)
        .into_iter()
        .filter(|v| v["provider"].as_str() == tracker.as_deref())
        .collect();
    (tracker, views)
}

/// `trackerOf`: the project's own tracker, else Jira when it follows a Jira view.
pub fn tracker_of(tickets: &Value, key: &str) -> Option<String> {
    if let Some(t) = tickets["trackers"][key].as_str() {
        return Some(t.to_owned());
    }
    followed(tickets, key)
        .iter()
        .any(|v| v["provider"] == "jira")
        .then(|| "jira".to_owned())
}

pub fn provider_name(id: &str) -> &'static str {
    PROVIDERS
        .iter()
        .find(|(p, _)| *p == id)
        .map_or("", |(_, n)| n)
}

/// The provider whose id is `id`.
pub(super) fn provider_id(id: &str) -> Option<&'static str> {
    PROVIDERS.iter().map(|(p, _)| *p).find(|p| *p == id)
}

/// `providerOf`: `id` as a provider, or core's usage error listing them.
pub(super) fn provider_of(json: bool, id: &str) -> Result<&'static str, ExitCode> {
    provider_id(&schema::js_trim(id).to_lowercase()).ok_or_else(|| {
        let message = format!("no ticket provider {id}; one of jira, github, clickup, linear");
        usage_error(json, &message)
    })
}

/// A JS template's `${n}` of a number or a string.
fn shown(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

/// `describeView`: a view in a line, in its provider's words.
pub fn describe(view: &Value) -> Option<String> {
    let s = |k: &str| view[k].as_str();
    let on = |k: &str| view[k] == true;
    Some(match s("provider")? {
        "jira" => {
            let what = if !view["board"].is_null() {
                let which = if s("sprint") == Some("next") {
                    "Next"
                } else {
                    "Current"
                };
                let board = view.get("boardName").unwrap_or(&view["board"]);
                format!("{which} sprint of board {}", shown(board))
            } else if let Some(filter) = s("filter") {
                format!("Saved filter {}", s("filterName").unwrap_or(filter))
            } else {
                format!("JQL: {}", s("jql")?)
            };
            let whose = if on("everyone") {
                "everyone"
            } else {
                "only mine"
            };
            let done = if on("showDone") {
                "done included"
            } else {
                "not done"
            };
            format!("{what} ({whose}, {done})")
        }
        "github" => {
            let owner = s("repo")?.split('/').next()?;
            let milestone = if view["milestone"] == "none" {
                Some("no milestone".to_owned())
            } else {
                view.get("milestoneTitle")
                    .or(view.get("milestone"))
                    .map(shown)
            };
            let mut narrowing: Vec<String> = view["labels"]
                .as_array()
                .map(|l| {
                    l.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            narrowing.extend(milestone);
            if !on("everyone") {
                narrowing.push("assigned to me".into());
            }
            let closed = on("showDone") && !narrowing.is_empty();
            if narrowing.is_empty() {
                narrowing.push(
                    if on("showDone") {
                        "all issues"
                    } else {
                        "open issues"
                    }
                    .into(),
                );
            }
            let mut parts = vec![owner.to_owned()];
            parts.extend(narrowing);
            if closed {
                parts.push("closed too".into());
            }
            parts.join(", ")
        }
        "clickup" => {
            let where_ = match s("kind")? {
                "view" => match s("viewType") {
                    Some(t) if !t.is_empty() => {
                        let first = t.chars().next()?;
                        // viewType[0] is one UTF-16 unit: past U+FFFF it is half a character.
                        if first.len_utf16() > 1 {
                            return None;
                        }
                        format!("{}{} view", first.to_uppercase(), &t[first.len_utf8()..])
                    }
                    _ => "view".into(),
                },
                "space" => "Space".into(),
                kind => match s("path") {
                    Some(p) if !p.is_empty() => p.to_owned(),
                    _ => if kind == "list" { "List" } else { "Folder" }.into(),
                },
            };
            let mut parts = vec![where_];
            if !on("everyone") {
                parts.push("assigned to me".into());
            }
            if on("showDone") {
                parts.push("closed too".into());
            }
            parts.join(", ")
        }
        "linear" => {
            let what = if let Some(team) = s("team") {
                let name = s("teamName").or(s("teamKey")).unwrap_or(team);
                let cycle = if s("cycle") == Some("next") {
                    "next"
                } else {
                    "current"
                };
                format!("{name}, {cycle} cycle")
            } else if let Some(project) = s("project") {
                format!("Project {}", s("projectName").unwrap_or(project))
            } else {
                format!("Saved view {}", s("customViewName").or(s("customView"))?)
            };
            let mut parts = vec![what];
            if !on("everyone") {
                parts.push("assigned to me".into());
            }
            if on("showDone") {
                parts.push("completed too".into());
            }
            parts.join(", ")
        }
        _ => return None,
    })
}

/// `view` with its line added last, as the service returns one; a view TicketsSchema passed
/// always has one (a ClickUp viewType that starts past U+FFFF gives none).
fn described(view: &Value) -> Value {
    let mut out = view.clone();
    out["describe"] = json!(describe(view).unwrap_or_default());
    out
}

pub(super) fn not_found_view(json: bool, name: &str) -> ExitCode {
    fail(
        json,
        "not_found",
        &format!("no ticket view {name}; see mesa tickets views"),
    )
}

/// The index of view `name` in `tickets`.
pub(super) fn view_at(tickets: &Value, name: &str) -> Option<usize> {
    tickets["views"]
        .as_array()?
        .iter()
        .position(|v| v["name"].as_str().is_some_and(|n| same(n, name)))
}

/// `findProject(ctx.open(), name)`, as `project` takes it before a change.
pub(super) fn project<'a>(call: &Call, name: &'a str) -> Result<&'a str, ExitCode> {
    crate::profile::config::loaded(call)?;
    crate::projects::registry::registered(call, name).map(|()| name)
}

/// `defaults`: the project's own over DEFAULTS, those of a ticket session alone.
pub fn defaults_of(tickets: &Value, key: &str) -> Value {
    let mut data = defaults_base();
    for (k, v) in data.as_object_mut().into_iter().flatten() {
        if let Some(own) = tickets["defaults"][key].get(k) {
            *v = own.clone();
        }
    }
    data
}

/// Changes `key`'s defaults by `change`, the rest of them kept; all of its own after it.
pub(crate) fn set_defaults(
    call: &Call,
    key: &str,
    change: &Map<String, Value>,
) -> Result<Value, ExitCode> {
    update(call, |tickets| {
        let defaults = record_mut(&mut tickets["defaults"]);
        let mut next = defaults.get(key).cloned().unwrap_or(json!({}));
        for (k, v) in change {
            next[k] = v.clone();
        }
        defaults.insert(key.to_owned(), next.clone());
        Ok(next)
    })
}
