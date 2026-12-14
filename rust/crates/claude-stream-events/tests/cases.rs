//! The recorded cases of `src/agents/claude/stream/events.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "parseStreamLine" => parse_stream_line(args).and_then(|text| recorded_cases::decode(&text)),
        other => panic!("no port of {other}"),
    }
}

/// `parseStreamLine`.
fn parse_stream_line(args: &[Value]) -> Result<String, String> {
    let line = recorded_cases::string(args, 0)?;
    let out = claude_stream_events::port::parse_stream_line(line)?;
    claude_stream_events::js::to_json(&out)
}
