//! What waits for the person, read by Mesa with the commands that only read: the bot's items, the
//! sessions, the pull requests and the tickets. A bot with projects looks at those alone.

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::bots::projects;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::text::untrusted::short;

const TITLE_CHARS: usize = 160;

/// What was read: each `{thing, stands, source, title, facts}` with its `url`, `session` or `item`.
#[derive(Default)]
pub(crate) struct Waiting {
    pub things: Vec<Value>,
    /// How each `thing` begins that was not read whole: one that is not in `things` may still wait.
    pub partial: Vec<String>,
    /// Why they were not, in words.
    pub unread: Vec<String>,
    /// Whether any source answered.
    pub read: bool,
}

impl Waiting {
    /// What was `found`, or why nothing was: each `thing` of it begins with `source`.
    fn put(&mut self, source: &str, what: &str, found: Result<Found, String>) {
        let found = match found {
            Ok(found) => {
                self.read = true;
                found
            }
            Err(why) => Found {
                partial: vec![source.to_owned()],
                unread: vec![why],
                ..Default::default()
            },
        };
        self.things.extend(found.things);
        self.partial.extend(found.partial);
        let told = found.unread.into_iter().map(|why| format!("{what}: {why}"));
        self.unread.extend(told);
    }

    /// Whether `thing` surely waits no more: it is not here, and its source was read whole.
    pub fn is_gone(&self, thing: &str) -> bool {
        !self.things.iter().any(|each| each["thing"] == thing)
            && !self.partial.iter().any(|part| thing.starts_with(part))
    }
}

#[derive(Default)]
struct Found {
    things: Vec<Value>,
    partial: Vec<String>,
    unread: Vec<String>,
}

/// `mesa <words> -- <values>` in this process: each is a command that only reads.
fn read(call: &Call, words: &[&str], values: &[&str]) -> Result<Value, String> {
    crate::phone::answer::command(call, words, values)
}

/// The apps of `bot` that are off, by their key: what such a service holds is kept from it here too.
struct Off(Vec<String>);

impl Off {
    fn of(bot: &Value) -> Off {
        let names = bot["appsOff"].as_array().into_iter().flatten();
        let names = names.filter_map(|app| app["name"].as_str());
        Off(names.map(crate::agents::apps::key).collect())
    }

    /// Whether the app of `provider`, a tracker or a forge, is one: `atlassian` is that of two.
    fn has(&self, provider: &Value) -> bool {
        let provider = provider.as_str().unwrap_or_default();
        let maker = match provider {
            "jira" | "bitbucket" => "atlassian",
            other => other,
        };
        let named = |key: &String| key.starts_with(provider) || key.starts_with(maker);
        !provider.is_empty() && self.0.iter().any(named)
    }
}

pub(crate) fn waiting(call: &Call, bot: &Value) -> Waiting {
    let off = Off::of(bot);
    let own = projects::of(bot);
    let mut all = Waiting::default();
    all.put("item:", "its items", items(call, bot));
    let sessions = sessions(call, &own).map_err(|failure| failure.message);
    all.put("session:", "sessions", sessions);
    // With none of its own, every project at once.
    let each: Vec<Option<&str>> = match own.is_empty() {
        true => vec![None],
        false => own.into_iter().map(Some).collect(),
    };
    for project in each {
        let of = project.map_or_else(
            || "pull-request:".to_owned(),
            |project| format!("pull-request:{project}#"),
        );
        all.put(&of, "pull requests", pull_requests(call, project, &off));
        // A ticket does not say its project, so one project unread leaves all of them open.
        all.put("ticket:", "tickets", tickets(call, project, &off));
    }
    // A ticket can be in the lists of two projects.
    let mut seen = std::collections::HashSet::new();
    all.things
        .retain(|thing| seen.insert(thing["thing"].as_str().unwrap_or_default().to_owned()));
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
fn sessions(call: &Call, own: &[&str]) -> Result<Found, Failure> {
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
        let on = own.is_empty() || own.iter().any(|project| row["project"] == *project);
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
fn pull_requests(call: &Call, project: Option<&str>, off: &Off) -> Result<Found, String> {
    let only = project.map(|project| format!("--project={project}"));
    let words: Vec<&str> = ["prs"].into_iter().chain(only.as_deref()).collect();
    let data = read(call, &words, &[])?;
    let shown = rows(&data, "prs").filter(|pr| !off.has(&pr["provider"]));
    let things = shown.filter_map(|pr| {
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
    let unread: Vec<&Value> = ["blocked", "problems", "missing"]
        .iter()
        .flat_map(|key| rows(&data, key))
        .collect();
    let partial = unread.iter().filter_map(|row| row["project"].as_str());
    Ok(Found {
        things: things.collect(),
        partial: partial
            .map(|project| format!("pull-request:{project}#"))
            .collect(),
        unread: unread.into_iter().map(said).collect(),
    })
}

/// The person's own open tickets that no session works on.
fn tickets(call: &Call, project: Option<&str>, off: &Off) -> Result<Found, String> {
    let mut data = match project {
        Some(project) => read(call, &["tickets"], &[project])?,
        None => read(call, &["tickets", "--mine"], &[])?,
    };
    if off.has(&data["tracker"]) {
        return Ok(Found::default());
    }
    for (key, provider) in [("tickets", "provider"), ("trackers", "tracker")] {
        if let Some(rows) = data[key].as_array_mut() {
            rows.retain(|row| !off.has(&row[provider]));
        }
    }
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
    let (mut partial, mut unread) = (Vec::new(), Vec::new());
    for entry in ["trackers", "views"]
        .iter()
        .flat_map(|key| rows(&data, key))
    {
        // Of every tracker each entry names its own; a project has one, with its views.
        let tracker = entry["tracker"].as_str().or(data["tracker"].as_str());
        let error = entry["error"].as_str();
        if error.is_some() || entry["more"] == true {
            partial.push(format!("ticket:{}:", tracker.unwrap_or_default()));
        }
        // One that was never connected is no trouble to tell of at each look.
        let never = entry["connect"]
            .as_str()
            .map(|source| crate::sources::fetch::not_connected(source).message);
        unread.extend(
            error
                .filter(|why| never.as_deref() != Some(why))
                .map(str::to_owned),
        );
    }
    // Without the account none reads as the person's, and nothing says so.
    let mut trackers: Vec<&str> = rows(&data, "tickets")
        .filter_map(|ticket| ticket["provider"].as_str())
        .collect();
    trackers.sort_unstable();
    trackers.dedup();
    for tracker in trackers {
        let mut theirs = rows(&data, "tickets").filter(|ticket| ticket["provider"] == tracker);
        if !theirs.any(|ticket| ticket["mine"] == true) {
            partial.push(format!("ticket:{tracker}:"));
        }
    }
    Ok(Found {
        things: things.collect(),
        partial,
        unread,
    })
}
