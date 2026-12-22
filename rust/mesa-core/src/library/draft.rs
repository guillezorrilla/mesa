//! A person's own copy of a company Skill, on this Mac alone: changed here, used here when they say so, and
//! gone once the library has the same text. It is not in `library/`, which leaving a library removes.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cli::output::Failure;
use crate::library::content::File;
use crate::library::place::{self, Place, State};

const FILES: usize = 1_000;
const BYTES: u64 = 20 << 20;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub name: String,
    /// Whether this Mac uses it in place of the library's.
    pub used: bool,
    /// The number of the proposal it was sent as.
    pub sent: Option<u64>,
}

pub struct Drafts {
    /// The ones of one library, by its start: another one's Skill of the same name is not theirs.
    dir: PathBuf,
}

impl Drafts {
    pub fn of(place: &Place, state: &State) -> Drafts {
        let start = state.start.get(..12).unwrap_or(&state.start);
        let all = place.dir.with_file_name("library-drafts");
        Drafts {
            dir: all.join(start),
        }
    }

    /// The Skill's folder, which its person edits.
    pub fn text(&self, name: &str) -> PathBuf {
        self.dir.join(name).join("mine")
    }

    /// The library's text it was made from; there and empty for a new Skill.
    fn base(&self, name: &str) -> PathBuf {
        self.dir.join(name).join("base")
    }

    pub fn all(&self) -> Vec<Draft> {
        let names = place::names(&self.dir).into_iter();
        names.filter_map(|name| self.find(&name)).collect()
    }

    pub fn find(&self, name: &str) -> Option<Draft> {
        let text = std::fs::read(self.dir.join(name).join("draft.json")).ok()?;
        let draft: Draft = serde_json::from_slice(&text).ok()?;
        (draft.name == name).then_some(draft)
    }

    pub fn save(&self, draft: &Draft) -> Result<(), Failure> {
        let file = self.dir.join(&draft.name).join("draft.json");
        let text = serde_json::to_string(draft).unwrap_or_default();
        crate::shared::state::written(&file, text.as_bytes(), 0o600)
    }

    /// `mine` a draft made from `base`, in place of an older one.
    pub fn put(&self, draft: &Draft, base: &[File], mine: &[File]) -> Result<(), Failure> {
        let id = crate::shared::state::uuid().unwrap_or_default();
        let new = self.dir.join(format!(".new-{id}"));
        let written = write(&new.join("base"), base).and_then(|()| write(&new.join("mine"), mine));
        let placed = written.and_then(|()| {
            self.drop(&draft.name)?;
            std::fs::rename(&new, self.dir.join(&draft.name)).map_err(|e| unkept(&e))
        });
        if placed.is_err() {
            let _ = std::fs::remove_dir_all(&new);
        }
        placed.and_then(|()| self.save(draft))
    }

    pub fn drop(&self, name: &str) -> Result<(), Failure> {
        match std::fs::remove_dir_all(self.dir.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(unkept(&e)),
            _ => Ok(()),
        }
    }

    /// Whether the library's text changed since `name` was made from it.
    pub fn behind(&self, name: &str, shared: &[File]) -> Result<bool, Failure> {
        Ok(!same(&read(&self.base(name))?, shared))
    }

    /// Without the drafts whose text came into the library since: the version in `current` has it word
    /// for word. One just made has the same text too, and stays.
    pub fn settle(&self, current: &Path) {
        for draft in self.all() {
            let shared = read(&current.join("skills").join(&draft.name));
            let mine = read(&self.text(&draft.name));
            if let (Ok(shared), Ok(mine)) = (shared, mine)
                && self.behind(&draft.name, &shared).unwrap_or(false)
                && same(&shared, &mine)
            {
                // One that cannot go is only a draft without a difference.
                let _ = self.drop(&draft.name);
            }
        }
    }
}

fn unkept(e: &std::io::Error) -> Failure {
    Failure::internal(format!("your copy could not be kept: {e}"))
}

pub fn same(one: &[File], other: &[File]) -> bool {
    let has = |all: &[File], f: &File| {
        let mut all = all.iter();
        all.any(|g| (&g.path, g.executable, &g.bytes) == (&f.path, f.executable, &f.bytes))
    };
    one.len() == other.len() && one.iter().all(|f| has(other, f))
}

fn write(dir: &Path, files: &[File]) -> Result<(), Failure> {
    std::fs::create_dir_all(dir).map_err(|e| unkept(&e))?;
    for file in files {
        let at = dir.join(&file.path);
        let mode = if file.executable { 0o755 } else { 0o644 };
        at.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&at, &file.bytes))
            .and_then(|()| std::fs::set_permissions(&at, PermissionsExt::from_mode(mode)))
            .map_err(|e| unkept(&e))?;
    }
    Ok(())
}

/// Every file in the folder `dir`, by its path there; none when there is no such folder. A link is
/// refused, as it could bring any file of this Mac.
pub fn read(dir: &Path) -> Result<Vec<File>, Failure> {
    let mut found = Vec::new();
    let mut bytes = 0;
    let mut folders = vec![(dir.to_path_buf(), String::new())];
    let unread = |e: std::io::Error| Failure::internal(format!("{}: {e}", dir.display()));
    while let Some((folder, inside)) = folders.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && inside.is_empty() => break,
            entries => entries.map_err(unread)?,
        };
        for entry in entries {
            let entry = entry.map_err(unread)?;
            let name = entry.file_name();
            let odd = || Failure::usage(format!("{inside}{} is no plain file", name.display()));
            let path = format!("{inside}{}", name.to_str().ok_or_else(odd)?);
            let kind = entry.file_type().map_err(unread)?;
            if kind.is_dir() {
                folders.push((entry.path(), format!("{path}/")));
                continue;
            }
            // Finder's own, which nobody wrote.
            if name == ".DS_Store" {
                continue;
            }
            if !kind.is_file() {
                return Err(odd());
            }
            let about = entry.metadata().map_err(unread)?;
            bytes += about.len();
            if found.len() == FILES || bytes > BYTES {
                let message = format!("{} is larger than a Skill may be", dir.display());
                return Err(Failure::usage(message));
            }
            found.push(File {
                path,
                executable: about.permissions().mode() & 0o100 != 0,
                bytes: std::fs::read(entry.path()).map_err(unread)?,
            });
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}
