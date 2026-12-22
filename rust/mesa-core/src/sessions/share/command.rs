//! `mesa share`: a session sealed into a file, and a sealed share read again.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::bundle::{self, Made, Parts};
use super::seal::{self, Key, SEALED_MAX};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::receipts::write::{Action, record_or_warn, recorded};
use crate::shared::redact;

pub fn answer(call: &Call) -> ExitCode {
    let done = match call.name.as_str() {
        "share read" => read(call),
        _ => share(call),
    };
    done.unwrap_or_else(|code| code)
}

/// A bundle made and sealed, with what the person is told of it.
struct Sealed {
    made: Made,
    bytes: Vec<u8>,
}

impl Sealed {
    fn turns(&self) -> &Value {
        &self.made.bundle["turns"]
    }

    fn files(&self) -> usize {
        bundle::files(&self.made.bundle)
    }

    /// `3 turns, 2 files, 1234 bytes`
    fn counts(&self) -> String {
        let turns = self.turns().as_u64().unwrap_or_default();
        let (files, bytes) = (self.files(), self.bytes.len());
        let s = |n: u64| if n == 1 { "" } else { "s" };
        format!(
            "{turns} turn{}, {files} file{}, {bytes} bytes sealed",
            s(turns),
            s(files as u64)
        )
    }

    /// What redaction did, and what was left out.
    fn notes(&self) -> String {
        let keys = match self.made.replaced {
            0 => "no key was found in it".to_owned(),
            1 => "1 key in it was replaced by ***".to_owned(),
            n => format!("{n} keys in it were replaced by ***"),
        };
        let warning = self.made.warning.as_ref();
        warning.map_or(keys.clone(), |w| format!("{keys}\nwarning: {w}"))
    }
}

/// Session `id` as the call's flags ask for it, sealed with `key`.
fn sealed(call: &Call, id: &str, key: &Key) -> Result<Sealed, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let last = match call.values.value("last") {
        None => None,
        Some(n) => match n.parse::<usize>() {
            Ok(n) if n > 0 => Some(n),
            _ => {
                let message = format!("--last must be a number of turns from 1, not {n}");
                return Err(refuse(Failure::usage(message)));
            }
        },
    };
    let parts = Parts {
        diff: !call.values.given("no-diff"),
        last,
    };
    let made = bundle::make(call, id, &parts)?;
    let plain = made.bundle.to_string();
    let bytes = seal::seal(key, plain.as_bytes()).map_err(refuse)?;
    if bytes.len() > SEALED_MAX || plain.len() > seal::UNPACKED_MAX {
        let message = format!(
            "this share is {} bytes sealed and {} unpacked, over the {SEALED_MAX} and {} a share may have: leave the diff out with --no-diff, or older turns with --last <turns>",
            bytes.len(),
            plain.len(),
            seal::UNPACKED_MAX,
        );
        let details = json!({"bytes": bytes.len(), "maxBytes": SEALED_MAX});
        return Err(refuse(Failure::usage(message).with(details)));
    }
    Ok(Sealed { made, bytes })
}

/// The receipt of what `sealed` was made for: counts and where it went, never the key.
fn receipt(call: &Call, id: &str, summary: String, sealed: &Sealed, to: Value) -> Action {
    let sessions = crate::profile::context::path_of(call, "sessions");
    let record = crate::sessions::record::store::get(Path::new(&sessions), id).unwrap_or_default();
    let project = record.get("project").and_then(Value::as_str);
    Action {
        kind_type: "action",
        kind: "share",
        summary,
        project: project
            .filter(|p| *p != crate::sessions::record::store::GENERAL_PROJECT)
            .map(str::to_owned),
        session: Some(id.to_owned()),
        inputs: json!({"diff": !sealed.made.bundle["diff"].is_null(), "older": sealed.made.bundle["older"]}),
        outputs: json!({"to": to, "turns": sealed.turns(), "files": sealed.files(),
            "bytes": sealed.bytes.len(), "replaced": sealed.made.replaced}),
        ..Action::default()
    }
}

fn share(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let id = call.arg("session");
    let Some(out) = call.values.value("out") else {
        return Err(refuse(Failure::usage(
            "say where the sealed share goes: --out <file>",
        )));
    };
    let file = crate::shared::state::absolute(out).map_err(refuse)?;
    let key = Key::new().map_err(refuse)?;
    let sealed = sealed(call, id, &key)?;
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
    let mut data = json!({"file": file, "key": key.text(), "bytes": sealed.bytes.len(),
        "turns": sealed.turns(), "files": sealed.files(), "replaced": sealed.made.replaced});
    if let Some(warning) = &sealed.made.warning {
        data["withoutDiff"] = json!(warning);
    }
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

/// `mesa share read`: a sealed file opened with its key.
fn read(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let bundle = opened(call).map_err(refuse)?;
    Ok(say_data(
        call.json,
        &bundle,
        super::markdown::of(&bundle).trim_end(),
    ))
}

fn opened(call: &Call) -> Result<Value, Failure> {
    let file = crate::shared::state::absolute(call.arg("file"))?;
    let key = given_key(call)?;
    let sealed = read_sealed(&file)?;
    bundle::read(&seal::open(&key, &sealed)?)
}

/// `--key`, or stdin's for `-`, which keeps it out of the process list.
fn given_key(call: &Call) -> Result<Key, Failure> {
    let given = match call.flag("key") {
        "-" => piped("the key")?,
        key => key.to_owned(),
    };
    // The refusal never repeats what was given.
    Key::parse(&given)
        .ok_or_else(|| Failure::usage("that is not a share's key: it has 43 characters"))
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
