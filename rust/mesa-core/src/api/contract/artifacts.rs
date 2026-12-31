//! Generate from the candidate alone, never from saved values, source prose or examples.
use std::fmt::Write;

use super::{client, drift::Routes, reference};
use crate::api::{Collection, Request, Settings, snippet};
use crate::cli::output::Failure;
use crate::shared::process::shell_word;
use crate::shared::state::new_uuid;

pub(super) struct Artifacts {
    pub draft: Collection,
    pub docs: String,
    pub html: String,
    pub sdk: String,
    pub cli: String,
}

pub(super) fn generate(routes: &Routes, spec: &serde_json::Value) -> Result<Artifacts, Failure> {
    let (sdk, cli) = client::write(routes);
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
    let title = reference::title(spec);
    let mut docs = format!("# {title}\n\n{}\n", reference::INTRO);
    let mut html = reference::start(&title);
    if routes.is_empty() {
        docs.push_str("\nNo operations.\n");
        html.push_str("<p>No operations.</p>");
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
            examples: vec![],
            body_draft: None,
            auth: None,
            settings: Settings::default(),
        };
        let mut example = snippet::example(&request)
            .map_err(Failure::usage)?
            .replacen("{{baseUrl}}", "https://example.invalid", 1);
        if let Some(body) = op
            .example
            .as_ref()
            .filter(|_| !matches!(method, "GET" | "HEAD"))
        {
            write!(
                example,
                " --header 'Content-Type: application/json' --data-raw {}",
                shell_word(body)
            )
            .unwrap();
        }
        writeln!(docs, "\n## `{label}`\n").unwrap();
        let codes = op.responses.iter().cloned().collect::<Vec<_>>().join(", ");
        reference::operation(&mut html, label, &codes, &example);
        if !codes.is_empty() {
            writeln!(docs, "Responses: {codes}\n").unwrap();
        }
        writeln!(docs, "```sh\n{example}\n```").unwrap();
        collection.requests.push(request);
    }
    html.push_str("</main></body></html>\n");
    Ok(Artifacts {
        draft: collection,
        docs,
        html,
        sdk,
        cli,
    })
}
