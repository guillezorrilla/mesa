//! The files of one import by path, so a definition can name another. Only files the person chose
//! are here: a link to anything else stays unread.
use super::batch::{Member, TOTAL};
use super::{Value, document};
use crate::api::contract::target;
use serde_json::{Map, json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Where the other documents stand in the joined one.
const INSIDE: &str = "x-mesa-files";

#[derive(Default)]
pub(super) struct Files {
    /// None for a path that two files share.
    texts: BTreeMap<String, Option<String>>,
    used: RefCell<HashMap<String, String>>,
    /// How much was joined for the whole import, as many files could each take in all the others.
    joined: Cell<usize>,
}

impl Files {
    pub fn new(members: &[Member]) -> Self {
        let mut texts = BTreeMap::new();
        for (file, text) in members {
            if let Ok(text) = text {
                texts
                    .entry(file.clone())
                    .and_modify(|slot| *slot = None)
                    .or_insert_with(|| Some(text.clone()));
            }
        }
        Self {
            texts,
            used: RefCell::default(),
            joined: Cell::default(),
        }
    }

    pub fn all(&self) -> impl Iterator<Item = (&str, &str)> {
        self.texts
            .iter()
            .filter_map(|(file, text)| Some((file.as_str(), text.as_deref()?)))
    }

    /// The file `from` names, relative to its own folder.
    pub fn find(&self, from: &str, name: &str) -> Option<(String, &str)> {
        let (path, _) = target(from, name).ok()?;
        let text = self.texts.get(&path)?.as_deref()?;
        if path != from {
            let mut used = self.used.borrow_mut();
            used.entry(path.clone()).or_insert_with(|| from.into());
        }
        Some((path, text))
    }

    /// Which file used this one.
    pub fn user(&self, file: &str) -> Option<String> {
        self.used.borrow().get(file).cloned()
    }

    /// The document with every chosen file it refers to inside it, so one resolver follows them all.
    pub fn joined(&self, doc: &Value, file: &str) -> Value {
        let mut doc = doc.clone();
        let mut pending = vec![];
        self.rebase(&mut doc, file, file, &mut pending);
        let mut inside = Map::new();
        let mut seen = HashSet::new();
        while let Some(path) = pending.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            let text = self.texts.get(&path).and_then(Option::as_deref);
            let bytes = self.joined.get() + text.map_or(0, str::len);
            let text = text.filter(|_| bytes <= 4 * TOTAL);
            self.joined.set(bytes);
            let Some((mut part, _)) = text.and_then(|text| document(text).ok()) else {
                // Nothing took it in: its reference stays open, and its own row says why.
                self.used.borrow_mut().remove(&path);
                continue;
            };
            self.rebase(&mut part, &path, file, &mut pending);
            inside.insert(path, part);
        }
        if !inside.is_empty() {
            doc[INSIDE] = Value::Object(inside);
        }
        doc
    }

    /// Point each reference of `file` at the same place in the joined document.
    fn rebase(&self, node: &mut Value, file: &str, entry: &str, pending: &mut Vec<String>) {
        match node {
            Value::Object(fields) => {
                for (key, value) in fields {
                    let Some(reference) = value.as_str().filter(|_| key == "$ref") else {
                        self.rebase(value, file, entry, pending);
                        continue;
                    };
                    let (name, pointer) = reference.split_once('#').unwrap_or((reference, ""));
                    let path = if name.is_empty() {
                        file.to_owned()
                    } else {
                        match self.find(file, name) {
                            Some((path, _)) => path,
                            None => continue,
                        }
                    };
                    *value = if path == entry {
                        json!(format!("#{pointer}"))
                    } else {
                        let key = path.replace('~', "~0").replace('/', "~1");
                        json!(format!("#/{INSIDE}/{key}{pointer}"))
                    };
                    if path != entry {
                        pending.push(path);
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.rebase(item, file, entry, pending);
                }
            }
            _ => {}
        }
    }
}
