//! Review a local contract before generating drafts or a private Markdown file.
mod artifacts;
mod drift;
mod snapshot;

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::api::checkout;
use crate::cli::{dispatch::Call, output::Failure};
use crate::profile::{config, context};
use crate::shared::{hash::sha256, state::create_atomic};
use snapshot::Snapshot;

#[derive(Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Action {
    #[default]
    Review,
    Export,
    Draft,
    Append,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    repository: String,
    spec: String,
    base: String,
    target: Option<String>,
    snapshot: Option<String>,
    #[serde(default)]
    action: Action,
    collection: Option<Vec<Endpoint>>,
    selected: Option<BTreeSet<String>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Endpoint {
    method: String,
    url: String,
}

#[derive(Serialize)]
struct Comparison<'a> {
    missing: BTreeSet<&'a str>,
    unmatched: usize,
}

fn compare<'a>(existing: &[Endpoint], routes: &'a drift::Routes) -> Comparison<'a> {
    let current = existing
        .iter()
        .filter_map(|row| {
            let url = row.url.split(['?', '#']).next()?;
            let path = if url.starts_with('/') {
                url.to_owned()
            } else if let Some((_, rest)) =
                url.strip_prefix("{{").and_then(|url| url.split_once("}}"))
            {
                rest.to_owned()
            } else {
                // Preserve braces in path variables, which URL parsing would percent-encode.
                let (_, host) = url.split_once("://")?;
                host.find('/')
                    .map_or("/", |start| &host[start..])
                    .to_owned()
            };
            Some(format!(
                "{} {}",
                row.method.to_ascii_uppercase(),
                path.replace("{{", "{").replace("}}", "}")
            ))
        })
        .collect::<BTreeSet<_>>();
    let missing = routes
        .keys()
        .filter(|label| !current.contains(*label))
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let unmatched = existing.len() - (routes.len() - missing.len());
    Comparison { missing, unmatched }
}

fn export(call: &Call, docs: &str) -> Result<PathBuf, Failure> {
    config::opened(call)?;
    let name = format!("api-reference-{}.md", sha256(docs.as_bytes()));
    let file = PathBuf::from(context::path_of(call, "root")).join(name);
    match create_atomic(&file, docs.as_bytes(), 0o600) {
        Some(true) => Ok(file),
        Some(false)
            if file
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() == docs.len() as u64)
                && std::fs::read(&file).is_ok_and(|b| b == docs.as_bytes()) =>
        {
            Ok(file)
        }
        Some(false) => Err(Failure::new(
            "conflict",
            "The previous export changed. Move it aside before exporting again.",
        )),
        None => Err(Failure::internal(
            "Could not create the private documentation file.",
        )),
    }
}

pub(super) fn run(call: &Call, input: &str) -> Result<(Value, String), Failure> {
    let input: Input = serde_json::from_str(input).map_err(|_| {
        Failure::usage(
            "Pipe JSON with repository, spec and base. Optionally supply a local target revision.",
        )
    })?;
    let root = checkout::repository(&input.repository)?;
    let base = checkout::pin(&root, &input.base)?;
    let target = input
        .target
        .as_deref()
        .map(|rev| checkout::pin(&root, rev))
        .transpose()?;
    let before = Snapshot::load(&root, &input.spec, Some(&base))?;
    let after = Snapshot::load(&root, &input.spec, target.as_deref())?;
    let mut lint = vec![];
    let previous = drift::operations(&before, &input.spec, &mut vec![])?;
    let current = drift::operations(&after, &input.spec, &mut lint)?;
    let comparison = input
        .collection
        .as_ref()
        .map(|rows| compare(rows, &current));
    let snapshot = sha256(
        json!([
            root,
            input.spec,
            base,
            target,
            before.files,
            after.files,
            input.collection
        ])
        .to_string()
        .as_bytes(),
    );
    if input.action != Action::Review && input.snapshot.as_ref() != Some(&snapshot) {
        return Err(Failure::new(
            "conflict",
            "The contract changed or has no review. Review it again before generating.",
        ));
    }
    let breaking = drift::breaking(&previous, &current);
    let added = current
        .keys()
        .filter(|key| !previous.contains_key(*key))
        .collect::<Vec<_>>();
    let (mut draft, docs, sdk) = artifacts::generate(&current)?;
    if input.action == Action::Append {
        let diff = comparison
            .as_ref()
            .filter(|diff| !diff.missing.is_empty())
            .ok_or_else(|| Failure::usage("Choose a collection with missing routes."))?;
        if let Some(selected) = input.selected {
            if selected.is_empty()
                || selected
                    .iter()
                    .any(|route| !diff.missing.contains(route.as_str()))
            {
                return Err(Failure::usage(
                    "Select missing operations from this review.",
                ));
            }
            draft
                .requests
                .retain(|request| selected.contains(&request.name));
        } else {
            draft
                .requests
                .retain(|request| diff.missing.contains(request.name.as_str()));
        }
    } else if input.selected.is_some() {
        return Err(Failure::usage(
            "Only append accepts a selection of missing operations.",
        ));
    }
    let exported = if input.action == Action::Export {
        Some(export(call, &docs)?)
    } else {
        None
    };
    let text = match &exported {
        Some(file) => format!("Exported private documentation to {}", file.display()),
        None => format!(
            "{} operations, {} breaking changes, {} lint findings.\n{}",
            current.len(),
            breaking.len(),
            lint.len(),
            breaking.join("\n")
        ),
    };
    let data = json!({
        "base":base,"target":target,"snapshot":snapshot,"files":after.files.len(),
        "changed":before.files != after.files,"breaking":breaking,"added":added,"lint":lint,
        "comparison":comparison,"operations":current.keys().collect::<Vec<_>>(),
        "docs":docs,"sdk":sdk,"exported":exported,
        "draft":matches!(input.action,Action::Draft | Action::Append).then_some(draft),
    });
    Ok((data, text))
}
