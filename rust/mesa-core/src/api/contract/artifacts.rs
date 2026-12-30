//! Generate from the candidate alone, never from saved values, source prose or examples.
use std::fmt::Write;

use super::drift::Routes;
use crate::api::{Collection, Request, Settings, snippet};
use crate::cli::output::Failure;
use crate::shared::state::new_uuid;

pub(super) struct Artifacts {
    pub draft: Collection,
    pub docs: String,
    pub sdk: String,
    pub cli: String,
}

pub(super) fn generate(routes: &Routes) -> Result<Artifacts, Failure> {
    let mut cli =
        String::from("# curl examples. Replace the example host and path variables before use.\n");
    let mut collection = Collection {
        id: new_uuid()?,
        postman_id: None,
        origin: None,
        source: None,
        authorization: Default::default(),
        name: "Contract requests".into(),
        description: String::new(),
        variables: vec![],
        requests: vec![],
    };
    let mut docs = String::from(
        "# API reference\n\nGenerated locally by Mesa API Studio. Replace the example host and placeholders before use.\n",
    );
    let mut sdk = String::from(
        "// JavaScript request templates. Supply a base URL and substitute path variables.\nexport const requests = {\n",
    );
    if routes.is_empty() {
        docs.push_str("\nNo operations.\n");
    }
    for (label, op) in routes {
        let (method, path) = label.split_once(' ').expect("method and path");
        let template = path.replace('{', "{{").replace('}', "}}");
        let request = Request {
            client: None,
            postman_id: None,
            requires_script: false,
            runner_hooks: Default::default(),
            id: new_uuid()?,
            name: label.clone(),
            method: method.into(),
            folder: String::new(),
            url: format!("{{{{baseUrl}}}}{template}"),
            headers: vec![],
            body: String::new(),
            description: String::new(),
            checks: vec![],
            params: vec![],
            body_draft: None,
            auth: None,
            settings: Settings::default(),
        };
        let example = snippet::example(&request)
            .map_err(Failure::usage)?
            .replacen("{{baseUrl}}", "https://example.invalid", 1);
        writeln!(cli, "\n# {label}\n{example}").unwrap();
        writeln!(docs, "\n## `{label}`\n").unwrap();
        if !op.responses.is_empty() {
            let codes = op.responses.iter().cloned().collect::<Vec<_>>().join(", ");
            writeln!(docs, "Responses: {codes}\n").unwrap();
        }
        writeln!(docs, "```sh\n{example}\n```").unwrap();
        writeln!(
            sdk,
            "  '{label}': base => ({{ url: base + '{path}', method: '{method}' }}),"
        )
        .unwrap();
        collection.requests.push(request);
    }
    sdk.push_str("};\n");
    Ok(Artifacts {
        draft: collection,
        docs,
        sdk,
        cli,
    })
}
