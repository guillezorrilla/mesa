//! An invented MCP server that opens a session, answers as JSON and as events, and ends it.
use crate::common::{Live, http};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[test]
fn api_protocol_mcp_lists_and_calls_in_one_session() {
    let live = Live::new();
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let log = seen.clone();
    let base = http::serve(&live, move |req| {
        assert_eq!(req.header("authorization"), Some("Bearer invented-once"));
        let session = req.header("mcp-session-id").map(str::to_owned);
        if req.line.starts_with("DELETE") {
            assert_eq!(session.as_deref(), Some("harbor-1"));
            log.lock().unwrap().push("DELETE".into());
            return Some((204, String::new(), vec![]));
        }
        let message: Value = serde_json::from_slice(&req.body).unwrap();
        let method = message["method"].as_str().unwrap().to_owned();
        log.lock().unwrap().push(method.clone());
        if method != "initialize" {
            assert_eq!(session.as_deref(), Some("harbor-1"));
            assert_eq!(req.header("mcp-protocol-version"), Some("2025-03-26"));
        }
        let answer = |result: Value| json!({"jsonrpc":"2.0","id":message["id"],"result":result});
        let plain = "Content-Type: application/json\r\n".to_owned();
        Some(match method.as_str() {
            "initialize" => (
                200,
                format!("{plain}Mcp-Session-Id: harbor-1\r\n"),
                answer(json!({"protocolVersion":"2025-03-26","capabilities":{"tools":{}},"serverInfo":{"name":"Harbor","version":"1"}}))
                    .to_string()
                    .into_bytes(),
            ),
            "notifications/initialized" => (202, String::new(), vec![]),
            "tools/list" => (
                200,
                plain,
                answer(json!({"tools":[{"name":"dock","inputSchema":{"type":"object"}}]}))
                    .to_string()
                    .into_bytes(),
            ),
            "tools/call" => {
                assert_eq!(message["params"]["arguments"]["ship"], "Kelp");
                let progress = json!({"jsonrpc":"2.0","method":"notifications/progress","params":{"progress":1}});
                let done = answer(json!({"content":[{"type":"text","text":"invented-once refused"}],"isError":true}));
                (
                    200,
                    "Content-Type: text/event-stream\r\n".into(),
                    format!("data: {progress}\n\ndata: {done}\n\n").into_bytes(),
                )
            }
            _ => (
                200,
                plain,
                json!({"jsonrpc":"2.0","id":message["id"],"error":{"code":-32601,"message":"No such method"}})
                    .to_string()
                    .into_bytes(),
            ),
        })
    });
    super::loopback_curl(&live);
    let send = |method: &str, body: &str| {
        let pair = |key: &str, value: &str| json!({"key":key,"value":value,"enabled":true,"description":""});
        let input = json!({"request":{"id":"r","name":"Tools","url":format!("{base}/mcp"),"folder":"","method":"POST",
            "headers":[pair("Authorization","Bearer {{token}}")],"description":"","body":body,
            "settings":{"timeoutMs":30000,"followRedirects":false,"verifyTls":true,"httpVersion":"Auto","maxRedirects":10},
            "client":{"kind":"MCP","method":method}},
            "variables":[], "once":[pair("token","invented-once")], "connection":{"origin":base}});
        let result = live.said(&["api", "protocol", "--json"], &input.to_string(), &[]);
        assert!(
            !result.to_string().contains("invented-once")
                && !result.to_string().contains("harbor-1")
        );
        result
    };
    let listed = send("tools/list", "");
    assert_eq!(
        listed["data"]["events"][0]["result"]["serverInfo"]["name"], "Harbor",
        "{listed}"
    );
    assert_eq!(
        listed["data"]["events"][1]["result"]["tools"][0]["name"],
        "dock"
    );
    assert_eq!(
        *seen.lock().unwrap(),
        [
            "initialize",
            "notifications/initialized",
            "tools/list",
            "DELETE"
        ]
    );
    let called = send(
        "tools/call",
        r#"{"name":"dock","arguments":{"ship":"Kelp"}}"#,
    );
    let events = &called["data"]["events"];
    assert_eq!(events[1]["method"], "notifications/progress", "{called}");
    assert_eq!(events[2]["failed"], true);
    assert_eq!(
        events[2]["result"]["content"][0]["text"],
        "[redacted]"
    );
    let missing = send("prompts/list", "{}");
    assert_eq!(missing["data"]["events"][1]["result"]["code"], -32601);
    seen.lock().unwrap().clear();
    assert_eq!(send("tools/call", "[]")["ok"], false);
    assert_eq!(send("shutdown", "{}")["ok"], false);
    assert!(seen.lock().unwrap().is_empty());
}
