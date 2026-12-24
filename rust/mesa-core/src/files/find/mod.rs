//! `mesa files find`: a checkout's files that fit what was typed, best first, each with the letters
//! that matched. The tree's filter ranks with it too.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::marks::status_named;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::shared::text::collate::natural_cmp;
use listing::{File, Listing, Which};

pub(super) mod listing;
mod rank;
pub(crate) mod recent;

pub use rank::Query;

const MAX_HITS: usize = 100;

pub fn find(call: &Call, checkout: &Value, root: &str) -> Result<ExitCode, Failure> {
    let typed = call.arg("query").trim();
    // `name:` is on its way to `name:42`.
    let target = crate::projects::files::file_target(typed.trim_end_matches(':'));
    let (text, line) = target.unwrap_or_default();
    let Some(line) = line.map_or(Some(None), |line| line.map(Some)) else {
        return Ok(usage_error(
            call.json,
            "the line is not one a file can have",
        ));
    };
    let query = Query::new(text);
    let kept = super::kept(call);
    let recents = recent::of(&kept.join(super::RECENT), call.arg("project"));
    // Nothing typed yet is Quick Open just opened: the time to look at the disk again.
    let known = Listing::read(root, &kept, Which::Known, query.is_empty())?;
    let mut hits = hits(&query, ranked(&query, known.files(), &recents), root);
    if hits.len() <= MAX_HITS && !query.is_empty() && !call.values.given("skip-ignored") {
        let ignored = Listing::read(root, &kept, Which::Ignored, false)?;
        let more = ranked(&query, ignored.files(), &recents);
        hits.extend(self::hits(&query, more, root));
    }
    let truncated = hits.len() > MAX_HITS;
    hits.truncate(MAX_HITS);
    let lines: Vec<String> = hits
        .iter()
        .map(|hit| {
            let path = hit["path"].as_str().unwrap_or_default();
            line.map_or(path.to_owned(), |line| format!("{path}:{line}"))
        })
        .collect();
    let text = match lines.is_empty() {
        true => "no files".to_owned(),
        false => lines.join("\n"),
    };
    let mut data =
        json!({"checkout": checkout, "query": typed, "hits": hits, "truncated": truncated});
    if let Some(line) = line {
        data["line"] = json!(line);
    }
    Ok(say_data(call.json, &data, &text))
}

/// The first of `files` that are on the disk as files, one more than an answer holds.
fn hits<'a>(query: &Query, files: impl Iterator<Item = File<'a>>, root: &str) -> Vec<Value> {
    files
        // Git lists symlinks, submodules and files that are gone too.
        .filter(|file| {
            std::fs::symlink_metadata(Path::new(root).join(file.path)).is_ok_and(|at| at.is_file())
        })
        .take(MAX_HITS + 1)
        .map(|file| {
            let mut hit = json!({"path": file.path, "ranges": query.ranges(file.path)});
            if let Some(status) = status_named(file.letter) {
                hit["status"] = json!(status);
            }
            hit
        })
        .collect()
}

/// The `files` that fit `query`, best first; of two as good, the one opened last, then one git
/// tracks, then the shorter path.
pub fn ranked<'a>(
    query: &Query,
    files: impl Iterator<Item = File<'a>>,
    recents: &[String],
) -> impl Iterator<Item = File<'a>> {
    let opened: HashMap<&str, usize> = recents.iter().map(String::as_str).zip(0..).collect();
    let mut room = rank::Room::default();
    let mut fit: Vec<_> = files
        .filter_map(|file| {
            let score = query.score(file.path, &mut room)?;
            let recent = opened.get(file.path).copied().unwrap_or(usize::MAX);
            let untracked = status_named(file.letter) == Some("untracked");
            Some(((Reverse(score), recent, untracked, file.path.len()), file))
        })
        .collect();
    fit.sort_by(|(a, one), (b, other)| a.cmp(b).then_with(|| natural_cmp(one.path, other.path)));
    fit.into_iter().map(|(_, file)| file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> File<'_> {
        File { letter: ' ', path }
    }

    #[test]
    fn a_tie_goes_to_the_file_opened_last() {
        let files = || {
            ["a/lamp.ts", "b/lamp.ts", "c/lamp.ts"]
                .into_iter()
                .map(file)
        };
        let ranked = |recents: &[String]| -> Vec<&str> {
            ranked(&Query::new("lamp"), files(), recents)
                .map(|file| file.path)
                .collect()
        };
        assert_eq!(ranked(&[]), ["a/lamp.ts", "b/lamp.ts", "c/lamp.ts"]);
        let recents = ["c/lamp.ts".to_owned(), "b/lamp.ts".to_owned()];
        assert_eq!(ranked(&recents), ["c/lamp.ts", "b/lamp.ts", "a/lamp.ts"]);
    }

    #[test]
    fn fifty_thousand_files_are_ranked_in_under_150_ms() {
        const PARTS: [&str; 8] = [
            "lantern", "harbor", "Meadow", "quartz", "Willow", "copper", "Breeze", "summit",
        ];
        let part = |n: usize| PARTS[n % PARTS.len()];
        let paths: Vec<String> = (0..50_000)
            .map(|n| {
                let (a, b, c) = (part(n), part(n / 8), part(n / 64));
                format!("packages/{a}/src/{b}/{c}{}{n}.tsx", part(n / 512))
            })
            .collect();
        let kept = std::env::temp_dir().join(format!("mesa-find-{}", std::process::id()));
        let listed: String = paths.iter().map(|path| format!(" {path}\0")).collect();
        let at = listing::kept_file("/lantern-cove", &kept, Which::Known);
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(at, listed).unwrap();
        let start = std::time::Instant::now();
        let listing = Listing::read("/lantern-cove", &kept, Which::Known, false).unwrap();
        let first = ranked(&Query::new("harb/wicop4"), listing.files(), &[]).next();
        let took = start.elapsed();
        std::fs::remove_dir_all(&kept).unwrap();
        let first = first.unwrap().path;
        assert!(
            first.contains("/harbor/") && first.contains("Willowcopper4"),
            "{first}"
        );
        eprintln!("TOOK {took:?}");
        assert!(took.as_millis() < 150, "{took:?}");
    }
}
