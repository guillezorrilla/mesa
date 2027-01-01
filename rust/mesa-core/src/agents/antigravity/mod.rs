//! Antigravity's own files and protocol: its hooks, the servers Mesa once mounted, its lines and ACP.

pub mod acp;
pub(crate) mod guarded;
pub mod hooks;
pub(crate) mod lines;
pub mod mounts;
pub(crate) mod own;
mod questions;
pub(crate) mod servers;

use std::path::{Path, PathBuf};

/// `antigravityCliSettings`.
pub(crate) fn settings_path(home: &Path) -> PathBuf {
    home.join(".gemini/antigravity-cli/settings.json")
}
