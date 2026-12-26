//! What this binary carries in place of a checkout (build.rs; build.sh's assets for the single
//! executable): CHANGELOG.md, the skills/ library, the build number and the attributions.

use std::fs;
use std::path::Path;

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

/// The release notes' source, as of this build.
pub const CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");

/// The third-party attributions (licenses.mjs's shape): the crates linked and the skills shipped.
pub const ATTRIBUTIONS: &str = include_str!(concat!(env!("OUT_DIR"), "/attributions.json"));

/// The build number build.sh gives a release (`MESA_BUILD`); none in a development build.
pub const BUILD: Option<&str> = option_env!("MESA_BUILD");

/// Whether this is a release; a debug build given `MESA_TEST_RELEASE` acts as one for the tests.
pub fn released() -> bool {
    BUILD.is_some() || cfg!(debug_assertions) && std::env::var_os("MESA_TEST_RELEASE").is_some()
}

const MARK: &str = ".version";

/// `unpackSkills` (packages/cli/src/bundled-skills.ts): the carried library as `~/.mesa/.skills`,
/// which projects link into, rewritten whole when its mark differs; under one lock, so of mesa
/// processes started together one unpacks it and the others wait for it.
pub fn skills_dir(home: &str) -> Option<String> {
    let dir = format!("{home}/.mesa/.skills");
    // The version and the content: a development build's skills change without a new version.
    let stamp = format!("{}+{SKILLS_STAMP}", crate::cli::table::table().version);
    let current = || fs::read_to_string(format!("{dir}/{MARK}")).ok();
    if current().as_deref() == Some(stamp.as_str()) {
        return Some(dir);
    }
    fs::create_dir_all(Path::new(&dir).parent()?).ok()?;
    // Up to 20 s: a waiter has nothing to read until the holder is done.
    crate::shared::state::waited(Path::new(&format!("{dir}.lock")), 4000, 5, || {
        // Another mesa may have unpacked it meanwhile, and reads it now.
        if current().as_deref() != Some(stamp.as_str()) {
            unpack(&dir, &stamp);
        }
    });
    (current().as_deref() == Some(stamp.as_str())).then_some(dir)
}

/// The carried library in place of `dir`, whole or not at all.
fn unpack(dir: &str, stamp: &str) {
    let stage = format!("{dir}-{}", std::process::id());
    let _ = fs::remove_dir_all(&stage);
    let staged = (|| -> std::io::Result<()> {
        for (file, bytes) in SKILLS {
            let path = Path::new(&stage).join(file);
            fs::create_dir_all(path.parent().unwrap_or(Path::new(&stage)))?;
            fs::write(path, bytes)?;
        }
        fs::write(format!("{stage}/{MARK}"), stamp)
    })();
    let old = format!("{stage}.old");
    if staged.is_ok() {
        // Fails when there is no library yet.
        let _ = fs::rename(dir, &old);
        if fs::rename(&stage, dir).is_err() {
            let _ = fs::rename(&old, dir);
        }
    }
    let _ = fs::remove_dir_all(&stage);
    let _ = fs::remove_dir_all(&old);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_the_library_once_and_replaces_an_old_one_whole() {
        let home = std::env::temp_dir().join(format!("mesa-assets-{}", std::process::id()));
        let home = home.to_str().unwrap();
        let gone = format!("{home}/.mesa/.skills/gone");
        fs::create_dir_all(&gone).unwrap();
        let dir = skills_dir(home).unwrap();
        assert!(!Path::new(&gone).exists());
        assert!(Path::new(&format!("{dir}/mesa/SKILL.md")).is_file());
        let mark = fs::read_to_string(format!("{dir}/{MARK}")).unwrap();
        fs::write(format!("{dir}/mesa/kept"), "").unwrap();
        skills_dir(home).unwrap();
        assert!(
            Path::new(&format!("{dir}/mesa/kept")).exists(),
            "same stamp: not rewritten"
        );
        assert!(mark.ends_with(SKILLS_STAMP));
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn attributions_name_a_license_for_each_crate() {
        let all: Vec<serde_json::Value> = serde_json::from_str(ATTRIBUTIONS).unwrap();
        let clap = all.iter().find(|a| a["name"] == "clap").expect("clap");
        assert_eq!(clap["source"], "crate");
        assert!(
            all.iter()
                .all(|a| a["license"].as_str().is_some_and(|l| !l.is_empty()))
        );
        assert!(all.iter().any(|a| a["source"] == "skill"));
        assert!(
            !all.iter().any(|a| a["name"] == "regex"),
            "a dev-dependency is not shipped"
        );
    }
}
