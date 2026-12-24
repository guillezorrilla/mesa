//! `mesa vault history`: the vault's history on the computer it lives on, which a copy on another one
//! reads by git (ADR-0050). It is in the profile's folder and not in the vault. `--take` lays out a
//! vault another computer sent there, where the profile has none.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::context::{current, home, path_of};
use crate::vault::kept_git::{BRANCH, KeptGit};

/// How often a vault with a history is looked at while a caller waits for news of it.
const LOOK: Duration = Duration::from_secs(3);

/// The history's folder in the profile's.
pub(crate) const REPOSITORY: &str = "vault-history.git";

/// A profile's vault and where its history is.
#[derive(Clone)]
struct Kept {
    config: PathBuf,
    repository: PathBuf,
}

impl Kept {
    fn of(call: &Call) -> Kept {
        Kept {
            config: path_of(call, "config").into(),
            repository: Path::new(&path_of(call, "root")).join(REPOSITORY),
        }
    }

    /// The vault, a folder; none for a profile that is not there yet.
    fn vault(&self) -> Result<Option<PathBuf>, Failure> {
        let read = crate::profile::config::load(&self.config).ok_or_else(|| {
            let message = format!("{} does not read", self.config.display());
            Failure::new("invalid_config", message)
        })?;
        let Some(config) = read else { return Ok(None) };
        let vault = config["vault"].as_str().unwrap_or_default();
        crate::vault::scope::folder_failure(vault)?;
        Ok(Some(vault.into()))
    }

    fn locked<R>(&self, f: impl FnOnce() -> Result<R, Failure>) -> Result<R, Failure> {
        crate::shared::locked::with_file_lock(&self.repository, f)?
    }

    /// The vault as it is now in its history; the newest commit.
    fn keep(&self, vault: &Path) -> Result<Option<String>, Failure> {
        self.locked(|| KeptGit::open(&self.repository, vault, None)?.keep(false))
    }
}

/// Where a new vault of this profile goes: a server has no Documents folder.
fn place(call: &Call) -> PathBuf {
    let name = match current(call).as_str() {
        "default" => "vault".to_owned(),
        profile => format!("vault-{profile}"),
    };
    Path::new(&home()).join(name)
}

/// Whether a vault can be laid out at `place`: nothing is there, or an empty folder.
fn free(place: &Path) -> bool {
    match std::fs::read_dir(place) {
        Ok(mut found) => found.next().is_none(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

pub fn answer(call: &Call) -> ExitCode {
    let done = match call.values.given("take") {
        true => take(call),
        false => history(call),
    };
    done.unwrap_or_else(|failure| failure.answer(call.json))
}

fn history(call: &Call) -> Result<ExitCode, Failure> {
    let kept = Kept::of(call);
    let vault = kept.vault()?;
    let head = match &vault {
        Some(vault) => kept.keep(vault)?,
        None => {
            folder(&kept)?;
            kept.locked(|| KeptGit::open(&kept.repository, Path::new("/"), None))?;
            None
        }
    };
    let data = json!({
        "vault": vault,
        "place": place(call),
        "free": free(&place(call)),
        "repository": kept.repository,
        "head": head,
    });
    let text = match (&vault, &head) {
        (Some(vault), Some(head)) => format!("{} is kept as {}", vault.display(), &head[..12]),
        _ => format!("no vault yet: {} is free for one", place(call).display()),
    };
    Ok(say_data(call.json, &data, &text))
}

/// The profile's folder, for a history that comes before the profile.
fn folder(kept: &Kept) -> Result<(), Failure> {
    use std::os::unix::fs::DirBuilderExt;
    let root = kept.repository.parent().unwrap_or(Path::new("/"));
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(root)
        .map_err(|e| Failure::internal(format!("cannot make {}: {e}", root.display())))
}

/// The vault that was sent into the history, laid out in a folder that is empty or not there.
fn take(call: &Call) -> Result<ExitCode, Failure> {
    let kept = Kept::of(call);
    if let Some(vault) = kept.vault()? {
        let message = format!(
            "there is a vault at {} already: nothing was written over it",
            vault.display()
        );
        return Err(Failure::usage(message));
    }
    let place = place(call);
    if !free(&place) {
        let message = format!(
            "{} is not empty: nothing was written there",
            place.display()
        );
        return Err(Failure::usage(message));
    }
    // The notes are the person's alone, on a machine others may use too.
    let own = std::os::unix::fs::PermissionsExt::from_mode(0o700);
    std::fs::create_dir_all(&place)
        .and_then(|()| std::fs::set_permissions(&place, own))
        .map_err(|e| Failure::internal(format!("cannot make {}: {e}", place.display())))?;
    folder(&kept)?;
    let head = kept.locked(|| {
        let git = KeptGit::open(&kept.repository, &place, None)?;
        let head = git
            .commit(BRANCH)
            .ok_or_else(|| Failure::usage("no vault was sent here"))?;
        git.run(&["read-tree", "--reset", "-u", BRANCH])?;
        Ok(head)
    })?;
    let paths = json!({
        "root": path_of(call, "root"),
        "config": path_of(call, "config"),
        "sessions": path_of(call, "sessions"),
    });
    let shown = place.to_string_lossy();
    if crate::vault::layout::accepts(&place) == Some(false) {
        // Obsidian's folder says that this is a vault, and it is not sent.
        std::fs::create_dir_all(place.join(".obsidian"))
            .map_err(|e| Failure::internal(format!("cannot lay out {shown}: {e}")))?;
    }
    crate::profile::init::create(&paths, &shown, None, None)?;
    let data = json!({"vault": place, "head": head});
    Ok(say_data(
        call.json,
        &data,
        &format!("the vault is at {shown} now"),
    ))
}

/// From now on, in a thread of its own, keeps a vault that has a history as it changes and calls
/// `changed` for each new state, until it says to stop. A vault nobody copies has none and is left alone.
pub fn watch(call: &Call, changed: impl Fn() -> bool + Send + 'static) {
    let kept = Kept::of(call);
    std::thread::spawn(move || {
        let mut last = None;
        loop {
            std::thread::sleep(LOOK);
            if !kept.repository.exists() {
                continue;
            }
            // One that cannot be kept now (another keeps it) is looked at again.
            let Ok(Some(vault)) = kept.vault() else {
                continue;
            };
            let Ok(head) = kept.keep(&vault) else {
                continue;
            };
            if head != last {
                last = head;
                if !changed() {
                    return;
                }
            }
        }
    });
}
