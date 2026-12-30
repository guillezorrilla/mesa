//! Bound checkout reads before comparing any route with Git.
use super::{Value, import, routes};
use crate::projects::files;
use std::collections::{BTreeMap, BTreeSet};

const MAX_FILE: usize = 8 << 20;
const MAX_SPECS: usize = 4;
const MAX_CODE: usize = 24;
pub(super) const CODE_LIMIT: usize = 512 << 10;

pub(super) fn spec(path: &str) -> bool {
    let name = path
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    name.rsplit_once('.').is_some_and(|(stem, ext)| {
        matches!(ext, "json" | "yaml" | "yml")
            && stem
                .split(['.', '-', '_'])
                .any(|part| matches!(part, "openapi" | "swagger"))
    })
}

#[derive(serde::Serialize)]
pub(super) struct Source<'a> {
    pub path: &'a str,
    pub deleted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<String>,
    #[serde(skip)]
    pub change: &'a Value,
    #[serde(skip)]
    pub text: Option<String>,
}

/// Follow Git renames before watching files. An unreadable destination is not a removal.
pub(super) fn follow_renames(changes: &[Value], tracked: &mut BTreeMap<String, String>) {
    let renames: BTreeMap<_, _> = changes
        .iter()
        .filter(|c| c["index"] != "C" && c["workingTree"] != "C")
        .filter_map(|c| Some((c["oldPath"].as_str()?, c["path"].as_str()?)))
        .filter(|(_, path)| spec(path) || routes::supported(path))
        .collect();
    for path in tracked.values_mut() {
        if let Some(new) = renames.get(path.as_str()) {
            *path = (*new).to_owned();
        }
    }
}

pub(super) fn read<'a>(
    checkout: &Value,
    changes: &'a [Value],
    watched: &BTreeSet<&'a str>,
    warnings: &mut Vec<String>,
) -> Vec<Source<'a>> {
    // Revisit linked files after a commit, branch switch or removal of an untracked file.
    let mut candidates = BTreeMap::new();
    for path in watched {
        candidates.insert(*path, &Value::Null);
    }
    for change in changes {
        if let Some(path) = change["path"].as_str() {
            candidates.insert(path, change);
        }
    }
    let mut candidates: Vec<_> = candidates
        .into_iter()
        .filter(|(p, _)| spec(p) || routes::supported(p))
        .collect();
    candidates.sort_by_key(|(p, _)| (!spec(p), !watched.contains(p)));
    let root = std::path::Path::new(checkout["path"].as_str().unwrap_or_default());
    let mut sources = vec![];
    let mut specs = 0;
    let mut code = 0;
    for (path, change) in candidates {
        let limit = if spec(path) {
            specs += 1;
            if specs > MAX_SPECS {
                import::warn(warnings, "Only four OpenAPI files were checked.");
                continue;
            }
            MAX_FILE
        } else {
            code += 1;
            if code > MAX_CODE {
                import::warn(warnings, "Only 24 route files were checked.");
                break;
            }
            CODE_LIMIT
        };
        // A deletion from the session's last Git scan may already have been restored.
        let mut deleted = false;
        let mut revision = None;
        let text = if change["conflicted"] == true {
            warnings.push(format!(
                "{path} has merge conflicts. Resolve them before refreshing."
            ));
            None
        } else {
            match files::read_at_most(checkout.clone(), path, None, limit) {
                Some(Ok(mut file)) => {
                    revision = file["revision"].as_str().map(str::to_owned);
                    match file["text"].take() {
                        Value::String(text) => Some(text),
                        _ => None,
                    }
                }
                Some(Err(("not_found", _)))
                    if (change.is_null()
                        || change["index"] == "D"
                        || change["workingTree"] == "D")
                        && matches!(root.join(path).try_exists(), Ok(false)) =>
                {
                    deleted = true;
                    Some(String::new())
                }
                _ => {
                    warnings.push(format!("Cannot read {path}. Use regular UTF-8 files up to 8 MiB for specs or 512 KiB for routes."));
                    None
                }
            }
        };
        sources.push(Source {
            path,
            change,
            deleted,
            revision,
            text,
        });
    }
    sources
}
