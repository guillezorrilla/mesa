//! The mesa-vault tools a bound server serves (vault/mount/tools.ts `callVaultTool`): each
//! argument checked as its zod schema checks it, in zod's words, then the owner its `mesa vault`
//! command calls, for the bound session and its project, answered with that command's --json data
//! as text, or its refusal as a tool error.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::args::Parsed;
use crate::cli::dispatch::{Bound, Call};
use crate::sessions::record::store::GENERAL_PROJECT;

/// One argument's schema, as tools.ts writes it.
enum Kind {
    Text,
    Flag,
    /// `z.number().int().min(1).max(n)`.
    Count(f64),
    /// `unit`: `z.number().min(0).max(1)`.
    Unit,
    /// `z.record(z.string(), unit)`.
    Odds,
}

/// Each tool's arguments: name, schema, required.
fn shape(tool: &str) -> Option<Vec<(&'static str, Kind, bool)>> {
    use Kind::*;
    Some(match tool {
        "project_context" => vec![("project", Text, false)],
        "read_note" => vec![("path", Text, true)],
        "search_vault" => vec![
            ("query", Text, true),
            ("project", Text, false),
            ("all", Flag, false),
            ("limit", Count(50.0), false),
        ],
        "session_goals" => vec![("limit", Count(20.0), false)],
        "save_decision" => vec![
            ("title", Text, true),
            ("decision", Text, true),
            ("rationale", Text, true),
            ("probabilities", Odds, false),
            ("confidence", Unit, false),
        ],
        "save_summary" => vec![("summary", Text, true)],
        "save_note" => vec![
            ("title", Text, true),
            ("body", Text, true),
            ("path", Text, false),
        ],
        _ => return None,
    })
}

fn wrong(expected: &str, v: Option<&Value>) -> String {
    format!(
        "Invalid input: expected {expected}, received {}",
        crate::shared::formats::schema::type_of(v)
    )
}

/// A number's issues: not one, not a safe integer (`int`), below `min` or above `max`.
fn number(v: &Value, int: bool, min: f64, max: f64) -> Vec<String> {
    let Some(n) = v.as_f64() else {
        return vec![wrong("number", Some(v))];
    };
    let mut issues = Vec::new();
    if int && (n.fract() != 0.0 || n.abs() > 9_007_199_254_740_991.0) {
        issues.push(wrong("int", Some(v)));
    }
    let shown = crate::shared::formats::js_json::number_text;
    if n < min {
        issues.push(format!("Too small: expected number to be >={}", shown(min)));
    }
    if n > max {
        issues.push(format!("Too big: expected number to be <={}", shown(max)));
    }
    issues
}

/// `misfit`: why `args` do not fit the tool's strict schema, each issue `path: message`; none
/// when they fit.
fn misfit(fields: &[(&str, Kind, bool)], args: &Value) -> Option<String> {
    let Some(given) = args.as_object() else {
        return Some(format!("arguments: {}", wrong("object", Some(args))));
    };
    let mut issues: Vec<(String, String)> = Vec::new();
    for (name, kind, required) in fields {
        let Some(v) = given.get(*name) else {
            if *required {
                let expected = if matches!(kind, Kind::Text) {
                    "string"
                } else {
                    "number"
                };
                issues.push(((*name).into(), wrong(expected, None)));
            }
            continue;
        };
        let found = match kind {
            Kind::Text if !v.is_string() => vec![wrong("string", Some(v))],
            Kind::Flag if !v.is_boolean() => vec![wrong("boolean", Some(v))],
            Kind::Count(max) => number(v, true, 1.0, *max),
            Kind::Unit => number(v, false, 0.0, 1.0),
            Kind::Odds => match v.as_object() {
                None => vec![wrong("record", Some(v))],
                Some(odds) => {
                    for (option, p) in odds {
                        for issue in number(p, false, 0.0, 1.0) {
                            issues.push((format!("{name}.{option}"), issue));
                        }
                    }
                    Vec::new()
                }
            },
            _ => Vec::new(),
        };
        issues.extend(found.into_iter().map(|i| ((*name).to_owned(), i)));
    }
    let unknown: Vec<String> = given
        .keys()
        .filter(|k| !fields.iter().any(|(name, _, _)| name == k))
        .map(|k| crate::shared::formats::js_json::compact(&json!(k)))
        .collect();
    if !unknown.is_empty() {
        let s = if unknown.len() == 1 { "" } else { "s" };
        issues.push((
            String::new(),
            format!("Unrecognized key{s}: {}", unknown.join(", ")),
        ));
    }
    (!issues.is_empty()).then(|| {
        issues
            .iter()
            .map(|(path, m)| format!("{}: {m}", if path.is_empty() { "arguments" } else { path }))
            .collect::<Vec<_>>()
            .join("; ")
    })
}

/// `callVaultTool` for `session`: the tool's result; `Some(None)` for no such tool, `None` where
/// its owner leaves the call to the original.
pub fn call_tool(
    call: &Call,
    session: &Map<String, Value>,
    name: &str,
    args: &Value,
) -> Option<Option<Value>> {
    let Some(fields) = shape(name) else {
        return Some(None);
    };
    if let Some(why) = misfit(&fields, args) {
        return Some(Some(crate::vault::mcp::server::tool_text(
            &format!("{name}: {why}"),
            true,
        )));
    }
    let envelope = crate::cli::output::captured(|| run(call, session, name, args))
        .unwrap_or_else(|| json!({"ok": false, "error": {"message": format!("{name} failed")}}));
    Some(Some(if envelope["ok"] == json!(true) {
        crate::vault::mcp::server::tool_text(
            &crate::shared::formats::js_json::compact(&envelope["data"]),
            false,
        )
    } else {
        let message = envelope["error"]["message"].as_str().unwrap_or_default();
        crate::vault::mcp::server::tool_text(message, true)
    }))
}

/// A command as the tool calls it: `name`'s options and words, this server's profile kept.
fn command(
    call: &Call,
    name: &str,
    mut given: Vec<(String, Option<String>)>,
    words: Vec<String>,
) -> Call {
    if let Some(profile) = call.values.value("profile") {
        given.push(("profile".into(), Some(profile.to_owned())));
    }
    Call {
        name: name.into(),
        args: vec![("words".into(), Bound::Rest(words))],
        values: Parsed::of(given),
        json: true,
    }
}

/// The tool's owner, answering as its command answers with --json. `name` is one `shape` knows
/// and `args` fit it.
fn run(call: &Call, session: &Map<String, Value>, name: &str, args: &Value) -> Option<ExitCode> {
    // Every refusal the owners say goes into the tool's answer, as --json says it.
    let call = &command(call, name, Vec::new(), Vec::new());
    let text = |k: &str| args.get(k).and_then(Value::as_str).map(String::from);
    let field = |k: &str| session.get(k).and_then(Value::as_str).unwrap_or_default();
    let (id, own) = (field("id").to_owned(), field("project").to_owned());
    let broken = |what: String| Some(crate::cli::output::fail(true, "internal", &what));
    let opt = |k: &str, v: Option<String>| v.map(|v| (k.to_owned(), Some(v)));
    match name {
        "project_context" | "session_goals" => {
            let config = match crate::profile::config::loaded(call) {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            let project = if name == "project_context" {
                text("project").unwrap_or(own)
            } else {
                own
            };
            if project != GENERAL_PROJECT
                && let Err(code) = crate::projects::registry::registered(call, &project)
            {
                return Some(code);
            }
            if let Err(failure) =
                crate::bots::projects::keep_caller(call, &project, "read the vault's overview")
            {
                return Some(failure.answer(true));
            }
            let dir = crate::profile::context::path_of(call, "sessions");
            let vault = config["vault"].as_str().unwrap_or_default();
            let answered = if name == "project_context" {
                crate::vault::reading::project_context::project_context(
                    Path::new(&dir),
                    vault,
                    &project,
                    Some(&id),
                    crate::library::notes::shelf::Shelf::here(call).as_ref(),
                )
            } else {
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .map_or(crate::vault::reading::session_goals::DEFAULT_GOALS, |n| {
                        n as usize
                    });
                crate::vault::reading::session_goals::session_goals(
                    Path::new(&dir),
                    vault,
                    &project,
                    limit,
                    Some(&id),
                )
                .map(|goals| goals.map(Value::Array))
            };
            Some(match answered {
                Some(Ok(data)) => crate::cli::output::say_data(true, &data, ""),
                Some(Err(failure)) => failure.answer(true),
                None => {
                    return broken(format!(
                        "the vault or the sessions of {project} do not read"
                    ));
                }
            })
        }
        "read_note" => {
            let config = match crate::profile::config::loaded(call) {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            let vault = config["vault"].as_str().unwrap_or_default();
            let path = text("path").unwrap_or_default();
            if let Some(path) = path.strip_prefix(crate::library::notes::content::PREFIX) {
                return Some(crate::vault::reading::read::company_note(call, path));
            }
            match crate::vault::reading::read::read_item(vault, &path, true) {
                None => broken(format!("{path} does not read")),
                Some(Err(failure)) => Some(failure.answer(true)),
                Some(Ok(read)) => {
                    let opened = read["path"].as_str().unwrap_or_default();
                    // Marking the note opened is best effort, as a read answers either way.
                    let _ = crate::vault::reading::read::note_opened(call, session, opened);
                    Some(crate::cli::output::say_data(true, &Value::Object(read), ""))
                }
            }
        }
        "search_vault" => {
            let project = (args.get("all") != Some(&json!(true)))
                .then(|| {
                    text("project").or_else(|| {
                        crate::receipts::record_scope::project_scope(&own).map(String::from)
                    })
                })
                .flatten();
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .map(|n| n.to_string());
            let mut given: Vec<_> = [opt("project", project), opt("limit", limit)]
                .into_iter()
                .flatten()
                .collect();
            if args.get("all") == Some(&json!(true)) {
                given.push(("all".into(), None));
            }
            let words = vec![text("query").unwrap_or_default()];
            crate::vault::reading::search::answer(&command(call, "vault search", given, words))
        }
        "save_summary" => {
            let given = vec![
                ("session".into(), Some(id)),
                ("text".into(), text("summary")),
            ];
            crate::vault::summary::answer(&command(call, "vault save summary", given, Vec::new()))
        }
        "save_note" => {
            let path = text("path");
            // noteProject: the folder's project when the session works in it, else its own.
            let folder = path.as_deref().and_then(crate::vault::save::item_project);
            let project = match folder {
                Some(f)
                    if crate::receipts::record_scope::session_projects(session).contains(&f) =>
                {
                    Some(f)
                }
                _ => crate::receipts::record_scope::project_scope(&own).map(String::from),
            };
            let given = [
                opt("title", text("title")),
                opt("text", text("body")),
                opt("path", path),
                opt("project", project),
                opt("session", Some(id)),
            ];
            let c = command(
                call,
                "vault save note",
                given.into_iter().flatten().collect(),
                Vec::new(),
            );
            crate::vault::save::answer(&c)
        }
        // "save_decision", the last tool `shape` knows.
        _ => {
            let Some(project) =
                crate::receipts::record_scope::project_scope(&own).map(String::from)
            else {
                return Some(crate::cli::output::usage_error(
                    true,
                    "a General session has no project to save it for",
                ));
            };
            let mut given: Vec<(String, Option<String>)> = ["title", "decision", "rationale"]
                .iter()
                .map(|k| ((*k).to_owned(), text(k)))
                .collect();
            given.push(("project".into(), Some(project)));
            given.push(("session".into(), Some(id)));
            let odds = args.get("probabilities").and_then(Value::as_object);
            for (option, p) in odds.into_iter().flatten() {
                // saveDecision: an option needs its name.
                if option.is_empty() {
                    let message = "a probability needs its option: <option>=<p>";
                    return Some(crate::cli::output::usage_error(true, message));
                }
                // misfit checked each is a number.
                let p =
                    crate::shared::formats::js_json::number_text(p.as_f64().unwrap_or_default());
                given.push(("probability".into(), Some(format!("{option}={p}"))));
            }
            if let Some(c) = args.get("confidence").and_then(Value::as_f64) {
                given.push((
                    "confidence".into(),
                    Some(crate::shared::formats::js_json::number_text(c)),
                ));
            }
            crate::vault::save::answer(&command(call, "vault save decision", given, Vec::new()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn misfits_in_zods_words() {
        let f = shape("search_vault").unwrap();
        assert_eq!(misfit(&f, &json!({"query": "x"})), None);
        assert_eq!(
            misfit(&f, &json!({"limit": 0, "x": 1})).unwrap(),
            "query: Invalid input: expected string, received undefined; limit: Too small: expected number to be >=1; arguments: Unrecognized key: \"x\""
        );
    }
}
