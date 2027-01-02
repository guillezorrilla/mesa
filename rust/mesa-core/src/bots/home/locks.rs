//! One caller at a time at a bot: its Home opened, renamed or removed, and what else has a lock of its own.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// A start takes seconds (its worktree, its agent): another caller waits this long for it.
const LOCK_TRIES: u32 = 600;
const LOCK_PAUSE_MS: u64 = 100;

/// `f` on the bot `name` while nothing else opens its Home, renames or removes it.
pub(crate) fn alone<T>(
    call: &Call,
    name: &str,
    f: impl FnOnce(&Value) -> Result<T, Failure>,
) -> Result<T, Failure> {
    alone_for(call, name, "home", "the bot's Home", f)
}

/// `f` on the bot `name` under its lock of `what`, which a refusal calls `said`.
pub(crate) fn alone_for<T>(
    call: &Call,
    name: &str,
    what: &str,
    said: &str,
    f: impl FnOnce(&Value) -> Result<T, Failure>,
) -> Result<T, Failure> {
    let lock = lock(call, &store::get(call, name)?, what);
    // Read again: the one before may have renamed or removed it.
    one_at_a_time(&lock, said, || f(&store::get(call, name)?))
}

/// The lock of `what` of `bot`.
pub(crate) fn lock(call: &Call, bot: &Value, what: &str) -> PathBuf {
    let root = crate::profile::context::path_of(call, "root");
    Path::new(&root).join(format!(
        "bot-{}.{what}.lock",
        bot["id"].as_str().unwrap_or_default()
    ))
}

/// `f` under `lock`, which a start holds for seconds.
pub(crate) fn one_at_a_time<T>(
    lock: &Path,
    what: &str,
    f: impl FnOnce() -> Result<T, Failure>,
) -> Result<T, Failure> {
    crate::shared::state::waited(lock, LOCK_TRIES, LOCK_PAUSE_MS, f)
        .ok_or_else(|| Failure::internal(format!("{} cannot be written", lock.display())))?
        .map_err(|()| crate::shared::state::locked_by(what, lock, "bot"))?
}
