//! tickets/views.ts `ticketViews`: the profile's tickets.yaml (its ticket views, each project's
//! follows, tracker, ticket prompt and defaults, and the Jira fields panels show) read and changed
//! as core does, and the commands that need nothing but it. A file the schema refuses, or a lock
//! held by another process, goes to the original.

use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};
use crate::schema::{
    self, Bool, Enum, Matches, Only, S, Text, Union, def, empty_list, int, list, obj, opt, record,
    text,
};

pub const HEADER: &str =
    "Mesa ticket views: what each project Tickets tab lists. Managed by mesa tickets.";

/// PROVIDERS' ids and names, in PROVIDER_IDS' order.
pub const PROVIDERS: [(&str, &str); 4] = [
    ("jira", "Jira"),
    ("github", "GitHub Issues"),
    ("clickup", "ClickUp"),
    ("linear", "Linear"),
];

/// DEFAULTS: what a project's ticket sessions use until it changes them.
pub fn defaults_base() -> Value {
    json!({"notes": false, "assign": true, "progress": false, "start": "worktree"})
}

fn empty() -> Value {
    json!({"views": [], "follows": {}, "trackers": {}, "prompts": {}, "defaults": {}, "fields": []})
}

const SAFE: f64 = 9_007_199_254_740_991.0;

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
fn clickup_id(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// sources/github.ts `isRepoName`: `^OWNER/REPO$`.
pub fn is_repo_name(name: &str) -> bool {
    let Some((owner, repo)) = name.split_once('/') else {
        return false;
    };
    let o = owner.as_bytes();
    let alnum = |b: &u8| b.is_ascii_alphanumeric();
    !o.is_empty()
        && alnum(&o[0])
        && alnum(&o[o.len() - 1])
        && o.iter().all(|b| alnum(b) || *b == b'-')
        && !repo.is_empty()
        && repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// The view schema of `provider` (JiraViewSchema and the rest), before their refines.
fn view_schema(provider: &str) -> Option<S> {
    let narrowing = || [("everyone", opt(Bool)), ("showDone", opt(Bool))];
    let mut fields: Vec<(&'static str, S)> = match provider {
        "jira" => vec![
            ("name", name()),
            ("provider", Enum(&["jira"])),
            ("site", filled()),
            ("siteName", opt(text())),
            ("board", opt(int(1.0, SAFE))),
            ("boardName", opt(text())),
            ("sprint", opt(Enum(&["current", "next"]))),
            ("filter", opt(Matches(digits))),
            ("filterName", opt(text())),
            (
                "jql",
                opt(Text {
                    trim: true,
                    min: 1,
                    max: 2000,
                }),
            ),
        ],
        "github" => vec![
            ("name", name()),
            ("provider", Enum(&["github"])),
            ("repo", Matches(is_repo_name)),
            (
                "labels",
                opt(list(Text {
                    trim: true,
                    min: 1,
                    max: usize::MAX,
                })),
            ),
            (
                "milestone",
                opt(Union(vec![int(1.0, SAFE), Only(json!("none"))])),
            ),
            ("milestoneTitle", opt(text())),
        ],
        "clickup" => vec![
            ("name", name()),
            ("provider", Enum(&["clickup"])),
            ("workspace", Matches(clickup_id)),
            ("kind", Enum(&["list", "folder", "space", "view"])),
            ("id", Matches(clickup_id)),
            ("title", opt(text())),
            ("path", opt(text())),
            ("viewType", opt(text())),
        ],
        "linear" => vec![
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
        ],
        _ => return None,
    };
    fields.extend(narrowing());
    Some(obj(fields))
}

/// The issue zod finds in a view's name, as parseWith words it.
pub fn name_issue(view: &Value) -> Option<&'static str> {
    let units = view["name"]
        .as_str()
        .map(|n| schema::js_trim(n).encode_utf16().count());
    match units {
        Some(0) => Some("Too small: expected string to have >=1 characters"),
        Some(61..) => Some("Too big: expected string to have <=60 characters"),
        _ => None,
    }
}

/// TicketViewSchema: one written before providers reads as Jira's; `None` when it does not pass.
pub fn parse_view(input: &Value) -> Option<Value> {
    let mut input = input.clone();
    if let Value::Object(map) = &mut input
        && !map.contains_key("provider")
    {
        map.insert("provider".into(), json!("jira"));
    }
    let provider = input["provider"].as_str()?.to_owned();
    let view = schema::parse(&view_schema(&provider)?, Some(&input))??;
    let has = |k: &str| view.get(k).is_some();
    let one_of = |keys: [&str; 3]| keys.iter().filter(|k| has(k)).count() == 1;
    let refined = match provider.as_str() {
        "jira" => one_of(["board", "filter", "jql"]) && (!has("sprint") || has("board")),
        "github" => view["labels"].as_array().is_none_or(|l| !l.is_empty()),
        "linear" => one_of(["team", "project", "customView"]) && (!has("cycle") || has("team")),
        _ => true,
    };
    refined.then_some(view)
}

/// TicketsSchema's output for `raw`; `None` when it does not pass.
fn parse_file(raw: &Value) -> Option<Value> {
    let mut rest = raw.as_object()?.clone();
    let views = match rest.remove("views") {
        None => Vec::new(),
        Some(v) => v
            .as_array()?
            .iter()
            .map(parse_view)
            .collect::<Option<_>>()?,
    };
    let defaults = obj(vec![
        ("notes", opt(Bool)),
        ("assign", opt(Bool)),
        ("progress", opt(Bool)),
        ("start", opt(Enum(&["worktree", "checkout"]))),
        ("untilDone", opt(Bool)),
    ]);
    let shape = obj(vec![
        ("views", empty_list()),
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
        (
            "fields",
            def(
                list(obj(vec![("id", filled()), ("name", text())])),
                json!([]),
            ),
        ),
    ]);
    let mut out = schema::parse(&shape, Some(&Value::Object(rest)))??;
    out["views"] = Value::Array(views);
    for set in out["defaults"].as_object_mut()?.values_mut() {
        set.as_object_mut()?.remove("untilDone");
    }
    // JS puts array-index keys first: a record keyed so is the original's.
    crate::js_json::ordered(&out).then_some(out)
}

fn file(call: &Call) -> Option<PathBuf> {
    crate::profile::path(call, "tickets").map(PathBuf::from)
}

fn load(file: &std::path::Path) -> Option<Value> {
    if !file.exists() {
        return Some(empty());
    }
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    parse_file(&crate::yaml::parse(&text)?)
}

/// `read`: ctx.open(), then the file, or EMPTY with none.
pub fn read(call: &Call) -> Option<Result<Value, ExitCode>> {
    if let Err(code) = crate::config::open(call)? {
        return Some(Err(code));
    }
    Some(Ok(load(&file(call)?)?))
}

/// `update`: ctx.open(), then under tickets.yaml's lock the change, the result parsed again and
/// written whole, 0600, under its header. A change that refuses (`Err(Some)`, its answer) or
/// leaves the call to the original (`Err(None)`) writes nothing.
pub fn update<R>(
    call: &Call,
    change: impl FnOnce(&mut Value) -> Result<R, Option<ExitCode>>,
) -> Option<Result<R, ExitCode>> {
    if let Err(code) = crate::config::open(call)? {
        return Some(Err(code));
    }
    let file = file(call)?;
    crate::state::locked(&file, || {
        let mut current = load(&file)?;
        let result = match change(&mut current) {
            Ok(result) => result,
            Err(refused) => return refused.map(Err),
        };
        let next = parse_file(&current)?;
        let text = crate::yaml_out::document(&next, Some(HEADER))?;
        crate::state::write_atomic(&file, text.as_bytes(), 0o600)?;
        Some(Ok(result))
    })?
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

/// `providerOf`: `id` as a provider, or core's usage error listing them.
fn provider_of(json: bool, id: &str) -> Result<&'static str, ExitCode> {
    let wanted = schema::js_trim(id).to_lowercase();
    PROVIDERS
        .iter()
        .find(|(p, _)| *p == wanted)
        .map(|(p, _)| *p)
        .ok_or_else(|| {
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

/// `view` with its line added last, as the service returns one.
fn described(view: &Value) -> Option<Value> {
    let mut out = view.clone();
    out["describe"] = json!(describe(view)?);
    Some(out)
}

fn not_found_view(json: bool, name: &str) -> ExitCode {
    fail(
        json,
        "not_found",
        &format!("no ticket view {name}; see mesa tickets views"),
    )
}

/// The index of view `name` in `tickets`.
fn view_at(tickets: &Value, name: &str) -> Option<usize> {
    tickets["views"]
        .as_array()?
        .iter()
        .position(|v| v["name"].as_str().is_some_and(|n| same(n, name)))
}

/// `findProject(ctx.open(), name)`, as `project` takes it before a change.
fn project<'a>(call: &Call, name: &'a str) -> Option<Result<&'a str, ExitCode>> {
    Some(crate::projects::opened(call, name)?.map(|()| name))
}

/// The commands over tickets.yaml alone.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    match call.name.as_str() {
        "tickets" => listed(call),
        "tickets views" => {
            let tickets = match read(call)? {
                Ok(t) => t,
                Err(code) => return Some(code),
            };
            let mut rows = Vec::new();
            let mut lines = Vec::new();
            for view in tickets["views"].as_array()? {
                let name = view["name"].as_str()?;
                let following: Vec<&str> = tickets["follows"]
                    .as_object()?
                    .iter()
                    .filter(|(_, names)| {
                        names.as_array().is_some_and(|n| {
                            n.iter().any(|x| x.as_str().is_some_and(|x| same(x, name)))
                        })
                    })
                    .map(|(p, _)| p.as_str())
                    .collect();
                let mut row = described(view)?;
                let line = format!("{name}: {}", row["describe"].as_str()?);
                lines.push(if following.is_empty() {
                    line
                } else {
                    format!("{line} (followed by {})", following.join(", "))
                });
                row["following"] = json!(following);
                rows.push(row);
            }
            let text = if lines.is_empty() {
                "No ticket views.".into()
            } else {
                lines.join("\n")
            };
            Some(say_data(json, &Value::Array(rows), &text))
        }
        "tickets views rename" => {
            let (name, to) = (call.one("name")?, call.one("to")?);
            let done = update(call, |tickets| {
                let Some(at) = view_at(tickets, name) else {
                    return Err(Some(not_found_view(json, name)));
                };
                let found = tickets["views"][at].clone();
                let mut input = found.clone();
                input["name"] = json!(to);
                let Some(renamed) = parse_view(&input) else {
                    // Only the name changed: its own limits are what fails.
                    let units = schema::js_trim(to).encode_utf16().count();
                    let message = match units {
                        0 => "Too small: expected string to have >=1 characters",
                        61.. => "Too big: expected string to have <=60 characters",
                        _ => return Err(None),
                    };
                    return Err(Some(usage_error(json, message)));
                };
                let renamed = renamed["name"].as_str().ok_or(None)?.to_owned();
                let taken = tickets["views"]
                    .as_array()
                    .ok_or(None)?
                    .iter()
                    .enumerate()
                    .any(|(i, v)| i != at && v["name"].as_str().is_some_and(|n| same(n, &renamed)));
                if taken {
                    let message = format!("ticket view {renamed} already exists");
                    return Err(Some(usage_error(json, &message)));
                }
                let old = found["name"].as_str().ok_or(None)?.to_owned();
                for names in tickets["follows"].as_object_mut().ok_or(None)?.values_mut() {
                    for n in names.as_array_mut().ok_or(None)? {
                        if n.as_str().is_some_and(|n| same(n, &old)) {
                            *n = json!(renamed);
                        }
                    }
                }
                tickets["views"][at]["name"] = json!(renamed);
                Ok(tickets["views"][at].clone())
            });
            settle(done, |view| {
                let data = described(&view)?;
                let text = format!("Renamed {name} to {}", view["name"].as_str()?);
                Some(say_data(json, &data, &text))
            })
        }
        "tickets views remove" => {
            let name = call.one("name")?;
            let done = update(call, |tickets| {
                let Some(at) = view_at(tickets, name) else {
                    return Err(Some(not_found_view(json, name)));
                };
                let removed = tickets["views"].as_array_mut().ok_or(None)?.remove(at);
                let gone = removed["name"].as_str().ok_or(None)?.to_owned();
                let follows = tickets["follows"].as_object_mut().ok_or(None)?;
                let mut kept_follows = Map::new();
                for (key, names) in std::mem::take(follows) {
                    let kept: Vec<Value> = names
                        .as_array()
                        .ok_or(None)?
                        .iter()
                        .filter(|n| !n.as_str().is_some_and(|n| same(n, &gone)))
                        .cloned()
                        .collect();
                    if !kept.is_empty() {
                        kept_follows.insert(key, Value::Array(kept));
                    }
                }
                *follows = kept_follows;
                Ok(removed)
            });
            settle(done, |view| {
                let text = format!("Removed {}", view["name"].as_str()?);
                Some(say_data(json, &view, &text))
            })
        }
        "tickets follow" => {
            let (name, wanted) = (call.one("project")?, call.one("view")?);
            let key = match project(call, name)? {
                Ok(key) => key,
                Err(code) => return Some(code),
            };
            let done = update(call, |tickets| {
                let Some(at) = view_at(tickets, wanted) else {
                    return Err(Some(not_found_view(json, wanted)));
                };
                let view = tickets["views"][at].clone();
                let provider = view["provider"].as_str().ok_or(None)?;
                let view_name = view["name"].as_str().ok_or(None)?;
                if let Some(tracker) = tracker_of(tickets, key)
                    && tracker != provider
                {
                    let message = format!(
                        "{key} tracks work in {}, and {view_name} is a {} view; see mesa tickets tracker",
                        provider_name(&tracker),
                        provider_name(provider)
                    );
                    return Err(Some(usage_error(json, &message)));
                }
                let follows = tickets["follows"].as_object_mut().ok_or(None)?;
                let mut names = follows.get(key).cloned().unwrap_or(json!([]));
                let list = names.as_array_mut().ok_or(None)?;
                if !list
                    .iter()
                    .any(|n| n.as_str().is_some_and(|n| same(n, view_name)))
                {
                    list.push(json!(view_name));
                }
                follows.insert(key.to_owned(), names.clone());
                Ok(names)
            });
            settle(done, |names| following(json, key, names))
        }
        "tickets unfollow" => {
            let (name, wanted) = (call.one("project")?, call.one("view")?);
            let key = match project(call, name)? {
                Ok(key) => key,
                Err(code) => return Some(code),
            };
            let done = update(call, |tickets| {
                let follows = tickets["follows"].as_object_mut().ok_or(None)?;
                let names: Vec<Value> = follows
                    .get(key)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|n| !n.as_str().is_some_and(|n| same(n, wanted)))
                    .collect();
                if names.is_empty() {
                    follows.remove(key);
                } else {
                    follows.insert(key.to_owned(), Value::Array(names.clone()));
                }
                Ok(Value::Array(names))
            });
            settle(done, |names| following(json, key, names))
        }
        "tickets tracker" => {
            let name = call.one("project")?;
            let given = call.one("provider").filter(|p| !p.is_empty());
            let (key, tracker) = match given {
                Some(id) => {
                    let tracker = match provider_of(json, id) {
                        Ok(t) => t,
                        Err(code) => return Some(code),
                    };
                    let key = match project(call, name)? {
                        Ok(key) => key,
                        Err(code) => return Some(code),
                    };
                    let done = update(call, |tickets| {
                        tickets["trackers"][key] = json!(tracker);
                        Ok::<_, Option<ExitCode>>(())
                    });
                    if let Err(code) = done? {
                        return Some(code);
                    }
                    (key, Some(tracker.to_owned()))
                }
                None => {
                    let key = match project(call, name)? {
                        Ok(key) => key,
                        Err(code) => return Some(code),
                    };
                    let tickets = match read(call)? {
                        Ok(t) => t,
                        Err(code) => return Some(code),
                    };
                    (key, tracker_of(&tickets, key))
                }
            };
            let text = match &tracker {
                Some(t) => format!("{key} tracks work in {t}"),
                None => format!("{key} has no tracker yet; see mesa tickets tracker {key} jira"),
            };
            Some(say_data(
                json,
                &json!({"project": key, "tracker": tracker}),
                &text,
            ))
        }
        "tickets defaults" => {
            let name = call.one("project")?;
            let start = call.values.value("start");
            if start.is_some_and(|s| s != "worktree" && s != "checkout") {
                return Some(usage_error(json, "--start is worktree or checkout"));
            }
            let mut change = Map::new();
            for flag in ["notes", "assign", "progress"] {
                match call.values.value(flag) {
                    None => {}
                    Some("on") => drop(change.insert(flag.into(), json!(true))),
                    Some("off") => drop(change.insert(flag.into(), json!(false))),
                    Some(_) => {
                        return Some(usage_error(json, &format!("--{flag} is on or off")));
                    }
                }
            }
            if let Some(start) = start {
                change.insert("start".into(), json!(start));
            }
            let set = if change.is_empty() {
                let tickets = match read(call)? {
                    Ok(t) => t,
                    Err(code) => return Some(code),
                };
                if let Err(code) = project(call, name)? {
                    return Some(code);
                }
                tickets["defaults"][name].clone()
            } else {
                let key = match project(call, name)? {
                    Ok(key) => key,
                    Err(code) => return Some(code),
                };
                let done = update(call, |tickets| {
                    let defaults = tickets["defaults"].as_object_mut().ok_or(None)?;
                    let mut next = defaults.get(key).cloned().unwrap_or(json!({}));
                    for (k, v) in &change {
                        next[k] = v.clone();
                    }
                    defaults.insert(key.to_owned(), next.clone());
                    Ok(next)
                });
                match done? {
                    Ok(next) => next,
                    Err(code) => return Some(code),
                }
            };
            let data = defaults_of(&json!({"defaults": {name: set}}), name);
            let on = |k: &str| if data[k] == true { "on" } else { "off" };
            let place = if data["start"] == "worktree" {
                "a new worktree"
            } else {
                "the main checkout"
            };
            let text = format!(
                "notes {}, assign {}, progress {}, start in {place}",
                on("notes"),
                on("assign"),
                on("progress")
            );
            Some(say_data(json, &data, &text))
        }
        "tickets prompt" => {
            let clear = call.values.given("clear");
            let given_project = call.values.value("project");
            let prompt = if clear {
                None
            } else {
                let name = call.one("name")?;
                if let Err(code) = crate::config::open(call)? {
                    return Some(code);
                }
                let file = crate::profile::path(call, "prompts")?;
                let saved = crate::prompts::list(std::path::Path::new(&file))?;
                let Some(found) = saved
                    .iter()
                    .find(|p| p["name"].as_str().is_some_and(|n| same(n, name)))
                else {
                    let message = format!("no saved prompt {name}; see mesa prompts");
                    return Some(fail(json, "not_found", &message));
                };
                Some(found["name"].as_str()?.to_owned())
            };
            let key = match given_project {
                None => None,
                Some(p) => match project(call, p)? {
                    Ok(key) => Some(key),
                    Err(code) => return Some(code),
                },
            };
            let done = update(call, |tickets| {
                let (map, at) = match key {
                    None => (tickets.as_object_mut().ok_or(None)?, "prompt"),
                    Some(key) => (tickets["prompts"].as_object_mut().ok_or(None)?, key),
                };
                match &prompt {
                    None => drop(map.remove(at)),
                    Some(p) => drop(map.insert(at.to_owned(), json!(p))),
                }
                Ok::<_, Option<ExitCode>>(())
            });
            if let Err(code) = done? {
                return Some(code);
            }
            let scope = key.unwrap_or("the profile");
            let text = match &prompt {
                Some(p) => format!("Ticket prompt for {scope}: {p}"),
                None => format!("Cleared {scope}'s ticket prompt"),
            };
            Some(say_data(
                json,
                &json!({"project": key, "prompt": prompt}),
                &text,
            ))
        }
        _ => None,
    }
}

/// `tickets.list` up to its first read of a tracker: a project with no tracker, or following none
/// of its views. `None` when there are views to read.
pub fn listed(call: &Call) -> Option<ExitCode> {
    let key = match project(call, call.one("project")?)? {
        Ok(key) => key,
        Err(code) => return Some(code),
    };
    let tickets = match read(call)? {
        Ok(t) => t,
        Err(code) => return Some(code),
    };
    let tracker = tracker_of(&tickets, key);
    let followed: Vec<Value> = followed(&tickets, key)
        .into_iter()
        .filter(|v| v["provider"].as_str() == tracker.as_deref())
        .collect();
    if tracker.is_some() && !followed.is_empty() {
        return None;
    }
    let data = json!({
        "project": key,
        "tracker": tracker,
        "prompt": tickets["prompts"].get(key).or(tickets.get("prompt")),
        "projectPrompt": tickets["prompts"].get(key),
        "defaults": defaults_of(&tickets, key),
        "views": [],
        "tickets": [],
    });
    let text = format!("{key} follows no ticket views; see mesa tickets follow");
    Some(say_data(call.json, &data, &text))
}

/// `defaults`: the project's own over DEFAULTS.
pub fn defaults_of(tickets: &Value, key: &str) -> Value {
    let mut data = defaults_base();
    for (k, v) in tickets["defaults"][key].as_object().into_iter().flatten() {
        data[k] = v.clone();
    }
    data
}

/// `setFields`'s write: the fields every ticket panel shows, none for only its own.
pub fn set_fields(call: &Call, chosen: Vec<Value>) -> Option<ExitCode> {
    let done = update(call, |tickets| {
        tickets["fields"] = Value::Array(chosen.clone());
        Ok::<_, Option<ExitCode>>(())
    });
    if let Err(code) = done? {
        return Some(code);
    }
    let names: Vec<&str> = chosen.iter().filter_map(|f| f["name"].as_str()).collect();
    let text = if names.is_empty() {
        "Ticket panels show only their own fields".into()
    } else {
        format!("Ticket panels show {}", names.join(", "))
    };
    Some(say_data(call.json, &Value::Array(chosen), &text))
}

/// `store.add`: a checked view added, unless its name is taken.
pub fn add(call: &Call, view: &Value) -> Option<ExitCode> {
    let json = call.json;
    let added = parse_view(view)?;
    let name = added["name"].as_str()?.to_owned();
    let done = update(call, |tickets| {
        if view_at(tickets, &name).is_some() {
            let message = format!("ticket view {name} already exists");
            return Err(Some(usage_error(json, &message)));
        }
        tickets["views"]
            .as_array_mut()
            .ok_or(None)?
            .push(added.clone());
        Ok(())
    });
    if let Err(code) = done? {
        return Some(code);
    }
    let text = format!("Added {name}: {}", describe(&added)?);
    Some(say_data(json, &described(&added)?, &text))
}

fn following(json: bool, key: &str, names: Value) -> Option<ExitCode> {
    let list: Vec<&str> = names.as_array()?.iter().filter_map(Value::as_str).collect();
    let text = if list.is_empty() {
        format!("{key} follows no ticket views")
    } else {
        format!("{key} follows {}", list.join(", "))
    };
    Some(say_data(
        json,
        &json!({"project": key, "following": names}),
        &text,
    ))
}

/// An update's answer: its refusal, or `then` on its result.
fn settle<R>(
    done: Option<Result<R, ExitCode>>,
    then: impl FnOnce(R) -> Option<ExitCode>,
) -> Option<ExitCode> {
    match done? {
        Err(code) => Some(code),
        Ok(value) => then(value),
    }
}
