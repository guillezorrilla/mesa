//! What a question to Ask is about: the whole range, an error group (`--group`) or entries named by id
//! (`--entry`), and the reads each takes.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::usage_error;
use crate::logs::cloud::agent::{mask_entry, mask_text};
use crate::logs::cloud::ask::entries::{self, Named};
use crate::logs::cloud::ask::range;
use crate::logs::cloud::errors::groups::{group_key, group_name, key_of, name_of};
use crate::logs::cloud::gcloud::Error;
use crate::logs::cloud::query::{self as q, Query, Read};

/// What the flags say a question is about.
pub(super) enum About {
    Range,
    /// A group, as `group_name` gives it, masked as the groups read are.
    Group(String),
    Entries(Vec<Named>),
}

/// What an Ask read.
pub(super) struct Found {
    /// The entries asked about, whole.
    pub asked: Vec<Value>,
    /// What surrounds them, else the newest entries.
    pub read: Read,
    /// The services it is about, each `<project>/<name>`.
    pub refs: Vec<String>,
    /// The filters a person set, as the turn keeps them.
    pub own: Value,
    pub focus: Focus,
    pub range: Value,
}

/// What the question is about, masked as the rest is. Nothing when it is about the whole range.
#[derive(Default)]
pub(super) struct Focus {
    pub entries: Vec<Value>,
    /// The error groups asked about, or those of `entries`, as `group_name` gives them.
    pub groups: Vec<String>,
}

impl Focus {
    pub fn none(&self) -> bool {
        self.entries.is_empty() && self.groups.is_empty()
    }

    pub fn has(&self, group: &Value) -> bool {
        let project = group["project"].as_str().unwrap_or_default();
        self.groups.contains(&name_of(group))
            // Error Reporting's own groups have an id of its own.
            || self.groups.contains(&group_name(project, &group_key(group)))
    }

    /// The entries asked about and the groups they fall in, by how the logs' errors are grouped.
    fn on(entries: &[Value], mask: bool) -> Self {
        let named = |e: &Value| {
            let message = e["message"].as_str().unwrap_or_default();
            let keys = match mask {
                // Error Reporting's groups are keyed by a sample that is masked already.
                true => vec![mask_text(&key_of(message)), key_of(&mask_text(message))],
                false => vec![key_of(message)],
            };
            let project = e["project"].as_str().unwrap_or_default().to_owned();
            keys.into_iter().map(move |key| group_name(&project, &key))
        };
        Self {
            groups: entries.iter().flat_map(named).collect(),
            entries: match mask {
                true => entries.iter().map(mask_entry).collect(),
                false => entries.to_vec(),
            },
        }
    }
}

impl About {
    /// `--entry` and `--group`, checked.
    pub fn from_call(call: &Call, mask: bool) -> Result<Self, ExitCode> {
        let wrong = |message: &str| usage_error(call.json, message);
        let given = call.values.values("entry");
        if given.len() > entries::MOST {
            let most = entries::MOST;
            let message = format!("ask about {most} entries at most, not {}", given.len());
            return Err(wrong(&message));
        }
        let named: Option<Vec<Named>> = given.iter().map(|text| Named::parse(text)).collect();
        let named = named
            .ok_or_else(|| wrong("--entry must be <project>/<id>, or <project>/<id>@<time>"))?;
        let Some(group) = call.values.value("group") else {
            return Ok(match named.is_empty() {
                true => About::Range,
                false => About::Entries(named),
            });
        };
        let (project, id) = group.split_once('/').ok_or_else(|| {
            wrong("--group must be <project>/<id>, as mesa logs errors gives them")
        })?;
        if !named.is_empty() {
            return Err(wrong("pass --entry or --group, not both"));
        }
        let name = group_name(project, id);
        Ok(About::Group(if mask { mask_text(&name) } else { name }))
    }

    /// `query` as it reads what this is about: entries say which projects, whatever the filters pick.
    pub fn narrow(&self, query: Query) -> Query {
        match self {
            About::Entries(named) => Query {
                projects: Some(entries::projects(named)),
                services: None,
                ..query
            },
            _ => query,
        }
    }

    /// The entries and the range of `query`, which `narrow` gave.
    pub fn read(
        self,
        call: &Call,
        gcp: &Value,
        query: &Query,
        now: i64,
        mask: bool,
    ) -> Result<Found, Error> {
        let group = match self {
            About::Entries(named) => return read_entries(call, gcp, query, &named, now, mask),
            About::Group(name) => Some(name),
            About::Range => None,
        };
        let mut whole = Query {
            limit: None,
            ..query.clone()
        };
        if group.is_some() {
            // A group's own filter would hide the groups it is linked with.
            whole.filter = None;
        }
        let (read, range) = std::thread::scope(|s| {
            let read = s.spawn(|| q::cloud_logs(gcp, query, now));
            let range = range::read(call, gcp, &whole, None, mask);
            let ended = |_| Err(("internal", "the Logging read failed".into(), None));
            (read.join().unwrap_or_else(ended), range)
        });
        let read = read?;
        let services = query.services.clone().filter(|s| !s.is_empty());
        Ok(Found {
            asked: Vec::new(),
            refs: services.unwrap_or_else(|| services_of(&read.entries)),
            own: query.own(),
            focus: Focus {
                entries: Vec::new(),
                groups: group.into_iter().collect(),
            },
            read,
            range,
        })
    }
}

/// `About::read` of the entries `named`: their range is of their services, whatever filter picked
/// them in the list, and is read once they say how far it reaches.
fn read_entries(
    call: &Call,
    gcp: &Value,
    query: &Query,
    named: &[Named],
    now: i64,
    mask: bool,
) -> Result<Found, Error> {
    let (asked, read) = entries::read(gcp, &query.env, named, now)?;
    let refs = services_of(&asked);
    let served = asked.iter().all(|e| e["service"].is_string());
    let whole = Query {
        env: query.env.clone(),
        projects: query.projects.clone(),
        since: entries::reach(&asked, query.since.as_deref(), now),
        services: served.then(|| refs.clone()),
        ..Query::default()
    };
    Ok(Found {
        range: range::read(call, gcp, &whole, entries::deployed(&asked), mask),
        own: json!({"filter": entries::ids(named)}),
        focus: Focus::on(&asked, mask),
        asked,
        read,
        refs,
    })
}

/// The service of each of `entries`, as `--service` names it.
fn services_of(entries: &[Value]) -> Vec<String> {
    let service = |e: &Value| {
        let text = |key: &str| e[key].as_str().unwrap_or("-");
        format!("{}/{}", text("project"), text("service"))
    };
    entries.iter().map(service).collect()
}

/// `entry` as every other read gives it: only one asked about carries its detail.
pub(super) fn without_detail(mut entry: Value) -> Value {
    if let Some(entry) = entry.as_object_mut() {
        entry.remove("detail");
    }
    entry
}
