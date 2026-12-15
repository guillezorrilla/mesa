//! The recorded cases of `src/sources/html-markdown.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "htmlToMarkdown" => html_to_markdown(args).map(Value::String),
        other => panic!("no port of {other}"),
    }
}

/// `htmlToMarkdown`.
fn html_to_markdown(args: &[Value]) -> Result<String, String> {
    let html = recorded_cases::string(args, 0)?;
    let url = recorded_cases::string(args, 1)?;
    html_markdown::port::html_to_markdown(html, url)
}
