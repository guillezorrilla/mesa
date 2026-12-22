//! Where a profile keeps its Company library: `library/` with its state (`library.json`), the copy of
//! the repository, each version it used lately as a read-only folder, `current`, a link to the one in
//! use, and `skills/`, a link for each company Skill that is on.

use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cli::output::Failure;
use crate::library::check::Good;
use crate::library::content::File;
use crate::library::draft::Drafts;
use crate::library::repo::{APPROVED, ROLES};
use crate::library::way::Way;

/// A version by the host's merges has no mark; this names it in the Audit log.
pub const MERGED: &str = "version-";
/// How many versions stay on the disk, the one in use included.
const KEPT: usize = 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub url: String,
    /// The first version's commit id, which this Mac was given.
    pub start: String,
    pub name: String,
    /// How its changes are approved, as it was when this Mac joined.
    #[serde(default)]
    pub way: Way,
    /// Whether this person started it, and so hears when the host asks for no approval.
    #[serde(default)]
    pub started: bool,
    /// Whether the host asked for an approval at the last look; only whoever started it asks.
    #[serde(default)]
    pub asks_approval: Option<bool>,
    pub joined_at: String,
    pub version: Version,
    /// The good versions so far, and what was taken back.
    pub ledger: crate::library::ledger::Ledger,
    /// The company Skills this person switched off.
    #[serde(default)]
    pub off: Vec<String>,
    /// The number of the last change of roles this Mac took.
    #[serde(default)]
    pub roles: u32,
    /// The marks after the last good ones that were refused, each with why.
    #[serde(default)]
    pub refused: Vec<Refused>,
    /// The commits of the open proposals that were looked at for this person, each with the number of
    /// the change of roles it was looked at with.
    #[serde(default)]
    pub asked: Vec<String>,
    pub checked_at: String,
    /// Why the last look could not reach the repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Version {
    pub number: u32,
    pub commit: String,
    pub title: String,
    pub author: String,
    pub approver: Option<String>,
    /// Its pull request's page.
    #[serde(default)]
    pub url: Option<String>,
    /// The commit it came after, while the host has not said yet who approved it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub untold_since: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Refused {
    /// `version`, `roles`, or `merge` for the main branch where the host merges.
    pub kind: String,
    pub number: u32,
    pub why: String,
}

impl Refused {
    /// `why` may quote the repository.
    pub fn new(kind: &str, number: u32, why: &str) -> Refused {
        Refused {
            kind: kind.into(),
            number,
            why: crate::shared::untrusted::clean(why),
        }
    }

    /// Every refused version and change of roles.
    pub fn all(versions: Vec<(u32, String)>, roles: &[(u32, String)]) -> Vec<Refused> {
        let one = |kind: &str, (number, why): (u32, String)| Refused::new(kind, number, &why);
        let versions = versions.into_iter().map(|r| one("version", r));
        let roles = roles.iter().cloned().map(|r| one("roles", r));
        versions.chain(roles).collect()
    }

    /// The name of its mark.
    pub fn mark(&self) -> String {
        let kind = match &*self.kind {
            "roles" => ROLES,
            "merge" => MERGED,
            _ => APPROVED,
        };
        format!("{kind}{}", self.number)
    }

    /// "version 3: why", or "roles 2: why".
    pub fn words(&self) -> String {
        match &*self.kind {
            "merge" => format!("the newest version: {}", self.why),
            kind => format!("{kind} {}: {}", self.number, self.why),
        }
    }
}

impl From<&Good> for Version {
    fn from(good: &Good) -> Version {
        Version {
            number: good.number,
            commit: good.commit.clone(),
            title: good.title.clone(),
            author: good.author.clone(),
            approver: good.approver.clone(),
            url: good.url.clone(),
            untold_since: None,
        }
    }
}

pub struct Place {
    pub dir: PathBuf,
}

impl Place {
    /// The one of the profile `call` runs in.
    pub fn here(call: &crate::cli::dispatch::Call) -> Place {
        Place::of(&crate::profile::context::path_of(call, "root"))
    }

    pub fn of(profile_root: &str) -> Place {
        Place {
            dir: Path::new(profile_root).join("library"),
        }
    }

    /// A place beside this one, for what may still fail; whoever asks for it removes it.
    pub fn trial(&self) -> Place {
        let id = crate::shared::state::uuid().unwrap_or_default();
        Place {
            dir: self.dir.with_file_name(format!("library-{id}")),
        }
    }

    fn state(&self) -> PathBuf {
        self.dir.join("library.json")
    }

    pub fn repo(&self) -> PathBuf {
        self.dir.join("repo.git")
    }

    /// Where the links to the company Skills that are on are.
    pub fn skills(&self) -> PathBuf {
        self.dir.join("skills")
    }

    /// The library this profile joined, none when it joined none; a state that does not read is an
    /// error and not a profile without a library.
    pub fn joined(&self) -> Result<Option<State>, Failure> {
        let file = self.state();
        match std::fs::read(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(failed(&e, "open", &file)),
            Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| {
                let message = format!("{} does not read", file.display());
                Failure::new("invalid_config", message)
            }),
        }
    }

    pub fn require(&self) -> Result<State, Failure> {
        self.joined()?.ok_or_else(|| {
            Failure::new("not_found", "this profile has not joined a company library")
        })
    }

    pub fn save(&self, state: &State) -> Result<(), Failure> {
        let text = serde_json::to_string_pretty(state).unwrap_or_default();
        crate::shared::state::written(&self.state(), format!("{text}\n").as_bytes(), 0o600)
    }

    /// Why the library the company names could not be joined at the last look; joining clears it.
    pub fn waits(&self, why: &str) -> Result<(), Failure> {
        let why = crate::shared::untrusted::clean(why);
        std::fs::create_dir_all(&self.dir).map_err(|e| failed(&e, "mkdir", &self.dir))?;
        crate::shared::state::written(&self.dir.join("waiting"), why.as_bytes(), 0o600)
    }

    pub fn waiting(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.join("waiting")).ok()
    }

    /// `f` while no other process changes this library.
    pub fn alone<R>(&self, f: impl FnOnce() -> R) -> Result<R, Failure> {
        std::fs::create_dir_all(&self.dir).map_err(|e| failed(&e, "mkdir", &self.dir))?;
        crate::shared::locked::with_file_lock(&self.state(), f)
    }

    /// `good` written as a read-only folder and made the version in use.
    pub fn uses(&self, good: &Good) -> Result<(), Failure> {
        let name = folder(good.number, &good.commit);
        let (at, new) = (self.dir.join(&name), self.dir.join(format!("{name}.new")));
        for old in [&new, &at] {
            remove(old)?;
        }
        unpack(&new, &good.files)?;
        std::fs::rename(&new, &at).map_err(|e| failed(&e, "rename", &at))?;
        link(Path::new(&name), &self.dir.join("current"))?;
        self.tidy(&name)
    }

    /// The links to the Skills of the version in use, but the ones switched off; one of which this
    /// person uses their own copy leads there.
    pub fn link_skills(&self, state: &State) -> Result<(), Failure> {
        let drafts = Drafts::of(self, state);
        let dir = self.skills();
        std::fs::create_dir_all(&dir).map_err(|e| failed(&e, "mkdir", &dir))?;
        let mut own = drafts.all();
        own.retain(|d| d.used);
        let mut on = self.shared();
        on.extend(own.iter().map(|d| d.name.clone()));
        on.retain(|s| !state.off.contains(s));
        for name in names(&dir) {
            if !on.contains(&name) {
                let old = dir.join(&name);
                std::fs::remove_file(&old).map_err(|e| failed(&e, "unlink", &old))?;
            }
        }
        on.iter().try_for_each(|name| {
            let target = if own.iter().any(|d| d.name == *name) {
                drafts.in_use(name)
            } else {
                Path::new("../current/skills").join(name)
            };
            link(&target, &dir.join(name))
        })
    }

    /// The names of the Skills in the version in use.
    pub fn shared(&self) -> Vec<String> {
        names(&self.dir.join("current/skills"))
    }

    /// The same and the person's own new ones in use, by name: what the Skills tab lists.
    pub fn listed(&self, state: &State) -> Vec<String> {
        let own = Drafts::of(self, state).all().into_iter();
        let mut all = self.shared();
        all.extend(own.filter(|d| d.used).map(|d| d.name));
        all.sort();
        all.dedup();
        all
    }

    /// Every version folder but the newest few, `current` always kept.
    fn tidy(&self, current: &str) -> Result<(), Failure> {
        let mut old: Vec<(u32, String)> = names(&self.dir)
            .into_iter()
            .filter(|n| n != current)
            .filter_map(|n| Some((n.split_once('-')?.0.parse().ok()?, n)))
            .collect();
        old.sort();
        old.iter()
            .rev()
            .skip(KEPT - 1)
            .try_for_each(|(_, name)| remove(&self.dir.join(name)))
    }

    /// The library gone from this profile, its projects' links left to dangle until each one's next
    /// session clears them.
    pub fn leave(&self) -> Result<(), Failure> {
        // Alone, so a look that is running cannot write it back; and the state goes first: from then
        // on nothing reads the rest.
        self.alone(|| {
            // Joining again puts no copy of theirs into use unasked.
            if let Some(state) = self.joined()? {
                Drafts::of(self, &state).pause()?;
            }
            let state = self.state();
            std::fs::remove_file(&state).map_err(|e| failed(&e, "unlink", &state))?;
            remove(&self.dir)
        })?
    }
}

fn folder(number: u32, commit: &str) -> String {
    format!("{number}-{}", commit.get(..12).unwrap_or(commit))
}

fn failed(e: &std::io::Error, call: &str, path: &Path) -> Failure {
    Failure::internal(crate::shared::state::node_error(
        e,
        call,
        &path.display().to_string(),
    ))
}

pub(super) fn names(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

/// `link` made to point at `target` in one step, whatever it pointed at.
fn link(target: &Path, link: &Path) -> Result<(), Failure> {
    let next = link.with_extension("next");
    let _ = std::fs::remove_file(&next);
    symlink(target, &next).map_err(|e| failed(&e, "symlink", &next))?;
    std::fs::rename(&next, link).map_err(|e| failed(&e, "rename", link))
}

/// The files written under `dir`, a new folder, then all of it made read-only.
pub(super) fn unpack(dir: &Path, files: &[File]) -> Result<(), Failure> {
    use std::io::Write;
    for file in files {
        let at = dir.join(&file.path);
        let parent = at.parent().unwrap_or(dir);
        std::fs::create_dir_all(parent).map_err(|e| failed(&e, "mkdir", parent))?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(if file.executable { 0o555 } else { 0o444 })
            .open(&at)
            .and_then(|mut f| f.write_all(&file.bytes))
            .map_err(|e| failed(&e, "open", &at))?;
    }
    folders(dir, 0o555).map_err(|e| failed(&e, "chmod", dir))
}

/// The mode of `dir` and every folder in it set, no link followed.
fn folders(dir: &Path, mode: u32) -> std::io::Result<()> {
    let own = || std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode));
    if mode & 0o200 != 0 {
        own()?;
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            folders(&entry.path(), mode)?;
        }
    }
    own()
}

/// `dir` gone, its read-only folders too; one that is not there is no failure. Of a link in its place
/// only the link goes, so nothing is written through it after.
pub(crate) fn remove(dir: &Path) -> Result<(), Failure> {
    if dir.is_symlink() {
        return std::fs::remove_file(dir).map_err(|e| failed(&e, "unlink", dir));
    }
    if !dir.is_dir() {
        return Ok(());
    }
    folders(dir, 0o755)
        .and_then(|()| std::fs::remove_dir_all(dir))
        .map_err(|e| failed(&e, "rm", dir))
}
