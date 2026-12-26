//! What a move does with one item, for what the target has in its place and what an earlier run put there.

use super::item::Item;
use super::journal::Kept;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Place,
    /// The original changed since an earlier run put it there.
    Renew,
    /// It is there: put by an earlier run, or the target's own and the same.
    There,
    /// The copy of an earlier run, and what the target made of it since is the target's.
    Left,
}

impl Step {
    /// Whether the copy writes the item.
    pub fn sends(self) -> bool {
        matches!(self, Step::Place | Step::Renew)
    }
}

/// What to do with `item` when the target has `there` and an earlier run `before`; none when another
/// thing is there.
pub(super) fn step(item: &Item, there: Option<&str>, before: Option<&Kept>) -> Option<Step> {
    let Some(there) = there else {
        return Some(Step::Place);
    };
    let before = before.filter(|b| b.ours);
    match before {
        _ if there == item.becomes => Some(Step::There),
        // One that was cut off before it was checked may have found another thing there.
        Some(before) if before.was == item.was && (before.checked || there == before.becomes) => {
            Some(Step::Left)
        }
        Some(before) if there == before.becomes || before.over.iter().any(|over| over == there) => {
            Some(Step::Renew)
        }
        _ if item.shelf.merges() => Some(Step::Place),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::moves::item::Shelf;
    use crate::profile::moves::key::Key;

    #[test]
    fn a_step_never_writes_over_what_the_target_has() {
        let item = |was: &str, becomes: &str| Item {
            shelf: Shelf::Vault("wiki/a.md".into()),
            was: was.into(),
            becomes: becomes.into(),
            next: None,
            source: None,
        };
        let kept = |was: &str, becomes: &str, ours| Kept {
            unit: Key::new("note", "wiki/a.md"),
            title: "a".into(),
            shelf: Shelf::Vault("wiki/a.md".into()),
            was: was.into(),
            becomes: becomes.into(),
            ours,
            over: Vec::new(),
            checked: true,
        };
        assert_eq!(step(&item("1", "1"), None, None), Some(Step::Place));
        assert_eq!(step(&item("1", "1"), Some("1"), None), Some(Step::There));
        assert_eq!(step(&item("1", "1"), Some("x"), None), None);
        let ours = kept("1", "1", true);
        // Only the original changed, only the copy did, and both.
        assert_eq!(
            step(&item("2", "2"), Some("1"), Some(&ours)),
            Some(Step::Renew)
        );
        assert_eq!(
            step(&item("1", "1"), Some("x"), Some(&ours)),
            Some(Step::Left)
        );
        assert_eq!(step(&item("2", "2"), Some("x"), Some(&ours)), None);
        // Cut off while it renewed, and before it placed what someone else then put there.
        let mut cut = kept("2", "2", true);
        cut.checked = false;
        cut.over = vec!["1".into()];
        assert_eq!(
            step(&item("2", "2"), Some("1"), Some(&cut)),
            Some(Step::Renew)
        );
        assert_eq!(step(&item("2", "2"), Some("x"), Some(&cut)), None);
        let theirs = kept("1", "1", false);
        assert_eq!(step(&item("2", "2"), Some("1"), Some(&theirs)), None);
    }
}
