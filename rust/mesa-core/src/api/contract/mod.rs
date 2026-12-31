//! Review pinned local contracts before generation or a guarded checkout edit.
mod artifacts;
mod client;
mod drift;
mod edit;
mod expect;
mod native;
mod reference;
mod response;
mod snapshot;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::api::checkout;
use crate::cli::{dispatch::Call, output::Failure};
use crate::profile::{config, context};
use crate::shared::{hash::sha256, state::create_atomic};
pub(super) use expect::{Promise, Target, expect, operation, same_path};
use snapshot::Snapshot;
pub(super) use snapshot::target;

#[derive(Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Action {
    #[default]
    Review,
    Export,
    ExportHtml,
    ExportSdk,
    ExportCli,
    Draft,
    Append,
    CreateRequest,
    ChangeMethod,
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
    native: Option<String>,
    operation: Option<String>,
    method: Option<String>,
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
            // Postman writes a path variable as :name or {{name}}, OpenAPI as {name}.
            let path = path
                .split('/')
                .map(|part| match part.strip_prefix(':') {
                    Some(name) => format!("{{{name}}}"),
                    None => part.replace("{{", "{").replace("}}", "}"),
                })
                .collect::<Vec<_>>()
                .join("/");
            Some(format!("{} {path}", row.method.to_ascii_uppercase()))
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

fn export(call: &Call, docs: &str, extension: &str) -> Result<PathBuf, Failure> {
    config::opened(call)?;
    let name = format!("api-reference-{}.{extension}", sha256(docs.as_bytes()));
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
        None => Err(Failure::internal("Could not create the private export.")),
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
    let native = input
        .native
        .as_deref()
        .map(|folder| native::load(&root, folder, target.as_deref()))
        .transpose()?;
    if native.is_some() && input.collection.is_some() {
        return Err(Failure::usage(
            "Compare one v3 folder or one workspace collection.",
        ));
    }
    let comparison = native
        .as_ref()
        .map(|c| &c.requests)
        .or(input.collection.as_ref())
        .map(|rows| compare(rows, &current));
    let branch = if target.is_none() {
        Some((
            checkout::git(&root, &["rev-parse", "--abbrev-ref", "HEAD"])?,
            checkout::pin(&root, "HEAD")?,
        ))
    } else {
        None
    };
    let snapshot = sha256(
        json!([
            root,
            input.spec,
            base,
            target,
            before.files,
            after.files,
            input.collection,
            branch,
            input.native,
            native.as_ref().map(|c| &c.files)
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
    let breaking = drift::breaking(&previous, &current, &mut lint);
    let added = current
        .keys()
        .filter(|key| !previous.contains_key(*key))
        .collect::<Vec<_>>();
    let artifacts::Artifacts {
        mut draft,
        docs,
        html,
        sdk,
        cli,
    } = artifacts::generate(&current, after.document(&input.spec))?;
    if input.action == Action::Append && native.is_none() {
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
    } else if input.selected.is_some() || input.action == Action::Append {
        return Err(Failure::usage(
            "Only append accepts a selection of missing operations.",
        ));
    }
    let written = match input.action {
        Action::CreateRequest | Action::ChangeMethod if target.is_some() => {
            return Err(Failure::usage("Choose the working tree to edit files."));
        }
        Action::CreateRequest => {
            let collection = native
                .as_ref()
                .ok_or_else(|| Failure::usage("Choose a v3 folder."))?;
            let request = draft
                .requests
                .iter()
                .find(|r| {
                    Some(&r.name) == input.operation.as_ref()
                        && comparison
                            .as_ref()
                            .is_some_and(|diff| diff.missing.contains(r.name.as_str()))
                })
                .ok_or_else(|| Failure::usage("Choose a missing operation."))?;
            Some(collection.create(&root, request)?)
        }
        Action::ChangeMethod => Some(edit::change(
            &root,
            &after,
            &current,
            input.operation.as_deref().unwrap_or_default(),
            input.method.as_deref().unwrap_or_default(),
        )?),
        _ => None,
    };
    if let Some(path) = written {
        return Ok((
            json!({"written":path}),
            format!("Saved {path}. Review again to refresh generated output."),
        ));
    }
    let exported = match input.action {
        Action::Export => Some(export(call, &docs, "md")?),
        Action::ExportHtml => Some(export(call, &html, "html")?),
        Action::ExportSdk => Some(export(call, &sdk, "mjs")?),
        Action::ExportCli => Some(export(call, &cli, "mjs")?),
        _ => None,
    };
    let text = match &exported {
        Some(file) => format!("Exported private file to {}", file.display()),
        None => format!(
            "{} operations, {} breaking changes, {} lint findings.\n{}",
            current.len(),
            breaking.len(),
            lint.len(),
            breaking.join("\n")
        ),
    };
    let sources = current
        .iter()
        .map(|(key, op)| (key, &op.origin.0))
        .collect::<BTreeMap<_, _>>();
    let templates = draft
        .requests
        .iter()
        .map(|r| (&r.name, &r.url))
        .collect::<BTreeMap<_, _>>();
    let data = json!({
        "base":base,"target":target,"snapshot":snapshot,"files":after.files.len(),
        "changed":before.files != after.files,"breaking":breaking,"added":added,"lint":lint,
        "comparison":comparison,"operations":current.keys().collect::<Vec<_>>(),
        "docs":docs,"html":html,"sdk":sdk,"cli":cli,"sources":sources,"templates":templates,"exported":exported,
        "draft":matches!(input.action,Action::Draft | Action::Append).then_some(draft),
    });
    Ok((data, text))
}
