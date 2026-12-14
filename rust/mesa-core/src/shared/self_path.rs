//! `MesaDeps.self`: the command line hooks, tmux, launchd and sessions' PATH run back into.

/// `MesaDeps.self`: what hooks, tmux, launchd and sessions' PATH run back into, this binary's
/// own path with its links resolved (as node resolves `process.execPath`).
pub fn me() -> Option<Vec<String>> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    Some(vec![exe.to_str()?.to_owned()])
}
