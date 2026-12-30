//! A bounded graph of local documents at one commit or in the working tree.
use std::{collections::BTreeMap, io::Read, path::Path, process::Command};

use serde_json::Value;

use crate::cli::output::Failure;
use crate::projects::files::checked_file;
use crate::shared::{formats::yaml, hash::sha256, process::bytes_of};

const LIMIT: u64 = 8 << 20;
const INVALID: &str = "Choose JSON or YAML files within this repository. Remote references and symlinks are unsupported.";
const MISSING: &str =
    "Cannot read the local revision or specification. Check the repository, paths and commit.";
const BAD_REF: &str =
    "A local reference is invalid or unresolved. Check its file and JSON pointer.";

// Partial clones can otherwise fetch missing objects even on a read.
fn git(root: &str, args: &[&str]) -> Result<String, Failure> {
    let mut cmd = Command::new("git");
    cmd.args([
        "-C",
        root,
        "--no-replace-objects",
        "--literal-pathspecs",
        "-c",
        "core.fsmonitor=false",
    ])
    .args(args)
    .env_remove("GIT_DIR")
    .env_remove("GIT_WORK_TREE")
    .env_remove("GIT_INDEX_FILE")
    .env("GIT_NO_LAZY_FETCH", "1")
    .env("GIT_ALLOW_PROTOCOL", "")
    .env("GIT_TERMINAL_PROMPT", "0");
    bytes_of(&mut cmd, 5, None, LIMIT + 1)
        .flatten()
        .filter(|(ok, bytes)| *ok && bytes.len() <= LIMIT as usize)
        .and_then(|(_, bytes)| String::from_utf8(bytes).ok())
        .ok_or_else(|| Failure::usage(MISSING))
}

pub(super) fn repository(path: &str) -> Result<String, Failure> {
    let root = Path::new(path)
        .canonicalize()
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
        .filter(|_| Path::new(path).is_absolute())
        .ok_or_else(|| Failure::usage("Enter the absolute path to a local Git repository."))?;
    if git(&root, &["rev-parse", "--show-toplevel"])?.trim_end() != root {
        return Err(Failure::usage("Select the root of the Git checkout."));
    }
    Ok(root)
}

pub(super) fn pin(root: &str, rev: &str) -> Result<String, Failure> {
    if rev.is_empty()
        || rev.starts_with('-')
        || !rev
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._/~^".contains(&b))
    {
        return Err(Failure::usage("Enter a local branch, tag or commit."));
    }
    Ok(git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{rev}^{{commit}}"),
        ],
    )?
    .trim()
    .to_owned())
}

fn read(root: &str, path: &str, revision: Option<&str>) -> Result<String, Failure> {
    if let Some(commit) = revision {
        return git(root, &["cat-file", "blob", &format!("{commit}:{path}")]);
    }
    if !git(root, &["ls-files", "-u", "--", path])?.is_empty() {
        return Err(Failure::new(
            "conflict",
            "Resolve Git conflicts in the specification before reviewing.",
        ));
    }
    let file = checked_file(root, path)
        .and_then(Result::ok)
        .ok_or_else(|| Failure::usage(INVALID))?;
    let mut text = String::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(LIMIT + 1).read_to_string(&mut text))
        .map_err(|_| Failure::usage(MISSING))?;
    Ok(text)
}

fn target<'a>(from: &str, reference: &'a str) -> Result<(String, &'a str), Failure> {
    let (file, pointer) = reference.split_once('#').unwrap_or((reference, ""));
    if file.len() > 4096 || pointer.len() > 4096 {
        return Err(Failure::usage(INVALID));
    }
    if file.is_empty() {
        return Ok((from.to_owned(), pointer));
    }
    if file.starts_with('/') || file.contains([':', '\\', '?', '%']) {
        return Err(Failure::usage(INVALID));
    }
    let mut parts: Vec<_> = from.split('/').collect();
    parts.pop();
    for part in file.split('/') {
        match part {
            "." => (),
            ".." => {
                parts.pop().ok_or_else(|| Failure::usage(INVALID))?;
            }
            _ => parts.push(part),
        }
    }
    let name = parts.join("/");
    if name.len() > 4096 {
        return Err(Failure::usage(INVALID));
    }
    let name = git_path::port::relative_file_path(name).map_err(|_| Failure::usage(INVALID))?;
    Ok((name, pointer))
}

fn references<'a>(node: &'a Value, refs: &mut Vec<&'a str>) -> Result<(), Failure> {
    match node {
        Value::Object(map) => {
            for (key, value) in map {
                if key == "$ref" {
                    refs.push(value.as_str().ok_or_else(|| Failure::usage(BAD_REF))?);
                } else if !key.starts_with("x-")
                    && !matches!(key.as_str(), "example" | "examples" | "default" | "enum")
                {
                    references(value, refs)?;
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                references(item, refs)?;
            }
        }
        _ => (),
    }
    Ok(())
}

pub(super) struct Snapshot {
    pub files: BTreeMap<String, String>,
    documents: BTreeMap<String, Value>,
}

impl Snapshot {
    pub fn load(root: &str, spec: &str, revision: Option<&str>) -> Result<Self, Failure> {
        let mut snapshot = Self {
            files: BTreeMap::new(),
            documents: BTreeMap::new(),
        };
        let mut pending = vec![target("", spec)?.0];
        if pending[0] != spec || spec.is_empty() {
            return Err(Failure::usage(INVALID));
        }
        let mut total = 0;
        let mut pointers = Vec::new();
        while let Some(path) = pending.pop() {
            if snapshot.files.contains_key(&path) {
                continue;
            }
            if !path.ends_with(".json") && !path.ends_with(".yaml") && !path.ends_with(".yml") {
                return Err(Failure::usage(INVALID));
            }
            if snapshot.files.len() >= 64 {
                return Err(Failure::usage("Review at most 64 specification files."));
            }
            let raw = read(root, &path, revision)?;
            total += raw.len();
            if total > LIMIT as usize {
                return Err(Failure::usage("Review up to 8 MiB per specification."));
            }
            let text = raw.trim_start_matches('\u{feff}');
            let doc: Value = if path.ends_with(".json") {
                serde_json::from_str(text).ok()
            } else {
                yaml::parse(text)
            }
            .ok_or_else(|| {
                Failure::usage("Cannot parse a specification file. Check the JSON or YAML syntax.")
            })?;
            let mut refs = Vec::new();
            references(&doc, &mut refs)?;
            if refs.len() + pointers.len() > 4096 {
                return Err(Failure::usage("Review up to 4096 references."));
            }
            for reference in refs {
                let (name, pointer) = target(&path, reference)?;
                pending.push(name.clone());
                pointers.push((name, pointer.to_owned()));
            }
            snapshot.files.insert(path.clone(), sha256(raw.as_bytes()));
            snapshot.documents.insert(path, doc);
        }
        for (file, pointer) in pointers {
            snapshot.documents[&file]
                .pointer(&pointer)
                .ok_or_else(|| Failure::usage(BAD_REF))?;
        }
        Ok(snapshot)
    }

    pub fn document(&self, spec: &str) -> &Value {
        &self.documents[spec]
    }

    pub fn resolve<'a>(
        &'a self,
        from: &str,
        mut node: &'a Value,
    ) -> Result<(String, &'a Value), Failure> {
        let mut file = from.to_owned();
        for _ in 0..32 {
            let Some(reference) = node.get("$ref") else {
                return Ok((file, node));
            };
            if node.as_object().is_some_and(|map| {
                map.keys().any(|k| {
                    !matches!(k.as_str(), "$ref" | "description" | "summary")
                        && !k.starts_with("x-")
                })
            }) {
                return Err(Failure::usage(
                    "Move operation or schema fields beside a reference into its target before reviewing.",
                ));
            }
            let (name, pointer) = target(
                &file,
                reference.as_str().ok_or_else(|| Failure::usage(BAD_REF))?,
            )?;
            node = self
                .documents
                .get(&name)
                .and_then(|d| d.pointer(pointer))
                .ok_or_else(|| Failure::usage(BAD_REF))?;
            file = name;
        }
        Err(Failure::usage(
            "Check for circular or excessively deep operation references.",
        ))
    }
}
