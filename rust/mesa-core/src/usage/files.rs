//! The files of the usage ledger (ADR-0052): the rows of each month in `usage/<year>-<month>.json`
//! and the stamps of what was read in `usage/stamps.json`, so a refresh writes only the months it has
//! something new for. `usage.json`, the one file of the versions before, is taken in whenever it is
//! there: an older Mesa beside this one goes on writing it. Each step leaves files that read as the
//! whole ledger, so one that was cut off is finished by the next write.

use std::collections::{BTreeSet, HashSet};
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use super::ledger::{Ledger, Row, hook_of, merge, source_of, without};

// Earlier Mesa releases reject a whole ledger containing an unfamiliar source.
const ANTIGRAVITY: &str = ".antigravity";
const STAMPS: &str = "stamps.json";
/// The sessions a removal is taking out, there only while it runs.
const REMOVING: &str = "removing.json";

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stamps {
    sources: Map<String, Value>,
    hooks: Map<String, Value>,
}

/// What a read found on the disk beside the ledger.
#[derive(Debug, Default)]
pub struct Seen {
    /// Each file with its size and time: another process wrote since when one differs.
    pub(super) files: Vec<(PathBuf, u64, SystemTime)>,
    /// The months whose files do not hold what the ledger has.
    pub(super) stale: BTreeSet<String>,
    pub(super) removing: BTreeSet<String>,
    /// Whether `usage.json` is there to take in.
    before: bool,
}

impl Seen {
    /// Whether an earlier write was cut off, or an older Mesa wrote.
    pub(super) fn unfinished(&self) -> bool {
        self.before || !self.stale.is_empty() || !self.removing.is_empty()
    }
}

/// The folder of the months, for the ledger that was `file`.
pub(crate) fn folder(file: &Path) -> PathBuf {
    file.with_extension("")
}

/// What to name when the ledger does not read: `usage.json` while there is one.
pub(crate) fn place(file: &Path) -> PathBuf {
    match file.exists() {
        true => file.to_owned(),
        false => folder(file),
    }
}

/// The month `row` is kept under; its time was checked (`Row::valid`).
pub(super) fn month(row: &Row) -> &str {
    row.at.get(..7).unwrap_or_default()
}

/// The month files there are, oldest first, each with its month.
pub(super) fn months(file: &Path) -> Vec<(String, PathBuf)> {
    let entries = std::fs::read_dir(folder(file)).into_iter().flatten();
    let mut months: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let month = name.strip_suffix(".json")?;
            let month = month.strip_suffix(ANTIGRAVITY).unwrap_or(month);
            let (year, number) = month.split_once('-')?;
            let digits = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
            (digits(year, 4) && digits(number, 2)).then(|| (month.to_owned(), entry.path()))
        })
        .collect();
    months.sort();
    months
}

pub(super) fn seen(file: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let own = [STAMPS, REMOVING].map(|name| folder(file).join(name));
    let months = months(file).into_iter().map(|(_, path)| path);
    let all = [file.to_owned()].into_iter().chain(own).chain(months);
    all.filter_map(|path| {
        let meta = std::fs::metadata(&path).ok()?;
        Some((path, meta.len(), meta.modified().ok()?))
    })
    .collect()
}

/// What `path` holds: `Some(None)` when it is not there, `None` when it does not read.
fn json<T: DeserializeOwned>(path: &Path) -> Option<Option<T>> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).ok().map(Some),
        Err(e) => (e.kind() == ErrorKind::NotFound).then_some(None),
    }
}

/// The ledger in `usage.json` itself.
fn before(file: &Path) -> Option<Option<Ledger>> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(e) => return (e.kind() == ErrorKind::NotFound).then_some(None),
    };
    // The first ledgers were the rows alone.
    let ledger = if bytes.trim_ascii_start().starts_with(b"[") {
        Ledger {
            rows: serde_json::from_slice(&bytes).ok()?,
            ..Ledger::default()
        }
    } else {
        serde_json::from_slice(&bytes).ok()?
    };
    valid(&ledger).then_some(Some(ledger))
}

fn valid(ledger: &Ledger) -> bool {
    ledger.rows.iter().all(Row::valid)
        && ledger.sources.values().all(|s| source_of(s).is_some())
        && ledger.hooks.values().all(|h| hook_of(h).is_some())
}

/// The sessions a removal that was cut off was taking out.
pub(super) fn removing(file: &Path) -> Option<BTreeSet<String>> {
    Some(json(&folder(file).join(REMOVING))?.unwrap_or_default())
}

/// The whole ledger that was `file`, empty when there is none; `None` for one that does not read.
/// It takes no lock, so it reads in the order that misses nothing: `usage.json` goes only once the
/// months have it, and the stamps are written after the rows they speak of.
pub fn read(file: &Path) -> Option<(Ledger, Seen)> {
    let files = seen(file);
    let old = before(file)?;
    let removing = removing(file)?;
    let stamps: Stamps = json(&folder(file).join(STAMPS))?.unwrap_or_default();
    let mut ledger = Ledger {
        rows: Vec::new(),
        sources: stamps.sources,
        hooks: stamps.hooks,
    };
    let mut stale = BTreeSet::new();
    let mut prior = None;
    for (name, path) in months(file) {
        let rows: Vec<Row> = json(&path)?.unwrap_or_default();
        for row in rows.iter().filter(|row| month(row) != name) {
            stale.extend([name.clone(), month(row).to_owned()]);
        }
        let start = ledger.rows.len();
        ledger.rows.extend(rows);
        if let Some((previous, from)) = prior
            && previous == name
        {
            super::ledger::sort(&mut ledger.rows[from..]);
        }
        prior = Some((name, start));
    }
    if !valid(&ledger) {
        return None;
    }
    // A row that went to another month is in both until the second is written.
    let mut ids = HashSet::with_capacity(ledger.rows.len());
    let rows = ledger.rows.iter().enumerate();
    let twice: Vec<usize> = rows
        .filter(|(_, row)| !ids.insert(row.id.as_str()))
        .map(|(i, _)| i)
        .collect();
    for i in twice.into_iter().rev() {
        stale.insert(month(&ledger.rows.remove(i)).to_owned());
    }
    let is_old = old.is_some();
    if let Some(old) = old {
        ledger = merge(ledger, old.rows, old.sources, &old.hooks, &mut stale)?;
    }
    if !removing.is_empty() {
        without(&mut ledger, &|id| removing.contains(id), &mut stale);
    }
    let seen = Seen {
        files,
        stale,
        removing,
        before: is_old,
    };
    Some((ledger, seen))
}

fn write(path: &Path, value: &impl Serialize) -> Option<()> {
    let mut text = serde_json::to_vec(value).ok()?;
    text.push(b'\n');
    crate::shared::state::write_atomic(path, &text, 0o600)
}

fn gone(path: &Path) -> Option<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => None,
        _ => Some(()),
    }
}

/// The files of `months` with their part of `rows`; the folder is there.
fn save_months(file: &Path, rows: &[Row], months: &BTreeSet<String>) -> Option<()> {
    for name in months {
        let (agy, other): (Vec<_>, Vec<_>) = rows
            .iter()
            .filter(|r| month(r) == name)
            .partition(|r| r.source == "antigravity-transcript");
        for (suffix, rows) in [(ANTIGRAVITY, agy), ("", other)] {
            let path = folder(file).join(format!("{name}{suffix}.json"));
            match rows.is_empty() {
                true => gone(&path)?,
                false => write(&path, &rows)?,
            }
        }
    }
    Some(())
}

/// `moved` are rows of `next` as they were in another month: the months they are in now are written
/// before one of them leaves its own, so each is always in a file.
pub(super) fn save_moved(file: &Path, next: &mut Ledger, moved: Vec<Row>) -> Option<()> {
    let ids: HashSet<&str> = moved.iter().map(|row| row.id.as_str()).collect();
    let now = next.rows.iter().filter(|row| ids.contains(row.id.as_str()));
    let months: BTreeSet<String> = now.map(|row| month(row).to_owned()).collect();
    let count = next.rows.len();
    next.rows.extend(moved);
    save_months(file, &next.rows, &months)?;
    next.rows.truncate(count);
    Some(())
}

/// `ledger`'s `months` and its stamps written, under the lock of `file`. `removing` names the
/// sessions it no longer has, so that they are gone as a whole from the first step on.
pub(super) fn save(
    file: &Path,
    ledger: &Ledger,
    months: &BTreeSet<String>,
    removing: &BTreeSet<String>,
) -> Option<()> {
    let folder = folder(file);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)
        .ok()?;
    if !removing.is_empty() {
        write(&folder.join(REMOVING), removing)?;
    }
    save_months(file, &ledger.rows, months)?;
    #[derive(Serialize)]
    struct Shown<'a> {
        sources: &'a Map<String, Value>,
        hooks: &'a Map<String, Value>,
    }
    let stamps = Shown {
        sources: &ledger.sources,
        hooks: &ledger.hooks,
    };
    write(&folder.join(STAMPS), &stamps)?;
    // On the disk before what they were taken from goes.
    std::fs::File::open(&folder).ok()?.sync_all().ok()?;
    gone(file)?;
    gone(&folder.join(REMOVING))
}

#[cfg(test)]
mod tests;
