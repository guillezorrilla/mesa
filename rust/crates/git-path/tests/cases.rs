//! The recorded cases of `src/git/path.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "relativeFilePath" => relative_file_path(args).map(Value::String),
        "literalPath" => literal_path(args).map(Value::String),
        other => panic!("no port of {other}"),
    }
}

/// `relativeFilePath`.
fn relative_file_path(args: &[Value]) -> Result<String, String> {
    let path = recorded_cases::string(args, 0)?;
    let out = git_path::port::relative_file_path(path)?;
    Ok(out)
}

/// `literalPath`.
fn literal_path(args: &[Value]) -> Result<String, String> {
    let path = recorded_cases::string(args, 0)?;
    let out = git_path::port::literal_path(path)?;
    Ok(out)
}
