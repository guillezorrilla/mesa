//! What only Claude Code has: its background jobs, its Code Mode and its config values.

pub mod background;
pub mod code_mode;
pub mod config_values;

pub(crate) fn installed_at_least(first: &str) -> bool {
    crate::shared::process::run("claude", &["--version"], 5)
        .filter(|ran| ran.ok)
        .is_some_and(|ran| {
            crate::doctor::run::first_version(&ran.stdout).is_some_and(|v| at_least(v, first))
        })
}

fn at_least(version: &str, first: &str) -> bool {
    use crate::release::semver;
    let (Some(version), Some(first)) = (semver::parse(version), semver::parse(first)) else {
        return false;
    };
    semver::compare(&version, &first).is_ge()
}
