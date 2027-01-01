//! `mesa search` (packages/cli/src/commands/search.ts) over core's search/search.ts
//! (`searchWorkspace`): the fixed places, actions and settings, the profile's projects and bots
//! and the board's sessions, best match first, ranked by search/match_sorter.rs. Answered while the board is empty
//! (sessions/board/list.rs) and with words.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::search::match_sorter::{CONTAINS, MATCHES, sorted};
use crate::shared::text::capitalize::capitalize;

/// At most this many hits of a kind (`GROUP_LIMIT`).
const GROUP_LIMIT: usize = 50;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(search(call).unwrap_or_else(|code| code))
}

fn search(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let broken = |what: String| Failure::internal(format!("{what} does not read")).answer(json);
    // projects.list() opens the profile first, then the board is looked at, then the config read.
    let config = crate::profile::config::loaded(call)?;
    let file = crate::profile::context::path_of(call, "registry");
    let registry =
        crate::projects::registry::registry(Path::new(&file)).ok_or_else(|| broken(file))?;
    let projects = crate::projects::registry::rows(&registry, &config)
        .ok_or_else(|| broken("a registered project's mesa.yaml".into()))?;
    // mesa.sessions.tree(): the board as `mesa sessions --tree` reads it.
    let sessions = match crate::sessions::board::list::empty(call) {
        Some(()) => Vec::new(),
        None => crate::sessions::board::tree::tree(
            crate::sessions::board::look::rows(call, "board")
                .ok_or_else(|| broken("the board".into()))?
                .map_err(|failed| failed.print(call.json))?,
        ),
    };
    let text = call.rest("words").join(" ").trim().to_owned();
    let sessions = SessionHits::new(&sessions, &text, call.values.given("sessions"));
    let hits = if call.values.given("sessions") {
        sessions
            .first(ranked(sessions.hits.clone(), &text))
            .into_iter()
            .take(GROUP_LIMIT)
            .collect()
    } else {
        // Bots that cannot be read are none, as in the app.
        let bots = crate::bots::store::list(call).unwrap_or_default();
        workspace(&projects, &bots, &config["shortcuts"], &text, &sessions)
    };
    let shown = if hits.is_empty() {
        "no matches".to_owned()
    } else {
        let rows: Vec<Vec<&str>> = hits
            .iter()
            .map(|hit| {
                let cell = |key: &str| hit[key].as_str().unwrap_or_default();
                let disabled = if hit["disabled"] == true {
                    "(unavailable)"
                } else {
                    ""
                };
                vec![
                    cell("kind"),
                    cell("label"),
                    cell("detail"),
                    cell("shortcut"),
                    disabled,
                ]
            })
            .collect();
        crate::cli::columns::columns(&rows).join("\n")
    };
    Ok(say_data(json, &Value::Array(hits), &shown))
}

/// The board's sessions as hits: open ones first (with no text, only those), newest first, or the
/// switcher's order by need; and those whose pull request a `#123` names, which lead.
struct SessionHits {
    hits: Vec<Value>,
    with_pr: Vec<String>,
}

impl SessionHits {
    fn new(rows: &[Value], text: &str, switcher: bool) -> Self {
        let state = |r: &Value| {
            r["lastState"]["state"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        let over = |r: &Value| {
            r.get("endedAt").is_some() || ["done", "failed", "stopped"].contains(&state(r).as_str())
        };
        let need = |r: &Value| match state(r).as_str() {
            "waiting-permission" | "waiting-question" => 0,
            _ if r["unread"] == true => 1,
            "idle" => 2,
            _ => 3,
        };
        let mut open: Vec<&Value> = rows
            .iter()
            .filter(|r| !text.is_empty() || !over(r))
            .collect();
        let at = |r: &Value| r["lastState"]["at"].as_str().unwrap_or_default().to_owned();
        let newest =
            |a: &&Value, b: &&Value| crate::shared::text::collate::locale_cmp(&at(b), &at(a));
        if switcher && text.is_empty() {
            open.sort_by(|a, b| need(a).cmp(&need(b)).then_with(|| newest(a, b)));
        } else {
            open.sort_by(|a, b| over(a).cmp(&over(b)).then_with(|| newest(a, b)));
        }
        let hits = open
            .iter()
            .map(|r| {
                let project = crate::sessions::record::store::project_label(r["project"].as_str().unwrap_or_default());
                let mut detail: Vec<String> = vec![project.to_owned(), r["agent"].as_str().unwrap_or_default().to_owned()];
                if let Some(branch) = ["gitBranch", "worktree", "pending"].iter().find_map(|k| {
                    let v = if *k == "gitBranch" { &r[*k] } else { &r[*k]["branch"] };
                    v.as_str().filter(|b| !b.is_empty())
                }) {
                    detail.push(branch.to_owned());
                }
                if let Some(n) = r["pr"]["number"].as_i64() {
                    detail.push(format!("#{n}"));
                }
                let detail: Vec<String> = detail.into_iter().filter(|d| !d.is_empty()).collect();
                let label = r.as_object().map(crate::sessions::record::store::label).unwrap_or_default();
                json!({"kind": "session", "id": r["id"], "label": label, "detail": format!("{} · {}", detail.join(" · "), state(r))})
            })
            .collect();
        let number = text.strip_prefix('#').unwrap_or(text);
        let with_pr = if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
            let n: f64 = number.parse().unwrap_or(f64::NAN);
            rows.iter()
                .filter(|r| r["pr"]["number"].as_f64() == Some(n))
                .filter_map(|r| r["id"].as_str().map(str::to_owned))
                .collect()
        } else {
            Vec::new()
        };
        SessionHits { hits, with_pr }
    }

    /// `prFirst`: the sessions a `#123` names lead.
    fn first(&self, hits: Vec<Value>) -> Vec<Value> {
        let named = |h: &Value| {
            h["kind"] == "session" && self.with_pr.iter().any(|id| h["id"] == id.as_str())
        };
        let lead = self.hits.iter().filter(|h| named(h)).cloned();
        lead.chain(hits.iter().filter(|h| !named(h)).cloned())
            .collect()
    }
}

/// `searchWorkspace(projects, sessions, text, {bots, shortcuts})`.
fn workspace(
    projects: &[Value],
    bots: &[Value],
    shortcuts: &Value,
    text: &str,
    sessions: &SessionHits,
) -> Vec<Value> {
    let can_start = projects.iter().any(|p| p["exists"] == true);
    let mut hits = commands(shortcuts, can_start);
    hits.extend(projects.iter().map(|p| {
        json!({"kind": "project", "id": p["name"], "label": p["label"], "detail": format!("{} · {}", p["name"].as_str().unwrap_or_default(), p["path"].as_str().unwrap_or_default())})
    }));
    hits.extend(bots.iter().map(|bot| {
        let name = bot["name"].as_str().unwrap_or_default();
        let detail = match bot["project"].as_str() {
            Some(project) => format!("Bot in {project}"),
            None => "Bot".to_owned(),
        };
        json!({"kind": "bot", "id": name, "label": capitalize(&name.replace('-', " ")), "detail": detail})
    }));
    hits.extend(sessions.hits.iter().cloned());
    let hits = sessions.first(ranked(hits, text));
    // Groups in the order of their best hit; with no text, the 8 newest sessions.
    let mut kinds: Vec<&Value> = Vec::new();
    for hit in &hits {
        if !kinds.contains(&&hit["kind"]) {
            kinds.push(&hit["kind"]);
        }
    }
    let mut out: Vec<Value> = kinds
        .iter()
        .flat_map(|&kind| {
            let limit = if kind == "session" && text.is_empty() {
                8
            } else {
                GROUP_LIMIT
            };
            hits.iter().filter(move |h| &h["kind"] == kind).take(limit)
        })
        .cloned()
        .collect();
    if text.is_empty() {
        return out;
    }
    let impact = projects
        .iter()
        .map(|p| {
            json!({"kind": "impact", "id": format!("project:{}", p["name"].as_str().unwrap_or_default()), "project": p["name"], "label": format!("Impact: {}", p["label"].as_str().unwrap_or_default()), "detail": "What Mesa decided and kept in this project"})
        })
        .chain(sessions.hits.iter().map(|s| {
            json!({"kind": "impact", "id": format!("session:{}", s["id"].as_str().unwrap_or_default()), "session": s["id"], "label": format!("Impact: {}", s["label"].as_str().unwrap_or_default()), "detail": "What Mesa decided and kept in this session"})
        }))
        .collect();
    out.extend(ranked(impact, text).into_iter().take(GROUP_LIMIT));
    out.push(json!({"kind": "vault", "id": text, "label": "Search vault", "detail": format!("\"{text}\" in this profile's vault")}));
    out
}

/// `ranked`: every label match first, then the hits whose detail or id contains the text; one
/// that is not a string matches as empty.
fn ranked(hits: Vec<Value>, text: &str) -> Vec<Value> {
    if text.is_empty() {
        return hits;
    }
    let field = |hit: &Value, key: &str| hit[key].as_str().unwrap_or_default().to_owned();
    let labels: Vec<Vec<String>> = hits.iter().map(|h| vec![field(h, "label")]).collect();
    let by_label = sorted(&as_refs(&labels), text, MATCHES);
    let rest: Vec<usize> = (0..hits.len()).filter(|i| !by_label.contains(i)).collect();
    let others: Vec<Vec<String>> = rest
        .iter()
        .map(|&i| vec![field(&hits[i], "detail"), field(&hits[i], "id")])
        .collect();
    let by_other = sorted(&as_refs(&others), text, CONTAINS);
    by_label
        .into_iter()
        .chain(by_other.into_iter().map(|i| rest[i]))
        .map(|i| hits[i].clone())
        .collect()
}

fn as_refs(rows: &[Vec<String>]) -> Vec<Vec<&str>> {
    rows.iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect()
}

/// `commands`: the places to go, things to do, and settings, with the profile's keys.
fn commands(shortcuts: &Value, can_start: bool) -> Vec<Value> {
    let key = |name: &str| shortcuts[name].clone();
    let hit = |kind: &str, id: &str, label: &str, detail: &str| json!({"kind": kind, "id": id, "label": label, "detail": detail});
    let keyed = |kind: &str, id: &str, label: &str, detail: &str, shortcut: Value| json!({"kind": kind, "id": id, "label": label, "detail": detail, "shortcut": shortcut});
    let mut start = keyed(
        "action",
        "new-session",
        "New session",
        if can_start {
            "Start an agent in a project"
        } else {
            "Add a project first"
        },
        key("newSession"),
    );
    if !can_start {
        start["disabled"] = json!(true);
    }
    // The CLI has no session in view, which is the one the app's palette shares or opens a file beside.
    let mut share = hit(
        "action",
        "share-session",
        "Share session",
        "Open a session first",
    );
    share["disabled"] = json!(true);
    let mut open = keyed(
        "action",
        "open-file",
        "Open file",
        "Open a session first",
        json!("Mod+P"),
    );
    open["disabled"] = json!(true);
    vec![
        keyed(
            "navigation",
            "sessions",
            "Sessions",
            "Open session workspace",
            key("board"),
        ),
        hit(
            "navigation",
            "reviews",
            "Reviews",
            "Pull requests that ask something of you",
        ),
        hit(
            "navigation",
            "logs",
            "Cloud logs",
            "Error Reporting and Logs Explorer for Google Cloud projects",
        ),
        hit(
            "navigation",
            "api",
            "API Studio",
            "Browse collections and send HTTP requests",
        ),
        hit(
            "navigation",
            "grid",
            "Open Grid View",
            "View all sessions in a grid",
        ),
        hit(
            "navigation",
            "automations",
            "Automations",
            "Manage optional profile rules",
        ),
        hit(
            "navigation",
            "impact",
            "Impact",
            "What Mesa decided and kept for you",
        ),
        hit(
            "navigation",
            "office",
            "Office",
            "Watch your agents at their desks",
        ),
        hit("navigation", "doctor", "Doctor", "Check Mesa's health"),
        hit("navigation", "help", "Help", "Read commands and guidance"),
        start,
        open,
        share,
        keyed(
            "action",
            "switch-session",
            "Switch session",
            "Jump to an open session, what needs you first",
            key("switchSession"),
        ),
        keyed(
            "action",
            "shortcuts",
            "Show keyboard shortcuts",
            "View and change keys",
            json!("Mod+/"),
        ),
        hit(
            "action",
            "open-vault",
            "Open in Obsidian",
            "Open this profile's vault in Obsidian",
        ),
        hit(
            "setting",
            "profile",
            "Profile settings",
            "Change the current profile and its settings",
        ),
        hit(
            "setting",
            "preferences",
            "Preferences",
            "Change display and terminal options",
        ),
        hit(
            "setting",
            "prompts",
            "Saved prompts",
            "Manage reusable text",
        ),
        hit(
            "setting",
            "backup",
            "Local backup",
            "Create or restore a profile backup",
        ),
        hit(
            "setting",
            "smarter-decisions",
            "Set up smarter decisions",
            "Connect a decision model so sessions get the right notes",
        ),
    ]
}
