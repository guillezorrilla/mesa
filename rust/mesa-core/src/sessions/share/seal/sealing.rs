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
    pub expected: String,
    pub bytes: Vec<u8>,
    /// Who can open it: `link` or `company`.
    audience: &'static str,
}

impl Sealed {
    fn crew(&self) -> &[Value] {
        self.made.bundle["crew"]
            .as_array()
            .map_or(&[], Vec::as_slice)
    }

    fn sessions(&self) -> impl Iterator<Item = &Value> {
        std::iter::once(&self.made.bundle).chain(self.crew())
    }

    fn turns(&self) -> u64 {
        self.sessions()
            .map(|s| s["turns"].as_u64().unwrap_or_default())
            .sum()
    }

    fn files(&self) -> usize {
        self.sessions().map(bundle::files).sum()
    }

    /// `3 turns, 2 files, 1234 bytes`
    pub(in crate::sessions::share) fn counts(&self) -> String {
        let turns = self.turns();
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
        let mut notes = format!("{keys}{named}{warning}");
        for child in self.crew() {
            let name = |k: &str| {
                child[k]
                    .as_str()
                    .and_then(|t| crate::shared::text::untrusted::short(t, 200))
                    .unwrap_or_default()
            };
            let title = name("title");
            let project = name("project");
            let repository = name("repository");
            let turns = child["turns"].as_u64().unwrap_or_default();
            let talk = if turns == 0 {
                "no transcript".to_owned()
            } else {
                counted(turns as usize, "turn")
            };
            let report = if child["report"].is_object() {
                ", latest report"
            } else {
                ""
            };
            notes.push_str(&format!(
                "\nCrew: {title} ({project}), {talk}{report} {repository}"
            ));
        }
        notes
    }

    /// The same for `--json`.
    pub(in crate::sessions::share) fn data(&self) -> Value {
        let (added, removed) = self
            .sessions()
            .map(bundle::lines)
            .fold((0, 0), |(a, r), (next, cut)| (a + next, r + cut));
        let mut data = json!({"title": self.made.bundle["title"],
            "repository": self.made.bundle["repository"], "bytes": self.bytes.len(),
            "turns": self.turns(), "allTurns": self.made.all_turns,
            "steps": self.sessions().map(bundle::steps).sum::<usize>(), "files": self.files(),
            "added": added, "removed": removed, "replaced": self.made.replaced,
            "audience": self.audience});
        if !self.crew().is_empty() {
            data["crewCount"] = json!(self.crew().len());
            data["maxTurns"] = json!(self.made.max_turns);
            data["crew"] = self.crew().iter().map(|s|json!({
                "title":s["title"],"project":s["project"],"repository":s["repository"],"turns":s["turns"],"parent":s["parent"], "hasReport":s["report"].is_object()
            })).collect();
        }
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

/// Session `id` without what `parts` leaves out, sealed with `key` for its `audience` and `place`, or
/// for a file.
pub(in crate::sessions::share) fn sealed(
    call: &Call,
    scope: &super::scope::Scope,
    (key, audience): (&Key, &Audience),
    parts: &Parts,
    place: Option<&Place>,
) -> Result<Sealed, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let made = super::crew::make(call, scope, parts)?;
    // A worker can receive private context while another transcript is being collected.
    scope.check_privacy(call).map_err(refuse)?;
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
            "allTurns": made.all_turns, "maxTurns": made.max_turns});
        return Err(refuse(Failure::usage(message).with(details)));
    }
    let audience = audience.name();
    Ok(Sealed {
        made,
        expected: scope.expected.clone(),
        bytes,
        audience,
    })
}

/// Session `id`'s project, none for a General one.
pub(in crate::sessions::share) fn project(call: &Call, id: &str) -> Option<String> {
    if id.is_empty() {
        return None;
    }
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
    for key in ["turns", "files", "bytes", "expiresAt", "crewCount"] {
        if !share[key].is_null() {
            data[key] = share[key].clone();
        }
    }
    let project = project(call, session);
    let event = crate::audit::event::Event {
        action,
        target: (!session.is_empty()).then_some(session),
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
        inputs: json!({"diff": sealed.sessions().any(|s| !s["diff"].is_null()), "older": sealed.sessions().any(|s|s["older"] == true)}),
        outputs: json!({"to": to, "crewCount": sealed.crew().len(), "turns": sealed.turns(), "files": sealed.files(),
            "bytes": sealed.bytes.len(), "replaced": sealed.made.replaced,
            "audience": sealed.audience}),
        ..Action::default()
    }
}
