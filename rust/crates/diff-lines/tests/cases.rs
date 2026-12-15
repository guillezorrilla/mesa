//! The recorded cases of `src/git/diff-lines.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "diffLines" => diff_lines(args).and_then(|text| recorded_cases::decode(&text)),
        "noteLines" => note_lines(args).and_then(|text| recorded_cases::decode(&text)),
        other => panic!("no port of {other}"),
    }
}

/// `diffLines`.
fn diff_lines(args: &[Value]) -> Result<String, String> {
    let lines = recorded_cases::strings(args, 0)?;
    let at = recorded_cases::json(args, 1);
    let at = diff_lines::js::from_json(&at)?;
    let out = diff_lines::port::diff_lines(lines, at)?;
    diff_lines::js::to_json(&out)
}

/// `noteLines`.
fn note_lines(args: &[Value]) -> Result<String, String> {
    let rows = recorded_cases::json(args, 0);
    let start = recorded_cases::number(args, 1)?;
    let end = recorded_cases::number(args, 2)?;
    let rows = diff_lines::js::from_json(&rows)?;
    let out = diff_lines::port::note_lines(rows, start, end)?;
    diff_lines::js::to_json(&out)
}
