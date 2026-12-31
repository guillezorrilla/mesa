//! The other files of a RAML definition: what `!include` puts in place, and the libraries it uses.
use super::super::{EXPANSION_LIMIT, Object, Value, document, json};
use super::types::entries;
use crate::api::import::linked::Files;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Stands for `!include ` while the text is parsed, as YAML knows no such tag.
const MARK: &str = "include::";
const SECTIONS: [&str; 5] = [
    "types",
    "schemas",
    "traits",
    "resourceTypes",
    "securitySchemes",
];

pub(super) struct Includes<'a> {
    pub files: &'a Files,
    /// Something named is not among the files, repeats itself or adds up to too much.
    pub skipped: bool,
    bytes: usize,
    /// Each library once, by its path: the name it goes by and what it declares. A part of a
    /// library may use that library.
    libraries: BTreeMap<String, (String, Value)>,
}

fn marked(source: &str) -> String {
    let mut parts = source.split("!include");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str(MARK);
        out.push_str(part.trim_start_matches([' ', '\t']));
    }
    out
}

impl<'a> Includes<'a> {
    pub fn new(files: &'a Files) -> Self {
        Self {
            files,
            skipped: false,
            bytes: 0,
            libraries: BTreeMap::new(),
        }
    }

    pub fn load(&mut self, source: &str, file: &str) -> Result<Value, String> {
        let mut doc = self.read(source, &mut vec![file.to_owned()])?;
        for (name, library) in self.libraries.values() {
            for section in SECTIONS {
                let added = entries(&library[section]);
                if added.is_empty() {
                    continue;
                }
                let mut all: Object = entries(&doc[section])
                    .into_iter()
                    .map(|(name, node)| (name.clone(), node.clone()))
                    .collect();
                for (own, node) in added {
                    all.insert(format!("{name}.{own}"), node.clone());
                }
                doc[section] = Value::Object(all);
            }
        }
        Ok(doc)
    }

    /// The document of the last file in `trail`, with its includes in place and the names it takes
    /// from libraries changed to the ones those go by.
    fn read(&mut self, source: &str, trail: &mut Vec<String>) -> Result<Value, String> {
        let (mut doc, _) = document(&marked(source))?;
        self.fill(&mut doc, trail);
        let from = trail.last().cloned().unwrap_or_default();
        let mut names = HashMap::new();
        for (alias, path) in entries(&doc["uses"]) {
            match path
                .as_str()
                .and_then(|path| self.library(alias, path, &from))
            {
                Some(name) => {
                    names.insert(alias.clone(), name);
                }
                None => self.skipped = true,
            }
        }
        Ok(renamed(&doc, &|word| {
            let (alias, own) = word.split_once('.')?;
            Some(format!("{}.{own}", names.get(alias)?))
        }))
    }

    /// The name the library at `path` goes by, reading it when it is new.
    fn library(&mut self, alias: &str, path: &str, from: &str) -> Option<String> {
        let (path, text) = self.files.find(from, path)?;
        if let Some((name, _)) = self.libraries.get(&path) {
            return Some(name.clone());
        }
        self.count(text)?;
        let taken = |name: &str| self.libraries.values().any(|(other, _)| other == name);
        let name = (1..)
            .map(|n| {
                if n == 1 {
                    alias.to_owned()
                } else {
                    format!("{alias}{n}")
                }
            })
            .find(|name| !taken(name))?;
        self.libraries
            .insert(path.clone(), (name.clone(), Value::Null));
        let Ok(library) = self.read(text, &mut vec![path.clone()]) else {
            self.skipped = true;
            return Some(name);
        };
        let own: HashSet<&str> = SECTIONS
            .iter()
            .flat_map(|section| entries(&library[*section]))
            .map(|(name, _)| name.as_str())
            .collect();
        let library = renamed(&library, &|word| {
            own.contains(word).then(|| format!("{name}.{word}"))
        });
        self.libraries.insert(path, (name.clone(), library));
        Some(name)
    }

    fn count(&mut self, text: &str) -> Option<()> {
        self.bytes = self.bytes.saturating_add(text.len());
        (self.bytes <= EXPANSION_LIMIT).then_some(())
    }

    /// A chosen file by the name another gives it: YAML as a value, anything else as its text.
    fn other(&mut self, name: &str, trail: &mut Vec<String>) -> Option<Value> {
        let from = trail.last()?.clone();
        let (path, text) = self.files.find(&from, name)?;
        self.count(text)?;
        if trail.contains(&path) || text.starts_with('<') {
            return None;
        }
        let structured = [".raml", ".yaml", ".yml"]
            .iter()
            .any(|end| path.to_ascii_lowercase().ends_with(end));
        if !structured {
            return Some(json!(text));
        }
        trail.push(path);
        let read = self.read(text, trail).ok();
        trail.pop();
        read
    }

    fn fill(&mut self, node: &mut Value, trail: &mut Vec<String>) {
        match node {
            Value::String(text) => {
                if let Some(name) = text.strip_prefix(MARK).map(str::to_owned) {
                    let found = self.other(&name, trail);
                    self.skipped |= found.is_none();
                    *node = found.unwrap_or_default();
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|item| self.fill(item, trail)),
            Value::Object(fields) => fields.values_mut().for_each(|v| self.fill(v, trail)),
            _ => {}
        }
    }
}

/// What a name is called instead, if anything.
type Rename<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Text that names nothing.
const PROSE: [&str; 9] = [
    "description",
    "displayName",
    "example",
    "examples",
    "default",
    "enum",
    "pattern",
    "title",
    "documentation",
];

fn renamed(node: &Value, name: Rename<'_>) -> Value {
    match node {
        // A JSON schema, or a parameter that is filled in later.
        Value::String(text) if text.contains(['{', '<']) => node.clone(),
        Value::String(text) => {
            let mut out = String::new();
            for part in text.split_inclusive(|c| "|[](), ?".contains(c)) {
                let word = part.trim_end_matches(|c| "|[](), ?".contains(c));
                match name(word) {
                    Some(name) => {
                        out.push_str(&name);
                        out.push_str(&part[word.len()..]);
                    }
                    None => out.push_str(part),
                }
            }
            json!(out)
        }
        Value::Array(items) => items.iter().map(|item| renamed(item, name)).collect(),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| {
                let value = match (key.as_str(), value) {
                    (key, _) if PROSE.contains(&key) => value.clone(),
                    // `is: [paged: {limit: 9}]` and `type: {fleet: {port: Kelp}}` name one as a key.
                    ("is" | "type" | "securedBy", Value::Object(_) | Value::Array(_)) => {
                        keyed(value, name)
                    }
                    _ => renamed(value, name),
                };
                (key.clone(), value)
            })
            .collect(),
        other => other.clone(),
    }
}

fn keyed(node: &Value, name: Rename<'_>) -> Value {
    match node {
        Value::Array(items) => items.iter().map(|item| keyed(item, name)).collect(),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| (name(key).unwrap_or_else(|| key.clone()), value.clone()))
            .collect(),
        other => renamed(other, name),
    }
}
