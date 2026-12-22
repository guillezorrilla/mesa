//! `mesa share`: a session sealed, into a file or for a store (publish.rs), and a sealed share read
//! again.

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::bundle::{self, Made, Parts};
use super::link::{Address, At, Link};
use super::seal::{self, Key, SEALED_MAX};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::impact::report::counted;
use crate::receipts::write::{Action, record_or_warn, recorded};
use crate::shared::redact;

pub fn answer(call: &Call) -> ExitCode {
    let done = match call.name.as_str() {
        "share read" => read(call),
        "share show" => super::start::show(call),
        "share list" => super::publish::list(call),
        "share link" => super::publish::link(call),
        "share update" => super::publish::update(call),
        "share remove" => super::publish::remove(call),
        name if name.starts_with("share store ") => {
            super::own::answer(call).map_err(|failure| failure.answer(call.json))
        }
        _ => share(call),
    };
    done.unwrap_or_else(|code| code)
}

/// A bundle made and sealed, with what the person is told of it.
pub(super) struct Sealed {
    made: Made,
    pub bytes: Vec<u8>,
}

impl Sealed {
    fn turns(&self) -> &Value {
        &self.made.bundle["turns"]
    }

    fn files(&self) -> usize {
        bundle::files(&self.made.bundle)
    }

    /// `3 turns, 2 files, 1234 bytes`
    pub(super) fn counts(&self) -> String {
        let turns = self.turns().as_u64().unwrap_or_default();
        let (files, bytes) = (self.files(), self.bytes.len());
        format!(
            "{}, {}, {bytes} bytes sealed",
            counted(turns as usize, "turn"),
            counted(files, "file")
        )
    }

    /// What redaction did, and what was left out.
    pub(super) fn notes(&self) -> String {
        let keys = match self.made.replaced {
            0 => "no key was found in it".to_owned(),
            1 => "1 key in it was replaced by ***".to_owned(),
            n => format!("{n} keys in it were replaced by ***"),
        };
        let address = self.made.bundle["repository"].as_str();
        let named = address.map_or(String::new(), |a| {
            format!("\nIt names its repository, {a}, so that a reader's Mesa finds the project")
        });
        let warning = self.made.warning.as_ref();
        let warning = warning.map_or(String::new(), |w| format!("\nwarning: {w}"));
        format!("{keys}{named}{warning}")
    }

    /// The same for `--json`.
    pub(super) fn data(&self) -> Value {
        let (added, removed) = bundle::lines(&self.made.bundle);
        let mut data = json!({"title": self.made.bundle["title"],
            "repository": self.made.bundle["repository"], "bytes": self.bytes.len(),
            "turns": self.turns(), "allTurns": self.made.all_turns,
            "steps": bundle::steps(&self.made.bundle), "files": self.files(),
            "added": added, "removed": removed, "replaced": self.made.replaced});
        if let Some(warning) = &self.made.warning {
            data["withoutDiff"] = json!(warning);
        }
        data
    }
}

/// What the call's flags leave out.
pub(super) fn parts(call: &Call) -> Result<Parts, Failure> {
    let last = call.values.value("last").map(|n| {
        let turns = n.parse::<usize>().ok().filter(|n| *n > 0);
        let message = || format!("--last must be a number of turns from 1, not {n}");
        turns.ok_or_else(|| Failure::usage(message()))
    });
    Ok(Parts {
        diff: !call.values.given("no-diff"),
        last: last.transpose()?,
    })
}

/// Refuses to share a session when the profile or one of its projects says not to; else the project
/// that shares to the person's own store alone, if one does.
pub(super) fn switched_on(call: &Call, id: &str) -> Result<Option<String>, Failure> {
    let config = crate::profile::config::opened(call)?;
    if config["sharing"]["enabled"] == false {
        let message =
            "sharing is off in this profile: mesa config set sharing.enabled true turns it on";
        return Err(Failure::usage(message));
    }
    let sessions = crate::profile::context::path_of(call, "sessions");
    let record = crate::sessions::record::store::record(Path::new(&sessions), id)?;
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(Path::new(&registry))?;
    let additional = record.get("additional").and_then(Value::as_array);
    let additional = additional.into_iter().flatten().map(|a| &a["project"]);
    let mut pinned = None;
    for name in record.get("project").into_iter().chain(additional) {
        let Some(entry) = registry.iter().find(|e| e["name"] == *name) else {
            continue;
        };
        let file = Path::new(entry["path"].as_str().unwrap_or_default()).join("mesa.yaml");
        if !file.exists() {
            continue;
        }
        // One that does not read may say no.
        let sharing = &crate::projects::registry::load(&file, true)?["sharing"];
        let name = name.as_str().unwrap_or_default();
        if sharing["store"] == "own" {
            pinned = Some(name.to_owned());
        }
        if *sharing == false {
            let message = format!(
                "project {name} keeps its sessions unshared: its mesa.yaml says sharing: false"
            );
            return Err(Failure::usage(message));
        }
    }
    Ok(pinned)
}

/// Session `id` without what `parts` leaves out, sealed with `key`.
pub(super) fn sealed(call: &Call, id: &str, key: &Key, parts: &Parts) -> Result<Sealed, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let made = bundle::make(call, id, parts)?;
    let plain = made.bundle.to_string();
    let bytes = seal::seal(key, plain.as_bytes()).map_err(refuse)?;
    if bytes.len() > SEALED_MAX || plain.len() > seal::UNPACKED_MAX {
        let message = format!(
            "this share is {} bytes sealed and {} unpacked, over the {SEALED_MAX} and {} a share may have: leave the diff out with --no-diff, or older turns with --last <turns>",
            bytes.len(),
            plain.len(),
            seal::UNPACKED_MAX,
        );
        let details = json!({"reason": "too_large", "bytes": bytes.len(), "maxBytes": SEALED_MAX,
            "allTurns": made.all_turns});
        return Err(refuse(Failure::usage(message).with(details)));
    }
    Ok(Sealed { made, bytes })
}

/// Session `id`'s project, none for a General one.
pub(super) fn project(sessions: &Path, id: &str) -> Option<String> {
    let record = crate::sessions::record::store::get(sessions, id)?;
    let project = record.get("project")?.as_str()?;
    (project != crate::sessions::record::store::GENERAL_PROJECT).then(|| project.to_owned())
}

/// The receipt of what `sealed` was made for: counts and where it went, never the key.
pub(super) fn receipt(
    call: &Call,
    id: &str,
    summary: String,
    sealed: &Sealed,
    to: Value,
) -> Action {
    let sessions = crate::profile::context::path_of(call, "sessions");
    Action {
        kind_type: "action",
        kind: "share",
        summary,
        project: project(Path::new(&sessions), id),
        session: Some(id.to_owned()),
        inputs: json!({"diff": !sealed.made.bundle["diff"].is_null(), "older": sealed.made.bundle["older"]}),
        outputs: json!({"to": to, "turns": sealed.turns(), "files": sealed.files(),
            "bytes": sealed.bytes.len(), "replaced": sealed.made.replaced}),
        ..Action::default()
    }
}

fn share(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    crate::profile::context::person_only("mesa share").map_err(refuse)?;
    let id = call.arg("session");
    let pinned = switched_on(call, id).map_err(refuse)?;
    let Some(out) = call.values.value("out") else {
        return super::publish::share(call, pinned.as_deref());
    };
    if call.values.given("expires") || call.values.given("store") {
        let message = "--expires and --store are for a share by link, not a file";
        return Err(refuse(Failure::usage(message)));
    }
    let file = crate::shared::state::absolute(out).map_err(refuse)?;
    let key = Key::new().map_err(refuse)?;
    let sealed = sealed(call, id, &key, &parts(call).map_err(refuse)?)?;
    match crate::shared::state::create_atomic(Path::new(&file), &sealed.bytes, 0o600) {
        Some(true) => {}
        Some(false) => {
            let message = format!("{file} is there already: name a new file");
            return Err(refuse(Failure::usage(message)));
        }
        None => return Err(refuse(Failure::internal(format!("cannot write {file}")))),
    }
    let shown = redact::home(&file, &crate::profile::context::home());
    let summary = format!("Sealed a share of session {id} in {shown}");
    let action = receipt(call, id, summary, &sealed, json!(shown));
    let mut data = sealed.data();
    data["file"] = json!(file);
    data["key"] = json!(key.text());
    let text = format!(
        "sealed session {id} in {file}: {}\n{}\nkey: {}\nAnyone with the file and the key can read it.",
        sealed.counts(),
        sealed.notes(),
        key.text()
    );
    Ok(recorded(
        call.json,
        data,
        &text,
        record_or_warn(call, action),
    ))
}

/// `mesa share read`: a share opened, from a sealed file or by its link.
fn read(call: &Call) -> Result<ExitCode, ExitCode> {
    let bundle = opened(call).map_err(|failure| failure.answer(call.json))?;
    if call.values.given("summary") {
        let mut said = bundle::summary(&bundle);
        let here = super::reader::summary(call, &bundle);
        let here = here.map_err(|failure| failure.answer(call.json))?;
        for (key, value) in here.as_object().into_iter().flatten() {
            said[key] = value.clone();
        }
        let text = |k: &str| said[k].as_str().unwrap_or("unknown").to_owned();
        let files = bundle::files(&bundle);
        let line = format!(
            "{}\n{}, {}: {} turns, {files} files\n{}",
            text("title"),
            text("project"),
            text("agent"),
            said["turns"],
            match said["matches"][0].as_str() {
                Some(own) => format!(
                    "Its project here is {}",
                    crate::sessions::record::store::project_label(own)
                ),
                None => "This Mac does not have its project".to_owned(),
            }
        );
        return Ok(say_data(call.json, &said, &line));
    }
    let text = super::markdown::of(&bundle);
    Ok(say_data(call.json, &bundle, text.trim_end()))
}

fn opened(call: &Call) -> Result<Value, Failure> {
    let (from, key) = (call.arg("share"), call.values.value("key"));
    if from == "-" || from.contains("://") {
        if key.is_some() {
            return Err(Failure::usage(
                "a share link has its key in it: leave --key out",
            ));
        }
        return fetched(call, &given_link(from)?);
    }
    // The refusals never repeat what was given.
    let key = match key {
        None => {
            return Err(Failure::usage(
                "a sealed file opens with its key: --key <key>",
            ));
        }
        Some("-") => piped("the key")?,
        Some(key) => key.to_owned(),
    };
    let key = Key::parse(&key)
        .ok_or_else(|| Failure::usage("that is not a share's key: it has 43 characters"))?;
    let sealed = read_sealed(&crate::shared::state::absolute(from)?)?;
    bundle::read(&seal::open(&key, &sealed)?)
}

/// The share link `given` is, or stdin's for `-`, which keeps its key out of the process list.
pub(super) fn given_link(given: &str) -> Result<Link, Failure> {
    let given = match given {
        "-" => piped("the share link")?,
        link => link.to_owned(),
    };
    Link::parse(given.trim()).ok_or_else(|| {
        Failure::usage(
            "that is not a whole Mesa share link: one starts with https://mesa-hq.pages.dev/s/ or, from someone's own store, https://mesa-hq.pages.dev/b#",
        )
    })
}

/// The share `link` names, from Mesa's store, or from someone's bucket once a person agreed to its
/// host.
pub(super) fn fetched(call: &Call, link: &Link) -> Result<Value, Failure> {
    let sealed = match &link.at {
        At::Mesa(id) => super::store::fetch(&crate::sources::fetch::broker(), id)?,
        At::Bucket(address) => {
            host_agreed(call, address)?;
            super::bucket::fetch(address)?
        }
    };
    bundle::read(&seal::open(&link.key, &sealed)?)
}

/// A link into someone's own bucket names a host that whoever wrote it chose: nothing is asked there
/// before the person has seen it, at a terminal or as `--from-host`.
fn host_agreed(call: &Call, address: &Address) -> Result<(), Failure> {
    let host = &address.host;
    let says = format!("This share is not in Mesa's store but in someone's own, at {host}.");
    match call.values.value("from-host") {
        Some(given) if given == host => return Ok(()),
        None if !call.json && std::io::stdin().is_terminal() => {
            let question = format!("{says} Read it from there?");
            return match crate::decisions::guardrail_gate::confirm(&question) {
                true => Ok(()),
                false => Err(Failure::usage("not read")),
            };
        }
        _ => {}
    }
    let message = format!("{says} Pass --from-host {host} to read it from there");
    Err(Failure::usage(message).with(json!({"reason": "own_bucket", "host": host})))
}

fn piped(what: &str) -> Result<String, Failure> {
    let read = crate::cli::piped::read_stdin();
    let bytes = read.ok_or_else(|| Failure::usage(format!("pipe {what} in on stdin")))?;
    Ok(String::from_utf8_lossy(&bytes).trim().to_owned())
}

fn read_sealed(file: &str) -> Result<Vec<u8>, Failure> {
    use std::io::Read;
    let failed = |e: std::io::Error| {
        Failure::new(
            "not_found",
            crate::shared::state::node_error(&e, "open", file),
        )
    };
    let mut sealed = Vec::new();
    let read = std::fs::File::open(file).map_err(failed)?;
    // One byte over is enough to refuse it.
    let mut read = read.take(SEALED_MAX as u64 + 1);
    read.read_to_end(&mut sealed).map_err(failed)?;
    if sealed.len() > SEALED_MAX {
        return Err(Failure::usage(format!(
            "{file} is over the {SEALED_MAX} bytes a share may have"
        )));
    }
    Ok(sealed)
}
