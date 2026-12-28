//! What only Claude Code has: its background jobs, its Code Mode, its connectors and its config values.

pub mod background;
pub mod code_mode;
pub mod config_values;
pub mod connectors;

pub(crate) fn installed_at_least(probed: Option<&str>, first: &str) -> bool {
    let supported = |stdout: &str| {
        crate::doctor::run::first_version(stdout).is_some_and(|v| at_least(v, first))
    };
    match probed {
        Some(stdout) => supported(stdout),
        None => crate::shared::process::run("claude", &["--version"], 5)
            .is_some_and(|ran| ran.ok && supported(&ran.stdout)),
    }
}

fn at_least(version: &str, first: &str) -> bool {
    use crate::release::semver;
    let (Some(version), Some(first)) = (semver::parse(version), semver::parse(first)) else {
        return false;
    };
    semver::compare(&version, &first).is_ge()
}
