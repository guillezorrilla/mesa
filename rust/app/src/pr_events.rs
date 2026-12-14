//! `mesa pr-events` (pr-events/pr-event-delivery.ts `prEventsService` over pr-events.ts
//! `scanPrEvents`): the PR events of each live session on a branch that it has not been told of,
//! read with gh from the open pull request of its branch, after a board look; `--deliver` types
//! each idle session's into it (pr_event_delivery.rs).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::say_data;
use crate::pr_event_ledger::Told;
use crate::schema::iso_ms;

/// A live session on a branch, whose pull request is watched (`PrWatch`).
pub struct Watch {
    pub session: String,
    pub project: String,
    pub branch: String,
    pub cwd: String,
    pub since: String,
}

/// `PrScan`: gh's state, the events, the problems, and the pull requests read in full.
pub struct Scan {
    pub gh: Value,
    pub events: Vec<Value>,
    pub problems: Vec<Value>,
    pub checked: Vec<Checked>,
}

/// A pull request read in full: a session's, with the checks it has now.
pub struct Checked {
    pub session: String,
    pub project: String,
    pub pr: String,
    pub checks: Vec<String>,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    if call.values.given("deliver") {
        return crate::pr_event_delivery::answer(call);
    }
    let (_, found) = scan(call)?;
    let config = crate::config::load(Path::new(&crate::profile::path(call, "config")?))??;
    let enabled = config["sessions"]["prEvents"].as_bool()?;
    let on = if enabled {
        "on"
    } else {
        "off (sessions.prEvents)"
    };
    let mut lines = vec![format!("{}; forwarding {on}", gh_line(&found.gh)?)];
    for e in &found.events {
        lines.push(format!(
            "{} #{} {} {} {}",
            e["session"].as_str()?,
            number(&e["pr"]["number"])?,
            e["kind"].as_str()?,
            e["at"].as_str()?,
            e["url"].as_str()?
        ));
    }
    lines.extend(problem_lines(&found.problems)?);
    let data = json!({"enabled": enabled, "gh": found.gh, "events": found.events, "problems": found.problems});
    Some(say_data(call.json, &data, &lines.join("\n")))
}

/// The CLI's `ghLine`.
pub fn gh_line(gh: &Value) -> Option<String> {
    Some(match gh["state"].as_str()? {
        "ready" => format!("gh: ready ({})", gh["version"].as_str()?),
        "unauthenticated" => "gh: not logged in; run gh auth login".to_owned(),
        "missing" => "gh: not installed".to_owned(),
        _ => format!("gh: unavailable ({})", gh["reason"].as_str()?),
    })
}

/// Each problem as the CLI prints it: `<project>[ #<pr>]: <reason>`.
pub fn problem_lines(problems: &[Value]) -> Option<Vec<String>> {
    problems
        .iter()
        .map(|p| {
            let pr = match p.get("pr") {
                Some(n) => format!(" #{}", number(n)?),
                None => String::new(),
            };
            Some(format!(
                "{}{pr}: {}",
                p["project"].as_str()?,
                p["reason"].as_str()?
            ))
        })
        .collect()
}

/// A JSON number as JavaScript prints it.
fn number(n: &Value) -> Option<String> {
    Some(crate::js_json::number_text(n.as_f64()?))
}

/// `sendable` with a worktree (`watched`): a live Mesa agent session, or a sleeping one, in a
/// worktree of its own.
pub fn watched(row: &Value) -> bool {
    let truthy = |k: &str| crate::js_json::truthy(&row[k]);
    let reviewable =
        row["managed"] == true && row["kind"] == "interactive" && row["agent"] != "terminal";
    let live = reviewable && truthy("alive") && !truthy("endedAt");
    let asleep = row["managed"] == true && truthy("sleeping") && !truthy("endedAt");
    (live || (reviewable && asleep)) && row.get("worktree").is_some()
}

/// The service's `scan`: the board's watched rows, and what gh finds on their pull requests.
pub fn scan(call: &Call) -> Option<(Vec<Value>, Scan)> {
    let told = crate::pr_event_ledger::read(Path::new(&crate::profile::path(call, "prEvents")?))?;
    let rows = match crate::board::empty(call) {
        Some(()) => Vec::new(),
        None => crate::board_look::rows(call, "board")?,
    };
    let rows: Vec<Value> = rows.into_iter().filter(watched).collect();
    let mut watches = Vec::new();
    for row in &rows {
        for (project, worktree) in crate::holders::held(row) {
            watches.push(Watch {
                session: row["id"].as_str()?.to_owned(),
                project,
                branch: worktree["branch"].as_str()?.to_owned(),
                cwd: worktree["path"].as_str()?.to_owned(),
                since: row["startedAt"].as_str()?.to_owned(),
            });
        }
    }
    let found = scan_prs(&watches, &told)?;
    Some((rows, found))
}

/// `scanPrEvents`: one `gh pr list` per project, then one `gh pr view` and one `gh api` per
/// matched open pull request; a call that fails is a problem of its project or pull request.
fn scan_prs(watches: &[Watch], told: &Told) -> Option<Scan> {
    let gh = crate::cli_state::cli_state("gh", &["auth", "status"])?;
    let mut found = Scan {
        gh,
        events: Vec::new(),
        problems: Vec::new(),
        checked: Vec::new(),
    };
    if found.gh["state"] != "ready" {
        return Some(found);
    }
    let mut projects: Vec<(&str, Vec<&Watch>)> = Vec::new();
    for w in watches {
        match projects.iter_mut().find(|(p, _)| *p == w.project) {
            Some((_, group)) => group.push(w),
            None => projects.push((&w.project, vec![w])),
        }
    }
    for (project, group) in projects {
        let cwd = group[0].cwd.as_str();
        if cwd.is_empty() {
            continue;
        }
        let prs = match crate::pull_requests::list(cwd)? {
            Ok((prs, _)) => prs,
            Err(reason) => {
                found
                    .problems
                    .push(json!({"project": project, "reason": reason}));
                continue;
            }
        };
        let mut branches: Vec<(String, Vec<String>)> = Vec::new();
        for w in &group {
            match branches.iter_mut().find(|(b, _)| *b == w.branch) {
                Some((_, ids)) => ids.push(w.session.clone()),
                None => branches.push((w.branch.clone(), vec![w.session.clone()])),
            }
        }
        for (pr, ids) in crate::pull_requests::match_branches(&prs, &branches) {
            let n = number(&pr["number"])?;
            if pr["state"] != "OPEN" {
                for session in ids {
                    found.checked.push(Checked {
                        session,
                        project: project.to_owned(),
                        pr: n.clone(),
                        checks: Vec::new(),
                    });
                }
                continue;
            }
            let activity = match read_activity(cwd, &n)? {
                Ok(a) => a,
                Err(reason) => {
                    found
                        .problems
                        .push(json!({"project": project, "pr": pr["number"], "reason": reason}));
                    continue;
                }
            };
            for w in group.iter().filter(|w| ids.contains(&w.session)) {
                found.events.extend(events_for(w, pr, &n, &activity, told)?);
                found.checked.push(Checked {
                    session: w.session.clone(),
                    project: project.to_owned(),
                    pr: n.clone(),
                    checks: activity.checks.iter().map(|c| c.name.clone()).collect(),
                });
            }
        }
    }
    let mut keyed = Vec::new();
    for e in found.events.drain(..) {
        keyed.push((iso_ms(e["at"].as_str()?)?, e));
    }
    keyed.sort_by_key(|(at, _)| *at);
    found.events = keyed.into_iter().map(|(_, e)| e).collect();
    Some(found)
}

/// One check run or commit status (`checkOf`).
struct Check {
    name: String,
    outcome: String,
    at: Option<String>,
    url: Option<String>,
}

/// A review, comment, or inline review comment, as its schema reads it.
struct Note {
    id: String,
    login: Option<String>,
    association: Option<String>,
    body: String,
    at: Option<String>,
    state: Option<String>,
    url: Option<String>,
    path: Option<String>,
}

struct Activity {
    checks: Vec<Check>,
    reviews: Vec<Note>,
    comments: Vec<Note>,
    inline: Vec<Note>,
}

/// `ghJson`: gh's JSON from one call in `cwd`, or why not.
fn gh_json(cwd: &str, args: &[&str]) -> Option<Result<Value, &'static str>> {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let ran = crate::process::run_in("gh", &args, 30, cwd, &[])?;
    if !ran.ok {
        return Some(Err("failed"));
    }
    Some(match crate::js_json::parse(&ran.stdout) {
        Some(Some(v)) => Ok(v),
        _ => Err("invalid-data"),
    })
}

/// `readActivity`: one pull request's checks, reviews and comments, then its inline review
/// comments, newest 100, each read as its zod schema reads it.
fn read_activity(cwd: &str, pr: &str) -> Option<Result<Activity, &'static str>> {
    let view = match gh_json(
        cwd,
        &[
            "pr",
            "view",
            pr,
            "--json",
            "statusCheckRollup,reviews,comments",
        ],
    )? {
        Ok(v) => v,
        Err(reason) => return Some(Err(reason)),
    };
    let Some((checks, reviews, comments)) = view_of(&view) else {
        return Some(Err("invalid-data"));
    };
    let path = format!(
        "repos/{{owner}}/{{repo}}/pulls/{pr}/comments?sort=created&direction=desc&per_page=100"
    );
    let inline = match gh_json(cwd, &["api", &path])? {
        Ok(v) => v,
        Err(reason) => return Some(Err(reason)),
    };
    let Some(inline) = inline
        .as_array()
        .and_then(|a| a.iter().map(inline_of).collect::<Option<Vec<_>>>())
    else {
        return Some(Err("invalid-data"));
    };
    Some(Ok(Activity {
        checks,
        reviews,
        comments,
        inline,
    }))
}

/// A key that is absent (`Some(None)`), a string, or, when `null_ok`, null; else invalid.
fn opt_text(o: &Map<String, Value>, k: &str, null_ok: bool) -> Option<Option<String>> {
    match o.get(k) {
        None => Some(None),
        Some(Value::Null) if null_ok => Some(None),
        Some(Value::String(s)) => Some(Some(s.clone())),
        _ => None,
    }
}

/// `Author`: `{login}`, null or absent.
fn author(o: &Map<String, Value>, k: &str) -> Option<Option<String>> {
    match o.get(k) {
        None | Some(Value::Null) => Some(None),
        Some(a) => Some(Some(a.as_object()?.get("login")?.as_str()?.to_owned())),
    }
}

/// `body: z.string().default('')`.
fn body(o: &Map<String, Value>) -> Option<String> {
    Some(opt_text(o, "body", false)?.unwrap_or_default())
}

fn view_of(v: &Value) -> Option<(Vec<Check>, Vec<Note>, Vec<Note>)> {
    let o = v.as_object()?;
    let rollup = match o.get("statusCheckRollup") {
        None | Some(Value::Null) => Vec::new(),
        Some(r) => r
            .as_array()?
            .iter()
            .map(check_of)
            .collect::<Option<Vec<_>>>()?,
    };
    let list = |k: &str, f: fn(&Value) -> Option<Note>| -> Option<Vec<Note>> {
        match o.get(k) {
            None => Some(Vec::new()),
            Some(a) => a.as_array()?.iter().map(f).collect(),
        }
    };
    Some((
        rollup,
        list("reviews", review_of)?,
        list("comments", comment_of)?,
    ))
}

/// `Rollup`'s union, read as `checkOf` names it.
fn check_of(v: &Value) -> Option<Check> {
    let o = v.as_object()?;
    let t = |k: &str| o.get(k)?.as_str().map(str::to_owned);
    let n = |k: &str| opt_text(o, k, true);
    match o.get("__typename")?.as_str()? {
        "CheckRun" => {
            let name = t("name")?;
            let workflow = n("workflowName")?.filter(|w| !w.is_empty());
            let full = match workflow {
                Some(w) => format!("{w} / {name}"),
                None => name,
            };
            Some(Check {
                name: crate::untrusted::short(&full, 160)?,
                outcome: n("conclusion")?.unwrap_or_default(),
                at: n("completedAt")?,
                url: n("detailsUrl")?,
            })
        }
        "StatusContext" => Some(Check {
            name: crate::untrusted::short(&t("context")?, 160)?,
            outcome: t("state")?,
            at: n("startedAt")?,
            url: n("targetUrl")?,
        }),
        _ => None,
    }
}

fn review_of(v: &Value) -> Option<Note> {
    let o = v.as_object()?;
    Some(Note {
        id: o.get("id")?.as_str()?.to_owned(),
        login: author(o, "author")?,
        association: opt_text(o, "authorAssociation", false)?,
        state: Some(o.get("state")?.as_str()?.to_owned()),
        body: body(o)?,
        at: opt_text(o, "submittedAt", true)?,
        url: None,
        path: None,
    })
}

fn comment_of(v: &Value) -> Option<Note> {
    let o = v.as_object()?;
    Some(Note {
        id: o.get("id")?.as_str()?.to_owned(),
        login: author(o, "author")?,
        association: opt_text(o, "authorAssociation", false)?,
        body: body(o)?,
        at: Some(o.get("createdAt")?.as_str()?.to_owned()),
        url: opt_text(o, "url", false)?,
        state: None,
        path: None,
    })
}

/// `ReviewComments`' items (REST: a numeric id, `user`, snake case).
fn inline_of(v: &Value) -> Option<Note> {
    let o = v.as_object()?;
    let id = o.get("id")?;
    id.as_f64()?;
    Some(Note {
        id: crate::js_json::number_text(id.as_f64()?),
        login: author(o, "user")?,
        association: opt_text(o, "author_association", false)?,
        body: body(o)?,
        path: opt_text(o, "path", false)?,
        at: Some(o.get("created_at")?.as_str()?.to_owned()),
        url: opt_text(o, "html_url", false)?,
        state: None,
    })
}

/// Check conclusions that mean a failure; CANCELLED is left out, since a newer push cancels.
const FAILED: [&str; 5] = [
    "FAILURE",
    "ERROR",
    "TIMED_OUT",
    "ACTION_REQUIRED",
    "STARTUP_FAILURE",
];
/// The associations whose text is forwarded: people who can push to the repository.
const TRUSTED: [&str; 3] = ["OWNER", "MEMBER", "COLLABORATOR"];

/// `failingKey`: one check of one pull request, as a session was told it failed.
pub fn failing_key(session: &str, project: &str, pr: &str, check: &str) -> String {
    format!("{session}:{project}:{pr}:{check}")
}

/// `linkOr`: `value` when it is an HTTPS link, else `fallback`.
fn link_or(value: Option<&String>, fallback: &Value) -> Value {
    match value {
        Some(v) if crate::pr_list::https_url(v) => json!(v),
        _ => fallback.clone(),
    }
}

/// `authored`: who wrote it, whether trusted, and only a trusted author's text.
fn authored(e: &mut Map<String, Value>, note: &Note, bot: &str) -> Option<()> {
    let login = note.login.as_deref().unwrap_or_default();
    let trusted =
        login == bot || TRUSTED.contains(&note.association.as_deref().unwrap_or_default());
    let excerpt = if trusted {
        crate::untrusted::short(&note.body, 160)?
    } else {
        String::new()
    };
    if !login.is_empty() {
        e.insert("author".into(), json!(crate::untrusted::short(login, 160)?));
    }
    e.insert("trusted".into(), json!(trusted));
    if !excerpt.is_empty() {
        e.insert("excerpt".into(), json!(excerpt));
    }
    Some(())
}

/// `eventsFor`: the events on `pr` that `watch` has not been told of.
fn events_for(w: &Watch, pr: &Value, n: &str, a: &Activity, told: &Told) -> Option<Vec<Value>> {
    // Date.parse of a start that does not read is NaN, which nothing is at or after.
    let since = iso_ms(&w.since);
    let fresh = |at: &Option<String>| -> Option<bool> {
        match (at, since) {
            (Some(at), Some(since)) => Some(iso_ms(at)? >= since),
            (Some(at), None) => iso_ms(at).map(|_| false),
            (None, _) => Some(false),
        }
    };
    let base = || {
        let mut e = Map::new();
        e.insert("session".into(), json!(w.session));
        e.insert("project".into(), json!(w.project));
        e.insert(
            "pr".into(),
            json!({"number": pr["number"], "title": pr["title"], "url": pr["url"]}),
        );
        e
    };
    let id = |kind: &str, what: &str| json!(format!("{}:{kind}:{n}:{what}", w.session));
    let mut events = Vec::new();
    for c in &a.checks {
        let Some(at) = c.at.as_ref().filter(|at| !at.is_empty()) else {
            continue;
        };
        let mut e = base();
        e.insert("check".into(), json!(c.name));
        e.insert("at".into(), json!(at));
        e.insert("url".into(), link_or(c.url.as_ref(), &pr["url"]));
        let what = format!("{}:{at}", c.name);
        if FAILED.contains(&c.outcome.as_str()) && fresh(&c.at)? {
            e.insert("kind".into(), json!("check-failed"));
            e.insert("id".into(), id("check-failed", &what));
        } else if c.outcome == "SUCCESS"
            && told
                .failing
                .contains(&failing_key(&w.session, &w.project, n, &c.name))
        {
            e.insert("kind".into(), json!("check-fixed"));
            e.insert("id".into(), id("check-fixed", &what));
        } else {
            continue;
        }
        events.push(e);
    }
    for (kind, notes, bot) in [
        ("review", &a.reviews, "github-actions"),
        ("comment", &a.comments, "github-actions"),
        ("review-comment", &a.inline, "github-actions[bot]"),
    ] {
        for note in notes {
            if !fresh(&note.at)? {
                continue;
            }
            let mut e = base();
            e.insert("kind".into(), json!(kind));
            e.insert("id".into(), id(kind, &note.id));
            e.insert("at".into(), json!(note.at));
            if let Some(state) = &note.state {
                e.insert("state".into(), json!(state));
            }
            let url = if kind == "review" {
                pr["url"].clone()
            } else {
                link_or(note.url.as_ref(), &pr["url"])
            };
            e.insert("url".into(), url);
            if let Some(path) = note.path.as_ref().filter(|p| !p.is_empty()) {
                e.insert("path".into(), json!(crate::untrusted::short(path, 160)?));
            }
            authored(&mut e, note, bot)?;
            events.push(e);
        }
    }
    Some(
        events
            .into_iter()
            .filter(|e| {
                !told
                    .delivered
                    .contains(e["id"].as_str().unwrap_or_default())
            })
            .map(Value::Object)
            .collect(),
    )
}

/// Whether a look at the board (`sessions.list`) sees nothing: no session record and an agent
/// listing that is provably empty; `keep_empty_listing` then writes what the look keeps.
pub fn empty_board(call: &Call) -> Option<bool> {
    let sessions = crate::profile::path(call, "sessions")?;
    Some(!has_record(Path::new(&sessions))? && listing_empty()?)
}

/// keptListing of an empty look: into sessions/ only when it exists.
pub fn keep_empty_listing(call: &Call) -> Option<()> {
    if Path::new(&crate::profile::path(call, "sessions")?).is_dir() {
        let kept = json!({"at": crate::state::now_iso(), "processes": []});
        let listing = crate::profile::path(call, "listing")?;
        let _ =
            crate::state::write_atomic(Path::new(&listing), format!("{kept}\n").as_bytes(), 0o600);
    }
    Some(())
}

/// Whether the session store holds a record file (`RECORD_FILE`, `<8 of [0-9a-z]>.json`);
/// `None` when the folder cannot be read.
fn has_record(dir: &Path) -> Option<bool> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
    };
    for entry in entries {
        let entry = entry.ok()?;
        let name = entry.file_name();
        let name = name.to_str()?;
        let id = name.strip_suffix(".json").unwrap_or_default();
        let is_id = id.len() == 8
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase());
        if is_id && entry.file_type().ok()?.is_file() {
            return Some(true);
        }
    }
    Some(false)
}

/// `listAgentProcesses` lists nothing: Claude Code's `claude agents` cannot start (not on PATH)
/// and Codex has no rollout under `$CODEX_HOME/sessions`; antigravity lists none.
fn listing_empty() -> Option<bool> {
    if crate::which::on_path("claude") {
        return Some(false);
    }
    let codex = match std::env::var("CODEX_HOME").ok().filter(|h| !h.is_empty()) {
        Some(home) => home,
        None => format!(
            "{}/.codex",
            std::env::var("HOME").ok().filter(|h| !h.is_empty())?
        ),
    };
    Some(!crate::fresh::has_files(
        &Path::new(&codex).join("sessions"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_record_files_count() {
        let dir = std::env::temp_dir().join(format!("mesa-pr-events-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("logs")).unwrap();
        std::fs::write(dir.join("listing.json"), "{}").unwrap();
        std::fs::write(dir.join("ABCDEFGH.json"), "{}").unwrap();
        assert_eq!(has_record(&dir), Some(false));
        std::fs::write(dir.join("ab12cd34.json"), "{}").unwrap();
        assert_eq!(has_record(&dir), Some(true));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(has_record(&dir), Some(false));
    }
}
