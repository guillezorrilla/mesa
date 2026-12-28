//! The worktree a bot on a project runs its Home in: on its own branch, made from the default
//! branch, the same one for every Home.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::worktrees::apply::{self, Past};
use crate::worktrees::cleanup::removal::attempt;
use crate::worktrees::preview::{present, preview, words};

pub(crate) const BRANCH_PREFIX: &str = "bot/";

/// The branch of `bot`'s worktree: the one it has, else the one its first Home makes.
pub(crate) fn branch(bot: &Value) -> String {
    let made = bot["branch"].as_str().map(str::to_owned);
    made.unwrap_or_else(|| {
        let prefix = bot["branchPrefix"].as_str().unwrap_or(BRANCH_PREFIX);
        format!("{prefix}{}", bot["name"].as_str().unwrap_or_default())
    })
}

/// The worktree on `bot`'s branch, as a session's record has one; none before its first Home.
pub(crate) fn found(call: &Call, bot: &Value) -> Result<Option<Value>, Failure> {
    let Some(project) = bot["project"].as_str() else {
        return Ok(None);
    };
    let root = crate::receipts::record_scope::project_path(call, project)?;
    let branch = branch(bot);
    let listed = crate::worktrees::list::listing(&root).map_err(Failure::from)?;
    // The first is the project's own checkout, which is never a bot's to take.
    let ours = listed
        .into_iter()
        .skip(1)
        .find(|w| w.branch.as_deref() == Some(&branch) && present(&w.path));
    Ok(ours.map(|w| json!({"path": w.path, "branch": branch})))
}

/// Has git let go of a worktree of `bot` whose folder was deleted, so its branch can get another: git
/// refuses that while it lists the old one. One that may only be out of reach, as on a disk that is
/// not connected, keeps its place in git, which has what was staged in it, and is refused.
pub(crate) fn forget_deleted(call: &Call, bot: &Value) -> Result<(), Failure> {
    let project = bot["project"].as_str().unwrap_or_default();
    let root = crate::receipts::record_scope::project_path(call, project)?;
    let branch = branch(bot);
    let listed = crate::worktrees::list::listing(&root).map_err(Failure::from)?;
    let ours = |w: &&crate::worktrees::list::Listed| w.branch.as_deref() == Some(&branch);
    let Some(gone) = listed.iter().skip(1).find(ours) else {
        return Ok(());
    };
    let path = &gone.path;
    if gone.locked.is_none() && deleted(call, &root, Path::new(path)) {
        // Not `git worktree prune`: it lets go of every missing one, those out of reach too.
        crate::git::command::command(&root, &["worktree", "remove", "--", path], 5)
            .map_err(Failure::from)?;
        return Ok(());
    }
    Err(Failure::usage(format!(
        "git lists a worktree at {path}, which is not there: connect its disk, or if it was deleted run git worktree remove {path} in {root}"
    )))
}

/// Whether `path` is not there while the folder it was made in is.
/// shortcut: false in a `custom` worktree root, where another start can make that folder anew while
/// the disk is away; tell the two apart by the disk if that is missed.
fn deleted(call: &Call, root: &str, path: &Path) -> bool {
    let missing = |e: std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
    let repo = Path::new(root);
    let own = [
        crate::profile::context::path_of(call, "worktrees").into(),
        repo.with_file_name(".mesa-worktrees"),
        repo.join(".mesa-worktrees"),
    ];
    let within = |own: &PathBuf| own.canonicalize().is_ok_and(|own| path.starts_with(own));
    path.symlink_metadata().is_err_and(missing)
        && path
            .parent()
            .is_some_and(|parent| parent.read_dir().is_ok())
        && own.iter().any(within)
}

/// The record of a Slack thread's session whose start made the bot's worktree, now only running in
/// it: the first Home finds it and holds it.
pub(crate) fn shared(
    call: &Call,
    record: Map<String, Value>,
) -> Result<Map<String, Value>, Failure> {
    let id = record["id"].as_str().unwrap_or_default();
    crate::sessions::record::store::edit(&crate::bots::crew::sessions(call), id, |r| {
        if let Some(worktree) = r.shift_remove("worktree") {
            r.insert("cwd".into(), worktree["path"].clone());
        }
        true
    })
    .ok_or_else(|| Failure::internal(format!("session {id}'s record was not written")))
}

/// `bot`'s worktree removed when it has no change, its branch kept: the path removed, or why one
/// stays.
pub(crate) fn remove(call: &Call, bot: &Value) -> Result<Option<String>, String> {
    let Some(worktree) = found(call, bot).map_err(|f| f.message)? else {
        return Ok(None);
    };
    let project = bot["project"].as_str().unwrap_or_default();
    let path = worktree["path"].as_str().unwrap_or_default();
    let stays = |why: String| format!("its worktree {path} stays: {why}");
    let (shown, root) = attempt(|| preview(call, project, "remove", Some(path))).map_err(stays)?;
    let changes = words(&shown["changes"]);
    if !changes.is_empty() {
        return Err(stays(format!("it has changes ({})", changes.join(", "))));
    }
    if shown["allowed"] != true && shown["forceable"] != true {
        return Err(stays(words(&shown["reasons"]).join("; ")));
    }
    // Its commits stay on the branch, so only ignored files go: what Past::Merged takes.
    attempt(|| apply::remove(call, project, &root, &shown, Past::Merged)).map_err(stays)?;
    Ok(Some(path.to_owned()))
}
