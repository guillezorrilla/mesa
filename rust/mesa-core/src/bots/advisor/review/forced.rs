//! When a pull request needs the person whatever its review says: a path of the project's
//! `advisor.human`, a migration, a dependency or CI change, and a change over the advisor's limit.

use serde_json::Value;

/// Files a package manager or a build reads its dependencies from.
const DEPENDENCIES: &[&str] = &[
    "build.gradle",
    "build.gradle.kts",
    "bun.lock",
    "bun.lockb",
    "cargo.lock",
    "cargo.toml",
    "composer.json",
    "composer.lock",
    "gemfile",
    "gemfile.lock",
    "go.mod",
    "go.sum",
    "gradle.lockfile",
    "libs.versions.toml",
    "npm-shrinkwrap.json",
    "package-lock.json",
    "package.json",
    "package.resolved",
    "package.swift",
    "pipfile",
    "pipfile.lock",
    "pnpm-lock.yaml",
    "pnpm-workspace.yaml",
    "podfile",
    "podfile.lock",
    "poetry.lock",
    "pom.xml",
    "pyproject.toml",
    "setup.py",
    "uv.lock",
    "yarn.lock",
];
/// Files and folders that say what CI or Mesa runs for the project.
const CI: &[&str] = &[
    ".buildkite/",
    ".circleci/",
    ".github/",
    ".gitlab-ci.yml",
    "azure-pipelines.yml",
    "bitbucket-pipelines.yml",
    "bitrise.yml",
    "jenkinsfile",
    "mesa.yaml",
];
/// The most files a forge gives of one pull request: at this many there may be more.
const FILES: usize = 100;

/// Whether `path` is `pattern`, inside it as a folder, or matches it with each `*` any characters.
fn covers(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = path.strip_prefix(first) else {
        return false;
    };
    for part in parts {
        match rest.find(part) {
            // The last part ends the pattern, as late in the path as it can.
            Some(_) if pattern.ends_with(part) && !part.is_empty() && rest.ends_with(part) => {
                return true;
            }
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.is_empty() || rest.starts_with('/') || pattern.ends_with('*')
}

fn is_migration(path: &str) -> bool {
    let mut folders = path.split('/').rev().skip(1);
    path.ends_with(".sql") || folders.any(|f| ["migrations", "migration", "migrate"].contains(&f))
}

fn is_dependency(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or_default();
    DEPENDENCIES.contains(&file) || (file.starts_with("requirements") && file.ends_with(".txt"))
}

/// Why the pull request `detail`, as `mesa prs show` reads it, needs the person, each reason with the
/// path it is about: none when the review decides. `moved_from` is where the files it renames were.
pub(crate) fn reasons(
    detail: &Value,
    moved_from: &[String],
    human: &[&str],
    limit: u64,
) -> Vec<String> {
    let files = detail["files"].as_array().map_or(&[][..], Vec::as_slice);
    let paths = files.iter().filter_map(|f| f["path"].as_str());
    let paths: Vec<&str> = paths.chain(moved_from.iter().map(String::as_str)).collect();
    let mut reasons = Vec::new();
    let mut first = |what: &str, is: &dyn Fn(&str) -> bool| {
        if let Some(path) = paths.iter().find(|path| is(&path.to_lowercase())) {
            reasons.push(format!("{what} ({path})"));
        }
    };
    for pattern in human {
        let pattern = pattern.to_lowercase();
        first(
            "it changes a path this project keeps for a person",
            &|path| covers(&pattern, path),
        );
    }
    first("it changes a migration", &is_migration);
    first("it changes a dependency", &is_dependency);
    first("it changes what CI runs", &|path| {
        CI.iter().any(|ci| covers(ci, path))
    });
    let count = |key: &str| detail[key].as_u64().unwrap_or(0);
    let lines = count("additions") + count("deletions");
    if lines > limit {
        reasons.push(format!(
            "it changes {lines} lines, over the limit of {limit}"
        ));
    }
    let uncounted = |f: &&Value| f.get("additions") == Some(&Value::Null);
    if let Some(file) = files.iter().find(uncounted) {
        let path = file["path"].as_str().unwrap_or_default();
        reasons.push(format!(
            "it changes a file whose lines are not counted ({path})"
        ));
    }
    if files.len() >= FILES {
        reasons.push(format!(
            "it changes {FILES} files or more, and Mesa reads no more of them"
        ));
    }
    reasons
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn of(paths: &[&str], lines: u64) -> Vec<String> {
        let files: Vec<Value> = paths.iter().map(|path| json!({"path": path})).collect();
        let detail = json!({"files": files, "additions": lines, "deletions": 0});
        reasons(&detail, &[], &["billing", "docs/*.md", "src/Auth/"], 400)
    }

    #[test]
    fn a_review_decides_only_what_no_person_has_to() {
        assert!(of(&["src/tide.rs", "docs/deep/tide.txt", "billings/a.ts"], 400).is_empty());
        for (path, why) in [
            ("billing/rates.ts", "a path this project keeps"),
            ("docs/guide/tides.md", "a path this project keeps"),
            ("src/auth/login.ts", "a path this project keeps"),
            ("db/migrations/004_tides.ts", "a migration"),
            ("db/tides.sql", "a migration"),
            ("apps/web/package.json", "a dependency"),
            ("api/requirements-dev.txt", "a dependency"),
            (".github/workflows/ci.yml", "what CI runs"),
            ("mesa.yaml", "what CI runs"),
        ] {
            let reasons = of(&["src/tide.rs", path], 10);
            assert_eq!(reasons.len(), 1, "{path}: {reasons:?}");
            assert!(
                reasons[0].contains(why) && reasons[0].contains(path),
                "{reasons:?}"
            );
        }
        assert!(of(&["src/tide.rs"], 401)[0].contains("401 lines"));
        assert!(of(&["a"; 100], 1)[0].contains("100 files"));
        let uncounted =
            json!({"files": [{"path": "tides.json", "additions": null}], "additions": null});
        let reasons = reasons(&uncounted, &[], &[], 400);
        assert!(
            reasons[0].contains("not counted (tides.json)"),
            "{reasons:?}"
        );
    }
}
