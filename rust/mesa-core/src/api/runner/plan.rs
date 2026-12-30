//! A run covers a subtree or an explicit selection. Paths use source indexes,
//! so errors can identify an item without quoting a name, URL or script.
use super::dataset::Dataset;
use crate::api::{Check, Collection, Mode, Pair, Request, model::scripted};
use crate::cli::output::Failure;
use crate::shared::text::js_regex::JsRegex;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Plan {
    pub collection: Collection,
    #[serde(default)]
    pub variables: Vec<Pair>,
    folder: Option<String>,
    order: Option<Vec<String>>,
    #[serde(default, deserialize_with = "selection")]
    selection: Option<Vec<String>>,
    pub dataset: Option<Dataset>,
    /// Steps of an earlier report to send again, with those that supply their values.
    pub retry: Option<Vec<super::pass::Retry>>,
    pub load: Option<super::load::Load>,
    #[serde(default)]
    pub captures: HashMap<String, String>,
    /// Private variables and connection material for `connection.origin` only.
    #[serde(default)]
    pub once: Vec<Pair>,
    #[serde(default)]
    pub connection: crate::api::transport::Connection,
    #[serde(default)]
    pub bail: bool,
    pub run_id: Option<String>,
    pub timeout_ms: Option<u64>,
}

// Only an omitted selection means all. Reject null instead of widening the run.
fn selection<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<Vec<String>>, D::Error> {
    Vec::deserialize(input).map(Some)
}

fn unsupported(path: &str, reason: crate::api::Unsupported) -> Failure {
    Failure::usage(format!("{} at {path}. No requests sent.", reason.message()))
        .with(json!({"reason":"unsupported_script", "path":path,"operation":reason}))
}

fn invalid_plan(input: &str) -> Failure {
    if let Ok(value) = serde_json::from_str::<Value>(input) {
        if scripted(&value) || scripted(&value["collection"]) {
            return unsupported("/collection", crate::api::Unsupported::Script);
        }
        if let Some(index) = value["collection"]["requests"]
            .as_array()
            .and_then(|items| {
                items.iter().position(|item| {
                    scripted(item)
                        || item.get("runnerHooks").is_some_and(|hooks| {
                            crate::api::RunnerHooks::deserialize(hooks).is_err()
                        })
                })
            })
        {
            return unsupported(
                &format!("/collection/requests/{index}"),
                crate::api::Unsupported::Script,
            );
        }
    }
    Failure::usage(
        "Pipe a run definition with a Mesa collection. Scripts and unknown fields are unsupported.",
    )
}

// Match the editor's template check without resolving or rewriting the sent body.
fn graphql_variables(text: &str) -> bool {
    static PART: LazyLock<JsRegex> =
        LazyLock::new(|| JsRegex::new(r#"("(?:[^"\\]|\\.)*")|\{\{[^{}\r\n]+\}\}"#, "g"));
    if text.trim().is_empty() {
        return true;
    }
    if text.encode_utf16().count() > 256 * 1024 {
        return false;
    }
    let sample = PART.replace_all(text, |part| part.text(1).unwrap_or_else(|| "null".into()));
    serde_json::from_str::<Value>(&sample).is_ok_and(|v| v.is_object())
}

impl Plan {
    pub fn parse(input: &str) -> Result<Self, Failure> {
        serde_json::from_str(input).map_err(|_| invalid_plan(input))
    }

    pub fn steps(&self) -> Result<Vec<(usize, Request)>, Failure> {
        let folder = self.folder.as_deref().unwrap_or("");
        if self.selection.is_some() && self.order.is_some() {
            return Err(Failure::usage("Use selection or order, not both."));
        }
        let order = self.selection.as_ref().or(self.order.as_ref());
        let positions: HashMap<_, _> = order
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
        let mut steps = vec![];
        let mut selected = HashSet::new();
        for (index, request) in self.collection.requests.iter().enumerate() {
            if !folder.is_empty()
                && request.folder != folder
                && !request
                    .folder
                    .strip_prefix(folder)
                    .is_some_and(|rest| rest.starts_with('/'))
            {
                continue;
            }
            if self.selection.is_some() && !positions.contains_key(&request.id) {
                continue;
            }
            let path = format!("/collection/requests/{index}");
            if let Some(reason) = request.runner_hooks.blocked {
                return Err(unsupported(&path, reason));
            }
            if request.requires_script {
                return Err(unsupported(&path, crate::api::Unsupported::Script));
            }
            if request.client.is_some() {
                return Err(Failure::usage(format!(
                    "{path} - Collection runs support HTTP requests only. No requests sent."
                )));
            }
            if let Some(draft) = &request.body_draft {
                if draft.is_upload() {
                    return Err(Failure::usage(format!(
                        "{path} - Use an individual send to confirm file or multipart uploads."
                    )));
                }
                if matches!(draft.mode, Mode::GraphQl)
                    && let Some(text) = &draft.variables
                    && !graphql_variables(text)
                {
                    return Err(Failure::usage(format!(
                        "{path} - Use a JSON object for GraphQL variables (up to 256K characters)."
                    )));
                }
            }
            if request.id.trim().is_empty() || !selected.insert(&request.id) {
                return Err(Failure::usage("Use unique, nonempty request IDs."));
            }
            request
                .validate()
                .map_err(|e| Failure::usage(format!("{path} - {e}")))?;
            if let Some(pointer) = self.captures.get(&request.id) {
                if request.runner_hooks.output.is_some() {
                    return Err(Failure::usage(format!(
                        "{path} - This request already captures a response value."
                    )));
                }
                Check::JsonPointer(pointer.clone())
                    .validate()
                    .map_err(|e| Failure::usage(format!("{path} - {e}")))?;
            }
            let mut request = request.clone();
            request
                .authorize(&self.collection.authorization)
                .map_err(|e| {
                    Failure::usage(format!("{path} - {}", e.message))
                        .with(json!({"reason":"authorization","path":path}))
                })?;
            steps.push((index, request));
        }
        if steps.is_empty() {
            return Err(Failure::usage(
                "Choose a collection or folder with requests.",
            ));
        }
        if !self.captures.keys().all(|id| selected.contains(id)) {
            return Err(Failure::usage("Capture only from selected requests."));
        }
        if let Some(order) = order {
            if order.len() != steps.len() || !selected.iter().all(|id| positions.contains_key(id)) {
                return Err(Failure::usage(if self.selection.is_some() {
                    "Select distinct request IDs within the run scope."
                } else {
                    "Order must include each selected request ID exactly once."
                }));
            }
            steps.sort_by_key(|(_, request)| positions[&request.id]);
        }
        Ok(steps)
    }
}
