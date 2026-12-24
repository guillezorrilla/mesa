//! What of a project's folder goes to a machine: all that git does not ignore, with its history
//! (git_dir.rs), as it is now. What can be made again stays, a file that looks like keys is asked about,
//! and a link that leads out of the folder is not followed.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use crate::cli::output::Failure;
use crate::profile::moves::item::{Item, Shelf};
use crate::profile::moves::machine::paths::Map;
use crate::profile::moves::machine::{git_dir, keys};
use crate::profile::moves::shelves::home;

/// Folders that a project's own tools make again, left out where no git says what to ignore.
const MADE: [&str; 11] = [
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    "target",
    "dist",
    "build",
    ".next",
    ".turbo",
    ".gradle",
    "Pods",
];
/// How deep a folder that git ignores is looked through for files with keys.
/// shortcut: one that is deeper is not offered, look further if people keep them there.
const DEEP: usize = 3;

#[derive(Default)]
pub(in crate::profile::moves::machine) struct Taken {
    pub items: Vec<Item>,
    /// The files that look like keys, by their path in the folder, each with why.
    pub asks: Vec<(String, Item, String)>,
    /// What is left out, by its path in the folder, and why.
    pub stays: Vec<(String, String)>,
    /// What goes though it may hold a key, with the kind.
    pub found: Vec<(String, String)>,
    /// The files that go and are too large to look for keys in.
    pub large: Vec<String>,
    /// The hosts its git remotes are on.
    pub hosts: BTreeSet<String>,
}

/// A folder of this Mac and where it goes under the machine's home folder.
pub(in crate::profile::moves::machine) struct Root<'a> {
    pub path: &'a Path,
    pub to: &'a str,
    pub map: &'a Map,
}

/// The item of the file at `path`, to arrive at `to` as it is; none when it is gone.
pub(in crate::profile::moves::machine) fn item(
    path: &Path,
    to: String,
) -> Result<Option<Item>, Failure> {
    let print = home::print(path)?;
    Ok(print.map(|print| Item {
        shelf: Shelf::Home(to),
        was: print.clone(),
        becomes: print,
        next: None,
        source: Some(path.to_owned()),
    }))
}

/// Whether the link at `rel` in `top` stays inside; the text it has on the machine.
fn link(root: &Root, rel: &str) -> Option<String> {
    let target = std::fs::read_link(root.path.join(rel)).ok()?;
    let text = target.to_str()?;
    if target.is_absolute() {
        let inside = target.starts_with(root.path)
            && !target.components().any(|c| c == Component::ParentDir);
        return inside.then(|| root.map.path(text)).flatten();
    }
    let mut depth = Path::new(rel).components().count() - 1;
    for part in target.components() {
        match part {
            Component::ParentDir => depth = depth.checked_sub(1)?,
            Component::Normal(_) => depth += 1,
            _ => {}
        }
    }
    Some(text.to_owned())
}

impl Taken {
    /// Adds the link at `rel`, or says that it stays.
    pub fn link(&mut self, root: &Root, rel: &str) -> Result<(), Failure> {
        let Some(text) = link(root, rel) else {
            let why = "it is a link that leads out of the folder".to_owned();
            self.stays.push((rel.to_owned(), why));
            return Ok(());
        };
        if let Some(mut item) = item(&root.path.join(rel), format!("{}/{rel}", root.to))? {
            item.becomes = format!("{}{text}", home::LINK);
            self.items.push(item);
        }
        Ok(())
    }

    /// Adds the file or link at `rel`, or asks about one that may hold keys. `tracked` is the repository
    /// that has it and its name there: one that was committed as it is goes with the history anyway.
    fn file(
        &mut self,
        root: &Root,
        rel: &str,
        tracked: Option<(&str, &str)>,
    ) -> Result<(), Failure> {
        let path = root.path.join(rel);
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            return Ok(());
        };
        if meta.is_symlink() {
            return self.link(root, rel);
        }
        if !meta.is_file() {
            self.stays
                .push((rel.to_owned(), "it is no plain file".into()));
            return Ok(());
        }
        let Some(item) = item(&path, format!("{}/{rel}", root.to))? else {
            return Ok(());
        };
        let Some(why) = keys::found(&path, rel) else {
            if meta.len() > keys::READ {
                self.large.push(rel.to_owned());
            }
            self.items.push(item);
            return Ok(());
        };
        if tracked.is_some_and(|(cwd, name)| keys::committed(cwd, name, &path)) {
            if keys::key_like(rel) {
                let why = "a file that looks like keys, and is in the git history that goes";
                self.found.push((rel.to_owned(), why.into()));
            }
            self.items.push(item);
            return Ok(());
        }
        self.asks.push((rel.to_owned(), item, why));
        Ok(())
    }

    /// Asks about the files with keys in `folder`, which git ignores as a whole.
    fn ignored(&mut self, root: &Root, folder: &str, deep: usize) -> Result<(), Failure> {
        let name = folder.rsplit('/').next().unwrap_or_default();
        let path = root.path.join(folder);
        if MADE.contains(&name) || path.join(".git").exists() {
            return Ok(());
        }
        for entry in std::fs::read_dir(path).into_iter().flatten().flatten() {
            let (Ok(name), Ok(kind)) = (entry.file_name().into_string(), entry.file_type()) else {
                continue;
            };
            let rel = format!("{folder}/{name}");
            if kind.is_dir() && deep > 1 {
                self.ignored(root, &rel, deep - 1)?;
            } else if kind.is_file() && keys::key_like(&rel) {
                self.file(root, &rel, None)?;
            }
        }
        Ok(())
    }

    /// Everything in the folder but its `.git`; `below` is the part of it that is looked at, with a slash.
    fn working(&mut self, root: &Root, below: &str) -> Result<(), Failure> {
        let top = root.path.join(below);
        let cwd = top.to_string_lossy();
        let list = |args: &[&str]| -> Result<Vec<String>, Failure> {
            let listed = keys::git(&cwd, &[&["ls-files", "-z"], args].concat());
            let listed = listed.ok_or_else(|| {
                Failure::internal(format!("git does not list the files of {cwd}"))
            })?;
            let names = listed.split('\0').filter(|name| !name.is_empty());
            Ok(names.map(str::to_owned).collect())
        };
        let tracked: BTreeSet<String> = list(&["--cached"])?.into_iter().collect();
        for (name, why) in keys::staged(&cwd, &tracked) {
            self.found.push((format!("{below}{name}"), why));
        }
        let new = list(&["--others", "--exclude-standard"])?;
        for (name, tracked) in tracked
            .iter()
            .map(|name| (name, true))
            .chain(new.iter().map(|name| (name, false)))
        {
            let rel = format!("{below}{}", name.trim_end_matches('/'));
            if name.ends_with(".DS_Store") {
                continue;
            }
            // Git still lists what was in a folder that a link took the place of.
            let mut above = Path::new(&rel).ancestors().skip(1);
            if above.any(|dir| root.path.join(dir).is_symlink() && dir != Path::new("")) {
                self.stays.push((rel, "it is behind a link".into()));
                continue;
            }
            match std::fs::symlink_metadata(root.path.join(&rel)) {
                Ok(meta) if meta.is_dir() => self.inner(root, &rel)?,
                _ => self.file(root, &rel, tracked.then_some((&*cwd, name)))?,
            }
        }
        for name in list(&["--others", "--ignored", "--exclude-standard", "--directory"])? {
            let rel = format!("{below}{name}");
            if name.ends_with(".DS_Store") {
                continue;
            }
            if let Some(folder) = rel.strip_suffix('/') {
                self.ignored(root, folder, DEEP)?;
            } else if keys::key_like(&name) {
                self.file(root, &rel, None)?;
                continue;
            }
            self.stays.push((rel, "git ignores it".into()));
        }
        Ok(())
    }

    /// A repository inside the folder: a submodule, or one of its own.
    fn inner(&mut self, root: &Root, rel: &str) -> Result<(), Failure> {
        let git = root.path.join(rel).join(".git");
        let Ok(meta) = std::fs::symlink_metadata(&git) else {
            return Ok(());
        };
        if meta.is_dir() {
            if let Err(why) = git_dir::read(self, root, &format!("{rel}/.git"))? {
                self.stays.push((rel.to_owned(), why));
                return Ok(());
            }
        } else {
            let text = std::fs::read_to_string(&git).unwrap_or_default();
            if text.contains("/worktrees/") {
                let why = "it is a worktree: it goes with its session";
                self.stays.push((rel.to_owned(), why.into()));
                return Ok(());
            }
            self.file(root, &format!("{rel}/.git"), None)?;
        }
        self.working(root, &format!("{rel}/"))
    }

    /// Everything in a folder without git.
    fn plain(&mut self, root: &Root, below: &str) -> Result<(), Failure> {
        for entry in std::fs::read_dir(root.path.join(below))
            .into_iter()
            .flatten()
        {
            let Ok(entry) = entry else { continue };
            let Ok(name) = entry.file_name().into_string() else {
                let name = entry.file_name().to_string_lossy().into_owned();
                self.stays
                    .push((format!("{below}{name}"), "its name does not read".into()));
                continue;
            };
            let rel = format!("{below}{name}");
            if !entry.file_type().is_ok_and(|t| t.is_dir()) {
                if name != ".DS_Store" {
                    self.file(root, &rel, None)?;
                }
            } else if MADE.contains(&name.as_str()) {
                self.stays.push((rel, "its tools make it again".into()));
            } else if root.path.join(&rel).join(".git").exists() {
                self.inner(root, &rel)?;
            } else {
                self.plain(root, &format!("{rel}/"))?;
            }
        }
        Ok(())
    }
}

/// The project in `root`, or why it cannot go.
pub(in crate::profile::moves::machine) fn project(
    root: &Root,
) -> Result<Result<Taken, String>, Failure> {
    let mut taken = Taken::default();
    let Ok(meta) = std::fs::symlink_metadata(root.path.join(".git")) else {
        if !root.path.is_dir() {
            return Ok(Err("its folder is not there".into()));
        }
        taken.plain(root, "")?;
        return Ok(Ok(taken));
    };
    if !meta.is_dir() {
        return Ok(Err("its git history is in another folder".into()));
    }
    // The branches are read before the commits they name, so none is missing.
    if let Err(why) = git_dir::read(&mut taken, root, ".git")? {
        return Ok(Err(why));
    }
    taken.working(root, "")?;
    Ok(Ok(taken))
}

/// The worktree in `root` of the repository of a project, with what that repository keeps of it; why it
/// stays when its project does not go.
pub(in crate::profile::moves::machine) fn worktree(
    root: &Root,
    projects: &[&Path],
) -> Result<Result<Taken, String>, Failure> {
    let text = std::fs::read_to_string(root.path.join(".git")).unwrap_or_default();
    let own = PathBuf::from(text.strip_prefix("gitdir:").unwrap_or_default().trim());
    let worktrees = own.parent().filter(|dir| dir.ends_with(".git/worktrees"));
    let of = worktrees.and_then(|dir| dir.parent()?.parent());
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    if !of.is_some_and(|of| projects.iter().any(|p| real(p) == real(of))) {
        return Ok(Err("its repository does not go".into()));
    }
    let own = own.to_string_lossy();
    let (Some(there), Some(admin)) = (root.map.path(&own), root.map.rel(&own)) else {
        return Ok(Err("its repository does not go".into()));
    };
    let mut taken = Taken::default();
    let head = Root {
        path: Path::new(&*own),
        to: &admin,
        map: root.map,
    };
    git_dir::kept(&mut taken, &head)?;
    let link = git_dir::changed(&root.path.join(".git"), format!("{}/.git", root.to), |_| {
        Some(format!("gitdir: {there}\n").into_bytes())
    })?;
    taken.items.extend(link);
    taken.working(root, "")?;
    Ok(Ok(taken))
}
