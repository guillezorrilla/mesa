//! The company's sink (`audit.sink`, ADR-0043): what the scheduler sends there each hour, and only
//! from a profile that `audit.profiles` names. A person's own export has a log of its own, so it never
//! makes the sink skip a line.

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{Value, json};

use crate::audit::chain::{Batch, Chain, State};
use crate::audit::deliver::{self, Missed, missed};
use crate::audit::event::{self, Event};
use crate::audit::line::{Writer, sha256};
use crate::audit::records::{self, Scope};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::managed::{self, Managed};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// How long one tick sends: the scheduler has other work.
const TICK_S: u64 = 30;

/// Where the sink's token is: this service, under the name `audit.sink.tokenKey` gives.
pub const SERVICE: &str = "mesa.audit";

/// Where the company's records go.
#[derive(Clone)]
enum Place {
    Folder(PathBuf),
    Https {
        url: String,
        token_key: String,
    },
    /// One this version does not send to yet.
    Other(String),
}

/// The sink as it is for this profile.
pub struct Sink {
    place: Place,
    profiles: Vec<String>,
    projects: Option<Vec<String>>,
    /// Whether this profile's records go there.
    ours: bool,
}

fn names(value: &Value) -> Option<Vec<String>> {
    let names = value.as_array()?.iter().filter_map(Value::as_str);
    Some(names.map(str::to_owned).collect())
}

/// The company's sink; none when it has none, and an error while the managed config is broken.
pub fn of(call: &Call) -> Result<Option<Sink>, Failure> {
    Ok(managed::current()?.and_then(|m| read(call, &m)))
}

fn read(call: &Call, managed: &Managed) -> Option<Sink> {
    let profiles = names(managed.only("audit.profiles")).unwrap_or_default();
    Some(Sink {
        place: place(managed)?,
        ours: profiles.contains(&crate::profile::context::current(call)),
        profiles,
        projects: names(managed.only("audit.projects")),
    })
}

fn place(managed: &Managed) -> Option<Place> {
    let sink = managed.only("audit.sink");
    let text = |key: &str| sink[key].as_str().map(str::to_owned);
    let kind = text("kind");
    match (text("dir"), text("url"), kind.as_deref()) {
        (Some(dir), _, _) => Some(Place::Folder(dir.into())),
        (_, Some(url), None | Some("https")) => Some(Place::Https {
            url,
            token_key: text("tokenKey")?,
        }),
        _ if sink.is_object() => Some(Place::Other(kind.unwrap_or_default())),
        _ => None,
    }
}

/// Where the company's records go, for `mesa doctor`.
pub fn address(managed: &Managed) -> Option<String> {
    place(managed)?.seen()["to"].as_str().map(str::to_owned)
}

impl Place {
    /// Its kind and where it is, without its token.
    fn seen(&self) -> Value {
        match self {
            Place::Folder(dir) => json!({"kind": "folder", "to": dir}),
            Place::Https { url, .. } => json!({"kind": "https", "to": url}),
            Place::Other(kind) => json!({"kind": kind, "to": null}),
        }
    }
}

impl Sink {
    /// The place, the profiles and the projects as one hash: with another of them the log is another.
    fn print(&self) -> String {
        sha256(
            json!([self.place.seen(), self.profiles, self.projects])
                .to_string()
                .as_bytes(),
        )
    }

    /// Whether some profile on this Mac is one it is for.
    fn has_profile(&self, call: &Call) -> bool {
        let root = crate::profile::context::path_of(call, "root");
        let all = Path::new(&root)
            .parent()
            .unwrap_or(Path::new("/"))
            .to_path_buf();
        self.profiles
            .iter()
            .any(|name| all.join(name).join("config.yaml").exists())
    }
}

fn dir(call: &Call) -> PathBuf {
    event::folder(call).join("sink")
}

/// Refuses to take the scheduler away from a profile whose records the company collects.
pub fn may_stop(call: &Call) -> Result<(), Failure> {
    match of(call)?.is_some_and(|sink| sink.ours) {
        true => Err(managed::rules::blocked(
            "audit.sink",
            "Removing the scheduler is not allowed",
        )),
        false => Ok(()),
    }
}

/// The scheduler's turn: sends what is due. It says nothing; `status` tells how it went.
pub fn tick(call: &Call) {
    if let Ok(Some(sink)) = of(call)
        && sink.ours
    {
        let _ = send(call, &sink);
    }
}

fn send(call: &Call, sink: &Sink) -> Option<()> {
    let dir = dir(call);
    event::private_folder(&dir)?;
    let now = crate::shared::state::now_ms();
    if Chain::peek(&dir)
        .is_some_and(|s| s.place == sink.print() && now < s.next && s.next - now <= HOUR)
    {
        return None;
    }
    // Another tick that sends has it; this one has nothing to add.
    let lock = dir.join("lock");
    crate::shared::state::waited(&lock, 0, 0, || {
        let mut chain = Chain::open(dir.clone(), &sink.print(), false).ok()?;
        let sent = run(call, sink, &mut chain, &dir);
        settle(call, &mut chain, sent);
        chain.save().ok()
    })?
    .ok()?
}

/// Every batch there is, for as long as a tick may; whether something waits still.
fn run(call: &Call, sink: &Sink, chain: &mut Chain, dir: &Path) -> Result<bool, Missed> {
    let started = Instant::now();
    if let Some(mut batch) = chain.unfinished() {
        deliver(sink, chain, &mut batch, dir)?;
        chain.done(&batch)?;
    }
    let config = crate::profile::config::opened(call)?;
    let writer = Writer::new(call, &config);
    let scope = Scope {
        projects: sink.projects.clone(),
        known: &|id| chain.knows(id),
        fresh: true,
    };
    let mut entries = records::entries(call, &config, &scope);
    let sent = chain
        .state
        .last_sent
        .as_deref()
        .and_then(crate::shared::schema::iso_ms);
    let silent = sent.is_some_and(|at| crate::shared::state::now_ms() - at >= DAY);
    if entries.is_empty() && silent {
        entries.extend(event::own("log.alive", None, json!({})));
    }
    while let Some(mut batch) = chain.batch(&writer, &mut entries) {
        if started.elapsed().as_secs() >= TICK_S {
            return Ok(true);
        }
        deliver(sink, chain, &mut batch, dir)?;
        chain.done(&batch)?;
    }
    Ok(false)
}

fn deliver(sink: &Sink, chain: &Chain, batch: &mut Batch, dir: &Path) -> Result<(), Missed> {
    // The file may have changed since the tick began: each batch asks again.
    match managed::current() {
        Ok(Some(now)) if now.sets("audit.sink") => {}
        _ => {
            return Err(missed(
                "config_changed",
                "the company's settings changed meanwhile",
            ));
        }
    }
    match &sink.place {
        Place::Folder(to) => {
            // A share that is not mounted must not become a folder of that name on this Mac.
            if !to.is_dir() {
                return Err(missed(
                    "no_folder",
                    format!("the folder {} is not there", to.display()),
                ));
            }
            let mac = place_name(&crate::audit::who::mac(), &batch.log);
            let own = to.join(mac);
            std::fs::create_dir_all(&own)
                .map_err(|e| missed("not_written", format!("{}: {e}", own.display())))?;
            deliver::folder(chain, batch, &own)
        }
        Place::Https { url, token_key } => {
            let token =
                crate::shared::keychain::answered(crate::shared::keychain::get(SERVICE, token_key))
                    .map_err(|why| missed("no_token", why))?
                    .filter(|token| !token.trim().is_empty())
                    .ok_or_else(|| {
                        let why = format!("the token {token_key} is not in this Mac's Keychain");
                        missed("no_token", why)
                    })?;
            deliver::https(chain, batch, url, token.trim(), dir)
        }
        Place::Other(kind) => Err(missed(
            "unknown_kind",
            format!("this version does not send to {kind}"),
        )),
    }
}

/// A log's own folder in a place many Macs share: the Mac's name and the start of the log's id.
fn place_name(mac: &str, log: &str) -> String {
    let safe = |c: char| {
        if c.is_ascii_alphanumeric() || c == '-' {
            c
        } else {
            '-'
        }
    };
    let mac: String = mac.chars().take(64).map(safe).collect();
    format!("{mac}-{}", &log[..8.min(log.len())])
}

/// When to go on, and an event when sending starts to fail or works again.
fn settle(call: &Call, chain: &mut Chain, sent: Result<bool, Missed>) {
    let now = crate::shared::state::now_ms();
    let before = chain.state.failures;
    match sent {
        Ok(more) => {
            chain.state.failures = 0;
            chain.state.last_error = None;
            chain.state.next = if more { now } else { now + HOUR };
            if before > 0 {
                let data = json!({"tries": before});
                event::note(
                    call,
                    Event {
                        action: "log.caught_up",
                        data,
                        ..Event::default()
                    },
                );
            }
        }
        Err(why) => {
            chain.state.failures = before.saturating_add(1);
            chain.state.next = now + (MINUTE << before.min(6)).min(HOUR);
            chain.state.last_error = Some(why.why);
            if before == 0 {
                let event = Event {
                    action: "log.failing",
                    result: "failed",
                    reason: Some(&why.code),
                    ..Event::default()
                };
                event::note(call, event);
            }
        }
    }
}

/// Keeps `token` as the one the sink asks for, under the name it gives, which it answers.
pub fn keep_token(call: &Call, token: &str) -> Result<String, Failure> {
    let Some(Place::Https { token_key, .. }) = of(call)?.map(|sink| sink.place) else {
        return Err(Failure::usage("your company's audit log asks for no token"));
    };
    crate::shared::keychain::asked(crate::shared::keychain::set(SERVICE, &token_key, token))?;
    Ok(token_key)
}

/// `mesa audit status`: the sink, when it last got something, and what waits.
pub fn status(call: &Call, config: &Value) -> Result<Value, Failure> {
    let mut data =
        json!({"sink": null, "managed": false, "lastSent": null, "pending": 0, "lastError": null});
    let sink = match of(call) {
        Ok(Some(sink)) => sink,
        Ok(None) => return Ok(data),
        // While the file is broken nobody knows where; nothing is sent.
        Err(broken) => {
            data["managed"] = json!(true);
            data["lastError"] = json!(broken.message);
            return Ok(data);
        }
    };
    data["sink"] = sink.place.seen();
    data["managed"] = json!(true);
    data["profiles"] = json!(sink.profiles);
    data["sends"] = json!(sink.ours);
    data["profileHere"] = json!(sink.has_profile(call));
    if !sink.ours {
        return Ok(data);
    }
    let waiting = Waiting::of(call, config, &sink);
    data["lastSent"] = json!(waiting.state.last_sent);
    data["lastError"] = json!(waiting.state.last_error);
    data["pending"] = json!(waiting.pending);
    data["scheduler"] = json!(crate::automations::scheduler::installed(call)?);
    Ok(data)
}

/// What has not been sent.
struct Waiting {
    state: State,
    pending: usize,
    /// When the oldest of it happened.
    oldest: Option<i64>,
}

impl Waiting {
    fn of(call: &Call, config: &Value, sink: &Sink) -> Waiting {
        let dir = dir(call);
        let known = Chain::written(&dir);
        let scope = Scope {
            projects: sink.projects.clone(),
            known: &known,
            fresh: false,
        };
        let entries = records::entries(call, config, &scope);
        Waiting {
            state: Chain::peek(&dir).unwrap_or_default(),
            pending: entries.len(),
            oldest: entries
                .first()
                .and_then(|e| crate::shared::schema::iso_ms(&e.at)),
        }
    }
}

/// What `mesa doctor` warns of: no profile here is one it is for, no scheduler, or records that have
/// waited more than a day.
pub fn warnings(call: &Call, managed: &Managed) -> Vec<String> {
    let Some(sink) = read(call, managed) else {
        return Vec::new();
    };
    if !sink.has_profile(call) {
        let names = sink.profiles.join(", ");
        return vec![format!(
            "the audit sink is for the profile {names}, and this Mac has none"
        )];
    }
    if !sink.ours {
        return Vec::new();
    }
    let mut said = Vec::new();
    if crate::automations::scheduler::installed(call).is_ok_and(|on| !on) {
        said.push(
            "audit.sink: nothing is sent until the scheduler is on: mesa automations install"
                .to_owned(),
        );
    }
    let Ok(config) = crate::profile::config::opened(call) else {
        return said;
    };
    let waiting = Waiting::of(call, &config, &sink);
    let sent = waiting
        .state
        .last_sent
        .as_deref()
        .and_then(crate::shared::schema::iso_ms);
    let since = waiting.oldest.max(sent);
    if since.is_some_and(|at| crate::shared::state::now_ms() - at > DAY) && waiting.pending > 0 {
        let why = waiting
            .state
            .last_error
            .map(|why| format!(": {why}"))
            .unwrap_or_default();
        said.push(format!(
            "audit.sink: {} records have waited more than a day{why}",
            waiting.pending
        ));
    }
    said
}
