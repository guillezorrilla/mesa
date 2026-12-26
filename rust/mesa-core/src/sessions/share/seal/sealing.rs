//! A session's bundle made and sealed for a file or a store, when its profile and projects let it be
//! shared, with what the person and the receipt are told of it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::bundle::{self, Made, Parts};
use super::{Key, SEALED_MAX};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::impact::report::counted;
use crate::receipts::write::Action;
use crate::sessions::share::audience::{self, Audience};
use crate::sessions::share::place::Place;
use crate::sessions::share::seal;

/// A bundle made and sealed, with what the person is told of it.
pub(in crate::sessions::share) struct Sealed {
    made: Made,
    pub bytes: Vec<u8>,
    /// Who can open it: `link` or `company`.
    audience: &'static str,
}

impl Sealed {
    fn turns(&self) -> &Value {
        &self.made.bundle["turns"]
    }

    fn files(&self) -> usize {
        bundle::files(&self.made.bundle)
    }

    /// `3 turns, 2 files, 1234 bytes`
    pub(in crate::sessions::share) fn counts(&self) -> String {
        let turns = self.turns().as_u64().unwrap_or_default();
        let (files, bytes) = (self.files(), self.bytes.len());
        format!(
            "{}, {}, {bytes} bytes sealed",
            counted(turns as usize, "turn"),
            counted(files, "file")
        )
    }

    /// What redaction did, and what was left out.
    pub(in crate::sessions::share) fn notes(&self) -> String {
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
    pub(in crate::sessions::share) fn data(&self) -> Value {
        let (added, removed) = bundle::lines(&self.made.bundle);
        let mut data = json!({"title": self.made.bundle["title"],
            "repository": self.made.bundle["repository"], "bytes": self.bytes.len(),
            "turns": self.turns(), "allTurns": self.made.all_turns,
            "steps": bundle::steps(&self.made.bundle), "files": self.files(),
            "added": added, "removed": removed, "replaced": self.made.replaced,
            "audience": self.audience});
        if let Some(warning) = &self.made.warning {
            data["withoutDiff"] = json!(warning);
        }
        data
    }
}

/// What the call's flags leave out.
pub(in crate::sessions::share) fn parts(call: &Call) -> Result<Parts, Failure> {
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
pub(in crate::sessions::share) fn switched_on(
    call: &Call,
    id: &str,
) -> Result<Option<String>, Failure> {
    crate::profile::managed::rules::on("sharing.enabled")?;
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

/// Session `id` without what `parts` leaves out, sealed with `key` for its `audience` and `place`, or
/// for a file.
pub(in crate::sessions::share) fn sealed(
    call: &Call,
    id: &str,
    (key, audience): (&Key, &Audience),
    parts: &Parts,
    place: Option<&Place>,
) -> Result<Sealed, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let made = bundle::make(call, id, parts)?;
    let plain = made.bundle.to_string();
    let bytes = audience.seal(key, plain.as_bytes()).map_err(refuse)?;
    // The store is asked only about a share that Mesa's own would not take.
    let most = match place.filter(|_| bytes.len() > SEALED_MAX) {
        Some(place) => place.most(),
        None => SEALED_MAX,
    };
    if bytes.len() > most || plain.len() > seal::UNPACKED_MAX {
        let message = format!(
            "this share is {} bytes sealed and {} unpacked, over the {most} and {} a share may have: leave the diff out with --no-diff, or older turns with --last <turns>",
            bytes.len(),
            plain.len(),
            seal::UNPACKED_MAX,
        );
        let details = json!({"reason": "too_large", "bytes": bytes.len(), "maxBytes": most,
            "allTurns": made.all_turns});
        return Err(refuse(Failure::usage(message).with(details)));
    }
    let audience = audience.name();
    Ok(Sealed {
        made,
        bytes,
        audience,
    })
}

/// Session `id`'s project, none for a General one.
pub(in crate::sessions::share) fn project(call: &Call, id: &str) -> Option<String> {
    let sessions = crate::profile::context::path_of(call, "sessions");
    let record = crate::sessions::record::store::get(Path::new(&sessions), id)?;
    let project = record.get("project")?.as_str()?;
    (project != crate::sessions::record::store::GENERAL_PROJECT).then(|| project.to_owned())
}

/// The Audit log's event of what was done to a share of `session`: its kind and counts, never its id,
/// link or key.
pub(in crate::sessions::share) fn tell(
    call: &Call,
    action: &'static str,
    session: &str,
    own: bool,
    share: &Value,
) {
    let mut data = json!({"store": if own { "own" } else { "mesa" },
        "audience": audience::name_of(share)});
    for key in ["turns", "files", "bytes", "expiresAt"] {
        if !share[key].is_null() {
            data[key] = share[key].clone();
        }
    }
    let project = project(call, session);
    let event = crate::audit::event::Event {
        action,
        target: Some(session),
        project: project.as_deref(),
        data,
        ..Default::default()
    };
    crate::audit::event::note(call, event);
}

/// The receipt of what `sealed` was made for: counts and where it went, never the key.
pub(in crate::sessions::share) fn receipt(
    call: &Call,
    id: &str,
    summary: String,
    sealed: &Sealed,
    to: Value,
) -> Action {
    Action {
        kind_type: "action",
        kind: "share",
        summary,
        project: project(call, id),
        session: Some(id.to_owned()),
        inputs: json!({"diff": !sealed.made.bundle["diff"].is_null(), "older": sealed.made.bundle["older"]}),
        outputs: json!({"to": to, "turns": sealed.turns(), "files": sealed.files(),
            "bytes": sealed.bytes.len(), "replaced": sealed.made.replaced,
            "audience": sealed.audience}),
        ..Action::default()
    }
}
