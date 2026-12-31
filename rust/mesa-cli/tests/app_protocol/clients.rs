//! A model, a file of rows and a server Mesa starts, all invented.
use super::secure::{input, send};
use super::{http, loopback_curl};
use crate::common::Live;
use serde_json::{Value, json};

#[test]
fn api_protocol_ai_reads_both_kinds_of_model_api() {
    let live = Live::new();
    let base = http::serve(&live, |req| {
        let body: Value = serde_json::from_slice(&req.body).unwrap();
        let anthropic = req.line.contains("/v1/messages");
        if anthropic {
            assert_eq!(req.header("anthropic-version"), Some("2023-06-01"));
            assert_eq!(body["system"], "Be brief.");
            assert_eq!(body["max_tokens"], 1024);
        } else {
            assert_eq!(body["messages"][0]["role"], "system");
            assert_eq!(body["max_tokens"], 20);
        }
        if body["model"] == "gone" {
            let error = json!({"error":{"message":"No such model"}}).to_string();
            return Some((
                404,
                "Content-Type: application/json\r\n".into(),
                error.into(),
            ));
        }
        let events = match (anthropic, body["stream"] == true) {
            (true, true) => {
                r#"event: message_start
data: {"type":"message_start","message":{"model":"tide-1","usage":{"input_tokens":3,"output_tokens":1}}}

event: content_block_delta
data: {"type":"content_block_delta","delta":{"type":"text_delta","text":"the "}}

event: content_block_delta
data: {"type":"content_block_delta","delta":{"type":"text_delta","text":"dock"}}

event: message_delta
data: {"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":2}}

event: message_stop
data: {"type":"message_stop"}

"#
            }
            (false, true) => {
                assert_eq!(body["stream_options"]["include_usage"], true);
                r#"data: {"model":"tide-1","choices":[{"delta":{"content":"the "},"finish_reason":null}]}

data: {"model":"tide-1","choices":[{"delta":{"content":"dock"},"finish_reason":"end_turn"}]}

data: {"model":"tide-1","choices":[],"usage":{"prompt_tokens":3,"completion_tokens":2}}

data: [DONE]

"#
            }
            _ => {
                let reply = json!({"model":"tide-1","content":[{"type":"text","text":"the dock"}],
                    "stop_reason":"end_turn","usage":{"input_tokens":3,"output_tokens":2}});
                return Some((
                    200,
                    "Content-Type: application/json\r\n".into(),
                    reply.to_string().into(),
                ));
            }
        };
        Some((
            200,
            "Content-Type: text/event-stream\r\n".into(),
            events.into(),
        ))
    });
    loopback_curl(&live);
    let whole = json!({"type":"ai","text":"the dock","model":"tide-1","stopReason":"end_turn",
        "usage":{"input":3,"output":2},"matches":true});
    for (provider, path) in [
        ("OpenAI", "/v1/chat/completions"),
        ("Anthropic", "/v1/messages"),
    ] {
        let mut client = json!({"kind":"AI","provider":provider,"model":"tide-1","system":"Be brief.",
            "stream":true,"expected":"dock"});
        if provider == "OpenAI" {
            client["maxTokens"] = json!(20);
        }
        let mut draft = input(&format!("{base}{path}"), client, "Where?");
        let result = send(&live, &draft);
        let events = &result["data"]["events"];
        assert_eq!(events[1]["text"], "the ", "{result}");
        assert_eq!(events[3], whole);
        if provider == "Anthropic" {
            draft["request"]["client"]["stream"] = json!(false);
            assert_eq!(send(&live, &draft)["data"]["events"][1], whole);
        }
        draft["request"]["client"]["model"] = json!("gone");
        let refused = send(&live, &draft);
        assert_eq!(refused["error"]["message"], "HTTP 404 from the model.");
    }
}

#[test]
fn api_protocol_data_reads_one_confirmed_file() {
    let live = Live::new();
    let path = live.home.join("fleet one.db");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE ship (id INTEGER, name TEXT, password TEXT);
         INSERT INTO ship VALUES (1, 'Kelp', 'invented-once'), (9007199254740993, 'Buoy', NULL);",
    )
    .unwrap();
    let url = format!("sqlite:{}", path.to_str().unwrap().replace(' ', "%20"));
    let ask = |url: &str, sql: &str, extra: Value| {
        let mut client = json!({"kind":"Data","limit":10});
        for (key, value) in extra.as_object().unwrap() {
            client[key] = value.clone();
        }
        let mut draft = input(url, client, sql);
        draft["connection"] = json!({"origin":url});
        let result = send(&live, &draft);
        assert!(!result.to_string().contains("invented-once"));
        result
    };
    let mut draft = input(&url, json!({"kind":"Data","limit":10}), "SELECT 1");
    let asked = send(&live, &draft);
    assert_eq!(asked["error"]["details"]["reason"], "confirm_origin");
    draft["connection"] = json!({"origin":url});
    draft["describe"] = json!(true);
    let listed = send(&live, &draft);
    let table = &listed["data"]["events"][0]["tables"][0];
    assert_eq!(table["name"], "ship", "{listed}");
    assert_eq!(table["columns"][0], json!({"name":"id","type":"INTEGER"}));

    let rows = ask(&url, "SELECT * FROM ship ORDER BY id", json!({}));
    assert_eq!(
        rows["data"]["events"][0]["rows"],
        json!([
            [1, "Kelp", "[redacted]"],
            ["9007199254740993", "Buoy", null]
        ]),
        "{rows}"
    );
    let odd = ask(
        &url,
        "SELECT '{a,b}' AS tags, x'0102' AS raw",
        json!({"write":true}),
    );
    let event = &odd["data"]["events"][0];
    assert_eq!(event["rows"], json!([["{a,b}", "[2 bytes]"]]), "{odd}");
    assert_eq!(event["changed"], Value::Null);
    let cut = ask(&url, "SELECT id FROM ship", json!({"limit":1}));
    assert_eq!(cut["data"]["events"][0]["truncated"], true);
    let refused = |result: Value, why: &str| {
        let said = result["error"]["message"].as_str().unwrap_or_default();
        assert!(said.contains(why), "{result}");
    };
    refused(ask(&url, "DELETE FROM ship", json!({})), "read-only");
    refused(
        ask(&url, "SELECT 1; DELETE FROM ship", json!({})),
        "one SQL",
    );
    let other = format!("ATTACH '{}' AS other", live.home.join("other.db").display());
    refused(ask(&url, &other, json!({"write":true})), "attached");
    let endless =
        "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n) SELECT max(x) FROM n";
    let mut slow = input(&url, json!({"kind":"Data","limit":10}), endless);
    slow["connection"] = json!({"origin":url});
    slow["request"]["settings"]["timeoutMs"] = json!(1000);
    refused(send(&live, &slow), "timed out");
    let changed = ask(&url, "DELETE FROM ship WHERE id = 1", json!({"write":true}));
    assert_eq!(changed["data"]["events"][0]["changed"], 1, "{changed}");

    let sheet = live.home.join("fleet.csv");
    std::fs::write(&sheet, "name,berth\nKelp,\"4, east\"\nBuoy,2\n").unwrap();
    let sheet = format!("csv:{}", sheet.display());
    let rows = ask(
        &sheet,
        "SELECT berth FROM data WHERE name = 'Kelp'",
        json!({}),
    );
    assert_eq!(
        rows["data"]["events"][0]["rows"],
        json!([["4, east"]]),
        "{rows}"
    );
    refused(ask(&sheet, "DELETE FROM data", json!({})), "read-only");
    refused(
        ask(&sheet, "DELETE FROM data", json!({"write":true})),
        "read-only",
    );
}

#[test]
fn api_protocol_mcp_starts_a_confirmed_server_with_its_toolset() {
    let live = Live::new();
    live.tool(
        "harbor-mcp",
        r#"[ "$1" = "two words" ] || exit 9
[ "$HARBOR_TOKEN" = invented-once ] || exit 8
[ -z "$MESA_STRAY" ] || exit 7
while IFS= read -r line; do
  printf '%s\n' "$line" >> "$HOME/mcp.log"
  case "$line" in
    *'"initialize"'*) echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{}}}' ;;
    *'"tools/list"'*)
      echo '{"jsonrpc":"2.0","id":7,"method":"roots/list"}'
      IFS= read -r refused; printf '%s\n' "$refused" >> "$HOME/mcp.log"
      echo '{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"dock"},{"name":"sink"}]}}' ;;
    *'"tools/call"'*) echo '{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"invented-once"}]}}' ;;
  esac
done
echo closed >> "$HOME/mcp.log""#,
    );
    let url = "stdio:harbor-mcp 'two words'";
    let client = json!({"kind":"MCP","method":"tools/list","tools":["dock"]});
    let mut draft = input(url, client, "");
    draft["request"]["headers"] =
        json!([{"key":"HARBOR_TOKEN","value":"{{token}}","enabled":true,"description":""}]);
    draft["once"] =
        json!([{"key":"token","value":"invented-once","enabled":true,"description":""}]);
    let call = |draft: &Value| {
        let said = live.said(
            &["api", "protocol", "--json"],
            &draft.to_string(),
            &[("MESA_STRAY", "1")],
        );
        assert!(!said.to_string().contains("invented-once"));
        said
    };
    let asked = call(&draft);
    assert_eq!(
        asked["error"]["details"]["reason"], "confirm_origin",
        "{asked}"
    );
    let log = live.home.join("mcp.log");
    assert!(!log.exists());
    draft["connection"] =
        json!({"origin":asked["error"]["details"]["origin"].as_str().unwrap_or(url)});
    let listed = call(&draft);
    assert_eq!(
        listed["data"]["events"][2]["result"]["tools"],
        json!([{"name":"dock"}]),
        "{listed}"
    );
    let kept = std::fs::read_to_string(&log).unwrap();
    assert!(
        kept.contains("-32601") && kept.ends_with("closed\n"),
        "{kept}"
    );
    draft["request"]["client"]["method"] = json!("tools/call");
    draft["request"]["body"] = json!(r#"{"name":"sink"}"#);
    let refused = call(&draft);
    let said = refused["error"]["message"].as_str().unwrap();
    assert!(said.contains("toolset"), "{refused}");
    draft["request"]["body"] = json!(r#"{"name":"dock"}"#);
    let called = call(&draft);
    let text = &called["data"]["events"][1]["result"]["content"][0]["text"];
    assert_eq!(*text, "[redacted]", "{called}");
    draft["request"]["url"] = json!("stdio:harbor-mcp {{token}}");
    assert!(
        call(&draft)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("variables")
    );
}
