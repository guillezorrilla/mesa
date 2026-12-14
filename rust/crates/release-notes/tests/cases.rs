//! The recorded cases of `src/release/notes.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "parseChangelog" => parse_changelog(args).and_then(|text| recorded_cases::decode(&text)),
        other => panic!("no port of {other}"),
    }
}

/// `parseChangelog`.
fn parse_changelog(args: &[Value]) -> Result<String, String> {
    let changelog = recorded_cases::string(args, 0)?;
    let out = release_notes::port::parse_changelog(changelog)?;
    release_notes::js::to_json(&out)
}
