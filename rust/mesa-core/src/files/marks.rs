//! What git says of a checkout's files, read once for a whole listing: each file's change, what is
//! ignored, the folders that hold a change, and the files that are gone from the disk.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value;

use crate::cli::output::Failure;

#[derive(Default)]
pub struct Marks {
    /// Each changed path's row of git status, as `mesa git status` gives it.
    changes: HashMap<String, Value>,
    /// Ignored files, and folders ignored whole.
    ignored: HashSet<String>,
    /// Folders with a change somewhere below them.
    holding: HashSet<String>,
    /// The deleted files and the folders on the way to them, by the folder they are in.
    gone: HashMap<String, BTreeMap<String, bool>>,
}

impl Marks {
    pub fn read(root: &str) -> Result<Marks, Failure> {
        // No optional lock: writing the index would wake the app's own watch of it.
        let args = [
            "--no-optional-locks",
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignored=matching",
        ];
        let ran = crate::git::command::command(root, &args, 15)?;
        if !ran.ok {
            let why = ran.detail().unwrap_or_default();
            return Err(Failure::usage(format!("cannot read Git status: {why}")));
        }
        Ok(Marks::of(crate::git::command::changes(&ran.stdout)))
    }

    fn of(changes: Vec<Value>) -> Marks {
        let mut marks = Marks::default();
        for change in changes {
            let path = change["path"].as_str().unwrap_or_default();
            let path = path.trim_end_matches('/').to_owned();
            if change["index"] == "!" {
                marks.ignored.insert(path);
                continue;
            }
            let deleted = status_of(&change) == "deleted";
            let mut at = path.as_str();
            let mut folder = false;
            while !at.is_empty() {
                let (parent, name) = at.rsplit_once('/').unwrap_or(("", at));
                if deleted {
                    let there = marks.gone.entry(parent.to_owned()).or_default();
                    there.insert(name.to_owned(), folder);
                }
                marks.holding.insert(parent.to_owned());
                (at, folder) = (parent, true);
            }
            // Deleted in the index and back as untracked: git's second row is what is on the disk.
            marks.changes.insert(path, change);
        }
        marks
    }

    pub fn change(&self, path: &str) -> Option<&Value> {
        self.changes.get(path)
    }

    /// Whether `path` is ignored, by itself or with a folder it is in.
    pub fn ignored(&self, path: &str) -> bool {
        let ends = path.match_indices('/').map(|(at, _)| at);
        ends.chain([path.len()])
            .any(|end| self.ignored.contains(&path[..end]))
    }

    /// Whether a change is below folder `path`, or is the folder itself (a submodule).
    pub fn holds(&self, path: &str) -> bool {
        self.holding.contains(path) || self.changes.contains_key(path)
    }

    /// The names deleted from `folder`, each with whether it was a folder.
    pub fn gone(&self, folder: &str) -> impl Iterator<Item = (&String, bool)> {
        let there = self.gone.get(folder).into_iter().flatten();
        there.map(|(name, folder)| (name, *folder))
    }
}

/// Each status and its letter.
const LETTERS: [(&str, char); 6] = [
    ("modified", 'M'),
    ("added", 'A'),
    ("untracked", 'U'),
    ("deleted", 'D'),
    ("conflicted", '!'),
    ("ignored", 'i'),
];

/// `status`'s letter, a space for a file with none.
pub fn letter_of(status: &str) -> char {
    let found = LETTERS.iter().find(|(name, _)| *name == status);
    found.map_or(' ', |(_, letter)| *letter)
}

pub fn status_named(letter: char) -> Option<&'static str> {
    let found = LETTERS.iter().find(|(_, own)| *own == letter);
    found.map(|(name, _)| *name)
}

/// A change in one word; a rename or a copy is the new path added.
pub fn status_of(change: &Value) -> &'static str {
    let column = |name: &str| change[name].as_str().unwrap_or(" ").to_owned();
    match (column("index").as_str(), column("workingTree").as_str()) {
        _ if change["conflicted"] == true => "conflicted",
        ("?", _) => "untracked",
        (_, "D") | ("D", _) => "deleted",
        ("A" | "R" | "C", _) | (_, "A" | "R" | "C") => "added",
        _ => "modified",
    }
}
