//! One log's place on this Mac: its number, the hash of its last line, what it holds already, and the
//! batch on its way. A batch is made once, kept whole, then sent, then marked sent, so a run that
//! is cut off sends the same bytes again and never others in their place.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::audit::event;
use crate::audit::line::{Entry, Writer};
use crate::cli::output::Failure;
use crate::shared::hash::sha256;

/// The most lines and bytes of one batch.
const LINES: usize = 1000;
/// An older Splunk takes no body over a million bytes.
const BYTES: usize = 1 << 19;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    /// This log's own id; a new one starts at line 1.
    pub log: String,
    /// The last line written, 0 for none.
    pub seq: u64,
    /// The hash of the last line.
    pub hash: String,
    /// Where it goes and what of, as a hash: another place or choice is another log.
    pub place: String,
    /// The event that opens the log, until it arrived.
    #[serde(skip_serializing_if = "Option::is_none")]
    opening: Option<Value>,
    pub started: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_sent: Option<String>,
    /// Not before this time, in milliseconds.
    pub next: i64,
    pub failures: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

/// Lines on their way.
#[derive(Clone, Serialize, Deserialize)]
pub struct Batch {
    pub log: String,
    pub first: u64,
    pub last: u64,
    /// The hash of its last line.
    pub hash: String,
    ids: Vec<String>,
    /// The day it was made, which names its file.
    pub day: String,
    /// How long that file was then, once it is known.
    pub offset: Option<u64>,
    pub text: String,
}

pub struct Chain {
    dir: PathBuf,
    pub state: State,
    known: HashSet<[u8; 8]>,
}

fn fingerprint(id: &str) -> [u8; 8] {
    let mut out = [0; 8];
    out.copy_from_slice(&Sha256::digest(id.as_bytes())[..8]);
    out
}

fn unwritable(path: &Path) -> Failure {
    Failure::internal(format!("{}: could not be written", path.display()))
}

impl State {
    /// When something was last sent, in milliseconds.
    pub fn sent_ms(&self) -> Option<i64> {
        crate::shared::formats::schema::iso_ms(self.last_sent.as_deref()?)
    }
}

impl Chain {
    /// The log kept in `dir` for `place`. One for another place ends: a new log starts, and says
    /// which it follows. What was written there stays known.
    pub fn open(dir: PathBuf, place: &str) -> Result<Chain, Failure> {
        event::private_folder(&dir).ok_or_else(|| unwritable(&dir))?;
        let read = std::fs::read(dir.join("state.json")).ok();
        let before: Option<State> = read.as_deref().and_then(|b| serde_json::from_slice(b).ok());
        let seen = std::fs::read(dir.join("written")).ok();
        // A state without its list, or a list without its state, was not left so by Mesa.
        let lost = match &seen {
            Some(list) => before.is_none() && (read.is_some() || !list.is_empty()),
            None => read.is_some(),
        };
        let known = seen.filter(|_| !lost).unwrap_or_default();
        let mut chain = Chain {
            known: known.as_chunks::<8>().0.iter().copied().collect(),
            state: before.clone().unwrap_or_default(),
            dir,
        };
        let goes_on = before
            .as_ref()
            .is_some_and(|s| s.place == place && !s.log.is_empty());
        if goes_on && !lost {
            return Ok(chain);
        }
        let reason = match () {
            () if lost => "record_lost",
            () if before.is_some() => "place_changed",
            () => "new",
        };
        let ended = before.filter(|s| s.seq > 0);
        let data = ended.as_ref().map_or(
            json!({}),
            |s| json!({"log": s.log, "seq": s.seq, "hash": s.hash}),
        );
        chain.state = State {
            log: crate::shared::state::new_uuid()?,
            place: place.to_owned(),
            opening: event::own("log.started", Some(reason), json!({"before": data})),
            started: crate::shared::state::now_iso(),
            last_sent: ended.and_then(|s| s.last_sent),
            ..State::default()
        };
        let _ = std::fs::remove_file(chain.dir.join("batch.json"));
        let list = chain.dir.join("written");
        let bytes: Vec<u8> = chain.known.iter().flatten().copied().collect();
        crate::shared::state::write_atomic(&list, &bytes, 0o600)
            .ok_or_else(|| unwritable(&list))?;
        // Before any line: a run cut off in its first batch goes on with this log.
        chain.save()?;
        Ok(chain)
    }

    /// The state kept in `dir`, for one that only looks.
    pub fn peek(dir: &Path) -> Option<State> {
        serde_json::from_slice(&std::fs::read(dir.join("state.json")).ok()?).ok()
    }

    /// The ids written in `dir`, for one that only looks.
    pub fn written(dir: &Path) -> impl Fn(&str) -> bool {
        let bytes = std::fs::read(dir.join("written")).unwrap_or_default();
        let known: HashSet<[u8; 8]> = bytes.as_chunks::<8>().0.iter().copied().collect();
        move |id| known.contains(&fingerprint(id))
    }

    pub fn knows(&self, id: &str) -> bool {
        self.known.contains(&fingerprint(id))
    }

    pub fn save(&self) -> Result<(), Failure> {
        let file = self.dir.join("state.json");
        let text = serde_json::to_vec_pretty(&self.state).unwrap_or_default();
        crate::shared::state::written(&file, &text, 0o600)
    }

    /// The batch a run before this one made and did not finish.
    pub fn unfinished(&self) -> Option<Batch> {
        let batch: Batch =
            serde_json::from_slice(&std::fs::read(self.dir.join("batch.json")).ok()?).ok()?;
        (batch.log == self.state.log && batch.first == self.state.seq + 1).then_some(batch)
    }

    pub fn keep(&self, batch: &Batch) -> Result<(), Failure> {
        let file = self.dir.join("batch.json");
        let bytes = serde_json::to_vec(batch).unwrap_or_default();
        crate::shared::state::written(&file, &bytes, 0o600)
    }

    /// The next lines, made of the first of `entries`, which it takes from them; none when there is
    /// nothing to say.
    pub fn batch(&mut self, writer: &Writer, entries: &mut Vec<Entry>) -> Option<Batch> {
        let (mut seq, mut hash) = (self.state.seq, self.state.hash.clone());
        let (mut text, mut ids) = (String::new(), Vec::new());
        let mut taken = 0;
        let opening = self.state.opening.as_ref().and_then(event::entry);
        for entry in opening.iter().chain(entries.iter()) {
            if ids.len() == LINES || text.len() > BYTES {
                break;
            }
            let line = writer.line(entry, &self.state.log, seq + 1, &hash);
            seq += 1;
            hash = sha256(line.as_bytes());
            text.push_str(&line);
            text.push('\n');
            ids.push(entry.id.clone());
            taken += 1;
        }
        entries.drain(..taken - usize::from(opening.is_some() && taken > 0));
        (!ids.is_empty()).then(|| Batch {
            log: self.state.log.clone(),
            first: self.state.seq + 1,
            last: seq,
            hash,
            ids,
            day: crate::shared::state::now_iso()[..10].to_owned(),
            offset: None,
            text,
        })
    }

    /// `batch` arrived: its lines are known, the next follows them.
    pub fn done(&mut self, batch: &Batch) -> Result<(), Failure> {
        let list = self.dir.join("written");
        let new: Vec<u8> = batch.ids.iter().flat_map(|id| fingerprint(id)).collect();
        // First the list: cut off here, the batch is sent again, not lost.
        std::fs::OpenOptions::new()
            .append(true)
            .open(&list)
            .and_then(|mut out| out.write_all(&new))
            .map_err(|_| unwritable(&list))?;
        self.known
            .extend(batch.ids.iter().map(|id| fingerprint(id)));
        self.state.opening = None;
        self.state.seq = batch.last;
        self.state.hash.clone_from(&batch.hash);
        self.state.last_sent = Some(crate::shared::state::now_iso());
        self.save()?;
        let _ = std::fs::remove_file(self.dir.join("batch.json"));
        Ok(())
    }

    /// Where the log is, as `<log>:<last line>`.
    pub fn cursor(&self) -> Value {
        json!(format!("{}:{}", self.state.log, self.state.seq))
    }
}
