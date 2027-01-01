//! What waits for the person, read by Mesa with the commands that only read: the bot's items, the
//! sessions, the pull requests and the tickets. A bot on a project looks at that project alone.

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::text::untrusted::short;

/// The most of one source that a look reads.
// shortcut: 25 of each, newest or most urgent first; page them if a person has more that waits.
const EACH: usize = 25;
const TITLE_CHARS: usize = 160;

/// What was read: each `{thing, stands, source, title, facts}` with its `url`, `session` or `item`.
#[derive(Default)]
pub(crate) struct Waiting {
    pub things: Vec<Value>,
    /// The sources read whole: what of them is not in `things` no longer waits.
    pub read: Vec<&'static str>,
    /// Why the others were not, in words.
    pub unread: Vec<String>,
}

impl Waiting {
    fn put(&mut self, source: &'static str, what: &str, found: Result<Found, String>) {
        match found {
            Ok(Found { things, unread }) => {
                let mut things = things;
                // One left out here is still waiting, so the source then says nothing of the rest.
                if unread.is_empty() && things.len() <= EACH {
                    self.read.push(source);
                }
                things.truncate(EACH);
                self.things.extend(things);
                self.unread
                    .extend(unread.into_iter().map(|why| format!("{what}: {why}")));
            }
            Err(why) => self.unread.push(format!("{what}: {why}")),
        }
    }
}

#[derive(Default)]
struct Found {
    things: Vec<Value>,
    unread: Vec<String>,
}

/// `mesa <words> -- <values>` in this process: each is a command that only reads.
fn read(call: &Call, words: &[&str], values: &[&str]) -> Result<Value, String> {
    crate::phone::answer::command(call, words, values)
}

pub(crate) fn waiting(call: &Call, bot: &Value) -> Waiting {
    let project = bot["project"].as_str();
    let mut all = Waiting::default();
    all.put("item", "its items", items(call, bot));
    let sessions = sessions(call, project).map_err(|failure| failure.message);
    all.put("session", "sessions", sessions);
    all.put(
        "pull-request",
        "pull requests",
        pull_requests(call, project),
    );
    all.put("ticket", "tickets", tickets(call, project));
    all
}

fn rows<'a>(data: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    data[key].as_array().into_iter().flatten()
}

fn title(text: &Value) -> Value {
    json!(short(text.as_str().unwrap_or_default(), TITLE_CHARS))
}

fn items(call: &Call, bot: &Value) -> Result<Found, String> {
    let name = bot["name"].as_str().unwrap_or_default();
    let data = read(call, &["bots", "items"], &[name])?;
    let groups = [
        ("needsYou", "needs the person"),
        ("findings", "a finding nobody took on"),
        ("planned", "planned, not started"),
    ];
    let mut things = Vec::new();
    for (group, stands) in groups {
        for item in rows(&data, group).filter(|item| item.get("snoozedUntil").is_none()) {
            things.push(
                json!({"thing": format!("item:{}", item["id"].as_str().unwrap_or_default()),
                "stands": group, "source": "item", "title": title(&item["title"]),
                "facts": {"number": item["number"], "stands": stands, "since": item["createdAt"]},
                "item": item["id"]}),
            );
        }
    }
    Ok(Found {
        things,
        ..Default::default()
    })
}

/// The sessions that ask the person something or finished unread; not those of a bot, whose own panel
/// says so, nor what a worker finished, which its parent hears.
fn sessions(call: &Call, project: Option<&str>) -> Result<Found, Failure> {
    let crew = Crew::load(call)?;
    let mut things = Vec::new();
    for row in crew::board(call)? {
        let id = row["id"].as_str().unwrap_or_default();
        let last = &row["lastState"];
        let stands = match last["state"].as_str().unwrap_or_default() {
            "waiting-permission" => "asks permission",
            "waiting-question" => "asks a question",
            _ if row["unread"] == true && row["parent"].is_null() => "finished, not read yet",
            _ => continue,
        };
        let on = project.is_none_or(|project| row["project"] == project);
        if row["managed"] != true || !on || crew::is_run(&row) || crew.bot_of(id).is_some() {
            continue;
        }
        // Only a hook says when it began; any other look gives its own time.
        let since = last["at"].as_str().filter(|_| last["source"] == "hook");
        let name = crate::sessions::record::store::title(&row, id);
        things.push(json!({"thing": format!("session:{id}"),
            "stands": format!("{stands} {}", since.unwrap_or_default()),
            "source": "session", "title": title(&json!(name)),
            "facts": {"project": row["project"], "stands": stands, "since": since}, "session": id}));
    }
    Ok(Found {
        things,
        ..Default::default()
    })
}

/// Those whose turn it is mine, and my own that someone answered, whose checks fail or that conflict.
fn pull_requests(call: &Call, project: Option<&str>) -> Result<Found, String> {
    let only = project.map(|project| format!("--project={project}"));
    let words: Vec<&str> = ["prs"].into_iter().chain(only.as_deref()).collect();
    let data = read(call, &words, &[])?;
    let things = rows(&data, "prs").filter_map(|pr| {
        let (bucket, reason) = (pr["bucket"].as_str()?, pr["reason"].as_str()?);
        let failing = pr["checks"]["state"] == "failing";
        let conflict = pr["conflict"] == true;
        let waits = match pr["turn"] == "mine" {
            true => failing || conflict || reason != "unreviewed",
            false => matches!(bucket, "need" | "updated"),
        };
        let name = format!("{}#{}", pr["project"].as_str()?, pr["number"]);
        waits.then(|| {
            json!({"thing": format!("pull-request:{name}"),
            "stands": format!("{bucket} {reason} {failing} {conflict}"),
            "source": "pull-request", "title": title(&pr["title"]),
            "facts": {"name": name, "author": pr["author"], "mine": pr["turn"] == "mine",
                "bucket": bucket, "reason": reason, "checksFail": failing, "conflict": conflict,
                "updated": pr["updatedAt"]},
            "url": pr["url"]})
        })
    });
    let said = |row: &Value| {
        let why = row["reason"].as_str().or(row["detail"].as_str());
        format!(
            "{} ({})",
            row["project"].as_str().unwrap_or("a project"),
            why.or(row["state"].as_str()).unwrap_or("not ready")
        )
    };
    let unread = ["problems", "missing"]
        .iter()
        .flat_map(|key| rows(&data, key));
    Ok(Found {
        things: things.collect(),
        unread: unread.map(said).collect(),
    })
}

/// The person's own open tickets that no session works on.
fn tickets(call: &Call, project: Option<&str>) -> Result<Found, String> {
    let data = match project {
        Some(project) => read(call, &["tickets"], &[project])?,
        None => read(call, &["tickets", "--mine"], &[])?,
    };
    let things = rows(&data, "tickets").filter_map(|ticket| {
        let free = ticket["sessions"].as_array().is_none_or(Vec::is_empty);
        let waits = ticket["mine"] == true && ticket["category"] != "done" && free;
        let id = ticket["id"].as_str().filter(|_| waits)?;
        let status = ticket["status"].as_str().unwrap_or_default();
        Some(
            json!({"thing": format!("ticket:{id}"), "stands": status, "source": "ticket",
            "title": title(&ticket["summary"]),
            "facts": {"key": ticket["key"], "status": status, "priority": ticket["priority"]},
            "url": ticket["url"]}),
        )
    });
    // A tracker that was never connected is no trouble to tell of at each look.
    let failed = ["trackers", "views"]
        .iter()
        .flat_map(|key| rows(&data, key))
        .filter(|entry| entry.get("connect").is_none());
    let unread = failed.filter_map(|entry| entry["error"].as_str().map(str::to_owned));
    Ok(Found {
        things: things.collect(),
        unread: unread.collect(),
    })
}
