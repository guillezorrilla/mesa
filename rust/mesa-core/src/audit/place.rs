//! Where the company's records go: a folder, an address over HTTPS in one of its forms, or a bucket.
//! What each needs of the Keychain is under one service, for all profiles of the Mac.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::audit::chain::{Batch, Chain};
use crate::audit::deliver::{self, Missed, missed};
use crate::audit::forms::Form;
use crate::audit::line::sha256;
use crate::cli::output::Failure;
use crate::profile::managed::Managed;
use crate::sessions::share::{bucket, own};
use crate::shared::keychain::{answered, asked, get, set};

/// The Keychain service of the sink's token or key.
const SERVICE: &str = "mesa.audit";

pub enum Place {
    Folder(PathBuf),
    Https {
        form: Form,
        url: String,
        token_key: String,
    },
    /// An S3-compatible bucket, as `sharing.bucket` says one.
    Bucket(Value),
}

/// The place `audit.sink` names.
pub fn of(managed: &Managed) -> Option<Place> {
    let sink = managed.only("audit.sink");
    let text = |key: &str| sink[key].as_str().map(str::to_owned);
    if let Some(dir) = text("dir") {
        return Some(Place::Folder(dir.into()));
    }
    if let Some(url) = text("url") {
        let form = Form::of(sink["kind"].as_str())?;
        return Some(Place::Https {
            url: form.address(&url),
            form,
            token_key: text("tokenKey")?,
        });
    }
    bucket::shown(sink).map(|_| Place::Bucket(sink.clone()))
}

/// The name of a bucket's key: each bucket its own, so none gets another's.
fn bucket_key(bucket: &Value) -> String {
    let place = format!("{}/{}", bucket["endpoint"], bucket["bucket"]);
    format!("bucket-{}", &sha256(place.as_bytes())[..16])
}

impl Place {
    /// Its kind and where it is, without its token.
    pub fn seen(&self) -> Value {
        match self {
            Place::Folder(dir) => json!({"kind": "folder", "to": dir}),
            Place::Https { form, url, .. } => json!({"kind": form.kind(), "to": url}),
            Place::Bucket(value) => json!({"kind": value["kind"], "to": bucket::shown(value)}),
        }
    }

    /// Asks the person for what the place needs and keeps it; its name in the Keychain.
    pub fn keep_key(&self, token: impl Fn() -> Result<String, Failure>) -> Result<String, Failure> {
        let (name, secret) = match self {
            Place::Folder(_) => {
                return Err(Failure::usage("your company's audit log asks for no token"));
            }
            Place::Https { token_key, .. } => (token_key.clone(), token()?),
            Place::Bucket(value) => {
                let (access, secret) = own::given_key()?;
                (bucket_key(value), format!("{access}:{secret}"))
            }
        };
        asked(set(SERVICE, &name, &secret))?;
        Ok(name)
    }

    /// Whether it was tried against the real service.
    pub fn tested(&self) -> bool {
        matches!(self, Place::Folder(_))
    }

    /// The name of the token or key each Mac needs for it, and whether this one has it.
    pub fn key(&self) -> Result<Option<(String, bool)>, Failure> {
        let name = match self {
            Place::Folder(_) => return Ok(None),
            Place::Https { token_key, .. } => token_key.clone(),
            Place::Bucket(value) => bucket_key(value),
        };
        let there = asked(get(SERVICE, &name))?.is_some_and(|text| !text.trim().is_empty());
        Ok(Some((name, there)))
    }

    /// Puts `line`, the only one of `log`, there, for whoever sets the place up: `token` asks for what it
    /// needs, which is not kept. In a folder nothing stays.
    pub fn tried(
        &self,
        (log, line): (&str, &str),
        token: impl Fn() -> Result<String, Failure>,
        kept: &Path,
    ) -> Result<(), Failure> {
        let sent = match self {
            Place::Folder(to) => {
                if !to.is_dir() {
                    let why = format!("The folder {} is not there.", to.display());
                    return Err(Failure::usage(why));
                }
                let file = to.join(format!("mesa-test-{log}"));
                let made = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&file);
                made.and_then(|_| std::fs::remove_file(&file))
                    .map_err(|e| missed("not_written", format!("{}: {e}", to.display())))
            }
            Place::Https { form, url, .. } => {
                let token = token()?;
                deliver::post((*form, url, &token), line, (log, log), kept)
            }
            Place::Bucket(value) => {
                let key = own::given_key()?;
                let file = kept.join("body");
                crate::shared::state::written(&file, line.as_bytes(), 0o600)?;
                let name = format!("{}/{:010}.jsonl", log_name(log), 1);
                let sent = bucket::put(value, key, &name, &file);
                let _ = std::fs::remove_file(&file);
                sent.map_err(Missed::from)
            }
        };
        sent.map_err(|missed| Failure::usage(missed.why).with(json!({"reason": missed.code})))
    }

    /// `batch` there; `kept` is the log's folder on this Mac.
    pub fn deliver(&self, chain: &Chain, batch: &mut Batch, kept: &Path) -> Result<(), Missed> {
        match self {
            Place::Folder(to) => {
                // A share that is not mounted must not become a folder of that name on this Mac.
                if !to.is_dir() {
                    let why = format!("the folder {} is not there", to.display());
                    return Err(missed("no_folder", why));
                }
                let own = to.join(log_name(&batch.log));
                std::fs::create_dir_all(&own)
                    .map_err(|e| missed("not_written", format!("{}: {e}", own.display())))?;
                deliver::folder(chain, batch, &own)
            }
            Place::Https {
                form,
                url,
                token_key,
            } => {
                let token = secret(token_key)?;
                deliver::https(chain, batch, (*form, url, &token), kept)
            }
            Place::Bucket(value) => {
                let key = secret(&bucket_key(value))?;
                let key = key.split_once(':').unwrap_or((&key, ""));
                let key = (key.0.to_owned(), key.1.to_owned());
                // The same lines again get the same name, so a batch sent twice is there once.
                let name = format!("{}/{:010}.jsonl", log_name(&batch.log), batch.first);
                chain.keep(batch)?;
                let file = kept.join("body");
                crate::shared::state::written(&file, batch.text.as_bytes(), 0o600)?;
                let sent = bucket::put(value, key, &name, &file);
                let _ = std::fs::remove_file(&file);
                sent.map_err(|failure| {
                    let reason = failure.details.as_ref().and_then(|d| d["reason"].as_str());
                    missed(reason.unwrap_or("store_failed"), failure.message.clone())
                })
            }
        }
    }
}

fn secret(name: &str) -> Result<String, Missed> {
    let read = answered(get(SERVICE, name)).map_err(|why| missed("no_token", why))?;
    let read = read.map(|text| text.trim().to_owned());
    read.filter(|text| !text.is_empty()).ok_or_else(|| {
        let why = format!("the token {name} is not in this Mac's Keychain: mesa audit key");
        missed("no_token", why)
    })
}

/// A log's own name in a place many Macs share: the Mac's name and the start of the log's id.
fn log_name(log: &str) -> String {
    let safe = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let mac: String = crate::audit::who::mac()
        .chars()
        .take(64)
        .map(safe)
        .collect();
    format!("{mac}-{}", &log[..8.min(log.len())])
}
