//! The recorded cases of `src/agents/codex/appserver/events.ts` (cases.jsonl, what the TypeScript returned and threw)
//! against this port, each argument as the JS bridge handed it over.

use serde_json::Value;

#[test]
fn matches_its_recording() {
    recorded_cases::run(concat!(env!("CARGO_MANIFEST_DIR"), "/cases.jsonl"), call);
}

/// The port's function `name` on the recorded `args`.
fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "requestKey" => request_key(args).and_then(|text| recorded_cases::decode(&text)),
        "parseAppServerLine" => {
            parse_app_server_line(args).and_then(|text| recorded_cases::decode(&text))
        }
        other => panic!("no port of {other}"),
    }
}

/// `requestKey`.
fn request_key(args: &[Value]) -> Result<String, String> {
    let id = recorded_cases::json(args, 0);
    let id = codex_appserver_events::js::from_json(&id)?;
    let out = codex_appserver_events::port::request_key(id)?;
    codex_appserver_events::js::to_json(&out)
}

/// `parseAppServerLine`.
fn parse_app_server_line(args: &[Value]) -> Result<String, String> {
    let line = recorded_cases::string(args, 0)?;
    let out = codex_appserver_events::port::parse_app_server_line(line)?;
    codex_appserver_events::js::to_json(&out)
}
