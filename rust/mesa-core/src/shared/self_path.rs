//! `MesaDeps.self`: the command line hooks, tmux, the services and sessions' PATH run back into.

use std::path::PathBuf;

/// This binary's own path. Linux names a binary that an update replaced `<path> (deleted)`; the new
/// one is at `<path>`.
pub fn exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let gone = exe
        .to_str()
        .and_then(|path| path.strip_suffix(" (deleted)"));
    Some(match gone {
        Some(path) if !exe.exists() => path.into(),
        _ => exe,
    })
}

/// `MesaDeps.self`: what hooks, tmux, the services and sessions' PATH run back into, this binary's
/// own path with its links resolved (as node resolves `process.execPath`).
pub fn me() -> Option<Vec<String>> {
    let exe = exe()?.canonicalize().ok()?;
    Some(vec![exe.to_str()?.to_owned()])
}
