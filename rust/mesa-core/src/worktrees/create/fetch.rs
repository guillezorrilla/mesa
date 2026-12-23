//! worktrees/fetch.ts `fetchBase` and sessions/start/worktree.ts `fetchIfOnOrigin`: a new
//! branch's base fetched from its remote first, unless the profile's `fetches.json` stamps say it
//! was fetched under 30 s ago. A failed fetch is a warning; the branch starts from the local ref.

use std::path::Path;

use serde_json::{Map, Value, json};

/// `FETCH_REUSE_MS`.
const REUSE_MS: i64 = 30_000;

/// `fetchBase`: the warning a failed fetch gives, `None` inside when there is none.
pub fn fetch_base(repo: &str, stamps: &str, base: &str) -> Option<Option<String>> {
    let remotes = crate::git::command::git(repo, &["remote"])?;
    // The longest name, the first of equals, as a stable sort leaves them.
    let remote = remotes.ok().and_then(|out| {
        out.split('\n')
            .filter(|n| !n.is_empty() && base.starts_with(&format!("{n}/")))
            .fold(None::<String>, |best, n| match best {
                Some(b) if b.encode_utf16().count() >= n.encode_utf16().count() => Some(b),
                _ => Some(n.to_owned()),
            })
    });
    let Some(remote) = remote else {
        return Some(None);
    };
    let key = format!("{repo} {base}");
    let now = crate::shared::state::now_ms();
    let fresh = |at: Option<&Value>| {
        at.and_then(Value::as_str)
            .and_then(crate::shared::formats::schema::iso_ms)
            .is_some_and(|t| now - t < REUSE_MS)
    };
    let file = Path::new(stamps);
    if fresh(read_stamps(file)?.get(&key)) {
        return Some(None);
    }
    let rest = &base[remote.len() + 1..];
    let args = ["-C", repo, "fetch", "--end-of-options", &remote, rest];
    let detail = match crate::shared::process::exec_at("git", &args, 60, None, None)? {
        crate::shared::process::Outcome::Done(_) => None,
        // gitCommand throws for a git that does not answer; fetchBase words that throw.
        crate::shared::process::Outcome::TimedOut(_) => {
            Some("git did not answer within 60 s".to_owned())
        }
        crate::shared::process::Outcome::Missing(_) => Some("git not found on PATH".to_owned()),
        crate::shared::process::Outcome::Failed(detail) => Some(detail),
    };
    if let Some(detail) = detail {
        return Some(Some(format!(
            "cannot fetch {base}: {detail}; started from the local {base}"
        )));
    }
    // An unwritten stamp only means the next new branch fetches again.
    let _ = crate::shared::state::change_json(file, |kept| {
        let mut next: Map<String, Value> = kept
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(_, at)| fresh(Some(at)))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        next.insert(key.clone(), json!(crate::shared::state::iso(now)));
        crate::shared::state::Change::<(), ()>::Next(Value::Object(next), ())
    });
    Some(None)
}

/// `readCache(stamps, Stamps, {})`: the stamps, `{}` with no file; one that does not read as a
/// record of strings is removed.
fn read_stamps(file: &Path) -> Option<Map<String, Value>> {
    let read = crate::shared::state::read_json(file);
    match read {
        Some(None) => Some(Map::new()),
        Some(Some(Value::Object(map))) if map.values().all(Value::is_string) => Some(map),
        _ => {
            let _ = std::fs::remove_file(file);
            Some(Map::new())
        }
    }
}

/// `fetchIfOnOrigin`: a branch only on origin, pushed since the last fetch, fetched first.
pub fn fetch_if_on_origin(repo: &str, stamps: &str, branch: &str) -> Option<()> {
    let tracking = format!("refs/remotes/origin/{branch}");
    if crate::git::command::git(repo, &["show-ref", "--verify", &tracking])?
        .is_ok_and(|out| !out.trim().is_empty())
    {
        return Some(());
    }
    let head = format!("refs/heads/{branch}");
    let listed =
        crate::git::command::git_within(repo, &["ls-remote", "--exit-code", "origin", &head], 10)
            .is_some_and(|r| r.is_ok());
    if listed {
        fetch_base(repo, stamps, &format!("origin/{branch}"))?;
    }
    Some(())
}
