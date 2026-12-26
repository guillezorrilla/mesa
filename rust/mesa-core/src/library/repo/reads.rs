//! Reads shared only while checking signed versions after a fetch. A miss, including a batch that
//! does not fit or read in full, goes through the ordinary git command.
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;

use super::{APPROVED, Entry, MAIN, MARKS, ROLES, Repo, log::Commit};

#[derive(Default)]
pub(crate) struct Reads {
    refs: OnceCell<String>,
    history: OnceCell<Vec<Commit>>,
    objects: OnceCell<HashMap<String, Vec<u8>>>,
    trees: RefCell<Vec<(String, Vec<Entry>)>>,
}

impl Reads {
    pub(super) fn tree(&self, commit: &str) -> Option<Vec<Entry>> {
        let trees = self.trees.borrow();
        Some(trees.iter().find(|(id, _)| id == commit)?.1.clone())
    }

    pub(super) fn keep(&self, commit: &str, tree: &[Entry]) {
        // The proposal, the approver's scope and the ledger all compare the same two trees.
        let mut trees = self.trees.borrow_mut();
        trees.truncate(1);
        trees.insert(0, (commit.into(), tree.to_vec()));
    }
}

impl Repo {
    pub fn checking(&self) -> Repo {
        Repo {
            dir: self.dir.clone(),
            way: self.way,
            reads: Some(Box::default()),
        }
    }

    pub(super) fn mark_refs(&self) -> Cow<'_, str> {
        let read = || {
            self.text(&["for-each-ref", "--format=%(objectname) %(refname)", MARKS])
                .unwrap_or_default()
        };
        match &self.reads {
            Some(reads) => Cow::Borrowed(reads.refs.get_or_init(read)),
            None => Cow::Owned(read()),
        }
    }

    /// Newest first. Only a straight line proves ancestry and the exact range between two commits.
    pub(super) fn history(&self) -> Option<&[Commit]> {
        let reads = self.reads.as_ref()?;
        Some(reads.history.get_or_init(|| {
            let log = self.recent().unwrap_or_default();
            if log
                .windows(2)
                .all(|pair| pair[0].parents.as_slice() == std::slice::from_ref(&pair[1].id))
            {
                log
            } else {
                Vec::new()
            }
        }))
    }

    pub(super) fn history_to(&self, to: &str) -> Option<&[Commit]> {
        let history = self.history()?;
        if to == MAIN {
            return Some(history);
        }
        let index = history.iter().position(|c| c.id == to)?;
        Some(&history[index..])
    }

    pub fn tag(&self, object: &str) -> Option<String> {
        String::from_utf8(self.object("tag", object)?).ok()
    }

    pub(super) fn commit_bytes(&self, commit: &str) -> Option<Vec<u8>> {
        self.object("commit", commit)
    }

    fn object(&self, kind: &str, id: &str) -> Option<Vec<u8>> {
        if let Some(reads) = &self.reads {
            let objects = reads
                .objects
                .get_or_init(|| self.batch().unwrap_or_default());
            if let Some(bytes) = objects.get(&format!("{id} {kind}")) {
                return Some(bytes.clone());
            }
        }
        self.bytes(&["cat-file", kind, id], None)
    }

    fn batch(&self) -> Option<HashMap<String, Vec<u8>>> {
        let mut wanted = Vec::new();
        for kind in [APPROVED, ROLES] {
            wanted.extend(self.marks(kind).into_iter().map(|(_, id)| (id, "tag")));
        }
        wanted.extend(self.history()?.iter().map(|c| (c.id.clone(), "commit")));
        let input: String = wanted.iter().map(|(id, _)| format!("{id}\n")).collect();
        let out = self.limited(&["cat-file", "--batch"], Some(&input), 8 << 20)?;
        let mut rest = out.as_slice();
        let mut objects = HashMap::new();
        for (id, kind) in wanted {
            let key = format!("{id} {kind}");
            let header = rest.strip_prefix(key.as_bytes())?.strip_prefix(b" ")?;
            let end = header.iter().position(|b| *b == b'\n')?;
            let size = std::str::from_utf8(&header[..end]).ok()?.parse().ok()?;
            let (body, after) = header[end + 1..].split_at_checked(size)?;
            rest = after.strip_prefix(b"\n")?;
            objects.insert(key, body.to_vec());
        }
        rest.is_empty().then_some(objects)
    }
}
