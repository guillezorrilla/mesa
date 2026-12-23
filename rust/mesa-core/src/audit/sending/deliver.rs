//! A batch to where it goes: appended to the day's file in a folder, or posted over HTTPS. Each can be
//! given the same batch again after a cut and ends with every line there once.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use flate2::Compression;
use flate2::write::GzEncoder;

use crate::audit::sending::chain::{Batch, Chain};
use crate::audit::sending::forms::Form;
use crate::cli::output::Failure;

/// Why a batch did not arrive: a code for the log and a sentence for a person.
pub struct Missed {
    pub code: String,
    pub why: String,
}

pub fn missed(code: &str, why: impl Into<String>) -> Missed {
    Missed {
        code: code.to_owned(),
        why: why.into(),
    }
}

impl From<Failure> for Missed {
    fn from(failure: Failure) -> Missed {
        missed("not_kept", failure.message)
    }
}

pub fn file_name(day: &str) -> String {
    format!("audit-{day}.jsonl")
}

/// Appends `batch` to its day's file in `dir`. `chain` keeps the batch first, with the length the
/// file had, so that what a cut left of it is found and completed.
pub fn folder(chain: &Chain, batch: &mut Batch, dir: &Path) -> Result<(), Missed> {
    let file = dir.join(file_name(&batch.day));
    let refused = |e: std::io::Error| missed("not_written", format!("{}: {e}", file.display()));
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(&file)
        .map_err(refused)?;
    let length = out.metadata().map_err(refused)?.len();
    let mut there = 0;
    match batch.offset {
        Some(offset) if offset <= length => {
            let mut rest = Vec::new();
            out.seek(SeekFrom::Start(offset)).map_err(refused)?;
            (&mut out)
                .take(batch.text.len() as u64)
                .read_to_end(&mut rest)
                .map_err(refused)?;
            // Something else's words after the offset: the batch goes after them, whole.
            if batch.text.as_bytes().starts_with(&rest) {
                there = rest.len();
            }
        }
        _ => {
            batch.offset = Some(length);
            chain.keep(batch)?;
        }
    }
    let mut left = batch.text.as_bytes()[there..].to_vec();
    if there == 0 && length > 0 {
        let mut last = [0];
        out.seek(SeekFrom::Start(length - 1)).map_err(refused)?;
        out.read_exact(&mut last).map_err(refused)?;
        if last != *b"\n" {
            left.insert(0, b'\n');
        }
    }
    out.write_all(&left).map_err(refused)?;
    out.sync_data().map_err(refused)
}

/// Posts `batch` in `form` to `url` with `token`; only a 2xx is an arrival. The same batch again has
/// the same `Idempotency-Key`, for a server that took it and could not say so.
pub fn https(
    chain: &Chain,
    batch: &Batch,
    (form, url, token): (Form, &str, &str),
    kept: &Path,
) -> Result<(), Missed> {
    chain.keep(batch)?;
    let key = format!("{}-{}-{}", batch.log, batch.first, batch.last);
    post((form, url, token), &batch.text, (&batch.log, &key), kept)
}

/// Posts `text`, lines of `log`, under `key`; the body is a file in `kept` meanwhile.
pub fn post(
    (form, url, token): (Form, &str, &str),
    text: &str,
    (log, key): (&str, &str),
    kept: &Path,
) -> Result<(), Missed> {
    let mut body = form.body(text).into_bytes();
    if form.packed() {
        let mut packed = GzEncoder::new(Vec::new(), Compression::default());
        body = packed
            .write_all(&body)
            .and_then(|()| packed.finish())
            .map_err(|e| missed("not_kept", e.to_string()))?;
    }
    let file = kept.join("body");
    crate::shared::state::written(&file, &body, 0o600)?;
    let (header, token) = form.token(token);
    let mut headers = vec![
        (header, token.as_str()),
        ("content-type", form.content_type()),
        ("idempotency-key", key),
        // curl asks first with a body this long, and waits for a server that does not answer.
        ("expect", ""),
    ];
    if form.packed() {
        headers.push(("content-encoding", "gzip"));
    }
    if form == Form::Splunk {
        // A token that has acknowledgement on refuses a request without one.
        headers.push(("x-splunk-request-channel", log));
    }
    let answer = crate::shared::net::http::binary("POST", url, &headers, Some(&file), 1 << 20, 20);
    let _ = std::fs::remove_file(&file);
    match answer {
        Some(r) if (200..300).contains(&r.status) => Ok(()),
        Some(r) => Err(missed(
            &format!("http_{}", r.status),
            format!("the company's server answered {}", r.status),
        )),
        None => Err(missed("no_answer", "the company's server did not answer")),
    }
}
