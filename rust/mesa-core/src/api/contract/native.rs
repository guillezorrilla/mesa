//! Native Git v3 keeps each HTTP request in its own YAML file.
use super::Endpoint;
use crate::api::{Request, checkout};
use crate::cli::output::Failure;
use crate::projects::files::{Want, checked};
use crate::shared::{formats::yaml, hash::sha256, state::create_atomic};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(super) struct Collection {
    folder: String,
    bytes: usize,
    pub files: BTreeMap<String, String>,
    pub requests: Vec<Endpoint>,
}

fn check_add(files: usize, bytes: usize, added: usize) -> Result<(), Failure> {
    if files >= 128 {
        return Err(Failure::usage(
            "Review at most 128 v3 request and definition files.",
        ));
    }
    if bytes + added > checkout::LIMIT as usize {
        return Err(Failure::usage("Review up to 8 MiB of collection YAML."));
    }
    Ok(())
}

pub(super) fn load(
    root: &str,
    folder: &str,
    revision: Option<&str>,
) -> Result<Collection, Failure> {
    let invalid = || Failure::usage("Choose a local v3 collection folder with valid request YAML.");
    git_path::port::relative_file_path(folder.to_owned()).map_err(|_| invalid())?;
    let mut deleted = String::new();
    let listing = if let Some(commit) = revision {
        checkout::git(
            root,
            &["ls-tree", "-rz", "--name-only", commit, "--", folder],
        )?
    } else {
        checked(root, folder, Want::Folder)
            .and_then(Result::ok)
            .ok_or_else(invalid)?;
        if !checkout::git(root, &["ls-files", "-u", "--", folder])?.is_empty() {
            return Err(Failure::new(
                "conflict",
                "Resolve collection conflicts in Git and review again.",
            ));
        }
        deleted = checkout::git(root, &["ls-files", "-z", "--deleted", "--", folder])?;
        checkout::git(
            root,
            &["ls-files", "-z", "--cached", "--others", "--", folder],
        )?
    };
    let deleted = deleted.split_terminator('\0').collect::<BTreeSet<_>>();
    let mut files = BTreeMap::new();
    let mut requests = vec![];
    let mut total = 0;
    for path in listing.split_terminator('\0') {
        if !path.ends_with(".request.yaml") && !path.ends_with("/.resources/definition.yaml") {
            continue;
        }
        if deleted.contains(path) {
            continue;
        }
        let raw = checkout::read(root, path, revision)?;
        check_add(files.len(), total, raw.len())?;
        total += raw.len();
        let doc = yaml::parse(&raw).ok_or_else(invalid)?;
        files.insert(path.to_owned(), sha256(raw.as_bytes()));
        let kind = doc["$kind"].as_str().ok_or_else(invalid)?;
        if let Some(parent) = path.strip_suffix("/.resources/definition.yaml") {
            if kind != "collection" && (parent == folder || kind != "folder") {
                return Err(invalid());
            }
        } else if kind == "http-request" {
            requests.push(Endpoint {
                method: doc["method"].as_str().ok_or_else(invalid)?.to_owned(),
                url: doc["url"].as_str().ok_or_else(invalid)?.to_owned(),
            });
        }
    }
    if files.is_empty() && revision.is_some() {
        return Err(invalid());
    }
    Ok(Collection {
        folder: folder.to_owned(),
        bytes: total,
        files,
        requests,
    })
}

impl Collection {
    pub(super) fn create(&self, root: &str, request: &Request) -> Result<String, Failure> {
        // Only generated routes reach here, never inherited auth, scripts or local variables.
        let text = format!(
            "$kind: http-request\nname: '{}'\nmethod: {}\nurl: '{}'\n",
            request.name, request.method, request.url
        );
        check_add(self.files.len(), self.bytes, text.len())?;
        let folder = &self.folder;
        let path = format!(
            "{folder}/mesa-{}.request.yaml",
            &sha256(request.name.as_bytes())[..16]
        );
        checkout::require_untracked(root, &path)?;
        let conflict = || {
            Failure::new(
                "conflict",
                "The request file already exists or its location is unsafe. Review the collection again.",
            )
        };
        let file = checked(root, &path, Want::New)
            .and_then(Result::ok)
            .ok_or_else(conflict)?;
        match create_atomic(Path::new(&file), text.as_bytes(), 0o600) {
            Some(true) => Ok(path),
            Some(false) => Err(conflict()),
            None => Err(Failure::internal("Could not create the v3 request.")),
        }
    }
}

#[test]
fn api_contract_drift_v3_limits_include_the_new_file() {
    let limit = checkout::LIMIT as usize;
    assert!(check_add(127, limit - 50, 50).is_ok());
    assert!(check_add(128, 0, 50).is_err());
    assert!(check_add(1, limit - 49, 50).is_err());
}
