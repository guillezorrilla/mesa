//! What a path under the home folder is inside a git repository.

use crate::profile::moves::item::Shelf;

/// The folder of the repository `shelf` is in, and its path in that one's `.git`; of one inside another, of the
/// outer.
pub(in crate::profile::moves::machine) fn split(shelf: &Shelf) -> Option<(&str, &str)> {
    match shelf {
        Shelf::Home(path) => path.split_once("/.git/"),
        _ => None,
    }
}

/// What git writes in a repository when someone only looks at it.
pub(in crate::profile::moves::machine) fn passing(path: &str) -> bool {
    let Some((_, own)) = path.rsplit_once("/.git/") else {
        return false;
    };
    let worktree = own
        .strip_prefix("worktrees/")
        .and_then(|own| own.split_once('/'));
    let own = worktree.map_or(own, |(_, own)| own);
    ["index", "FETCH_HEAD", "ORIG_HEAD", "gc.log"].contains(&own)
}

/// Whether git writes `shelf` when someone only looks at the repository.
pub(in crate::profile::moves::machine) fn looked_at(shelf: &Shelf) -> bool {
    matches!(shelf, Shelf::Home(path) if passing(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_at_a_repository_is_no_change() {
        for path in ["src/tide/.git/index", "tide/.git/worktrees/kelp/index"] {
            assert!(passing(path), "{path}");
        }
        for path in [
            "src/tide/index",
            "tide/.git/refs/heads/index",
            "tide/.git/HEAD",
        ] {
            assert!(!passing(path), "{path}");
        }
    }
}
