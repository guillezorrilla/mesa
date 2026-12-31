//! An invented library and disposable loopback peers, including a stalled request.
mod brokers;
mod clients;
mod completion;
mod database;
mod local;
mod mcp;
mod peers;
mod secure;
mod streams;
use crate::common::{Live, http};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

const SOAP: &str = r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault><faultstring>Missing ship</faultstring></s:Fault></s:Body></s:Envelope>"#;

/// The real curl, which may reach a loopback peer only.
fn loopback_curl(live: &Live) {
    // API Studio's curl configuration puts limits before the URL.
    live.tool(
        "curl",
        r#"config=$(cat)
printf '%s\n' "$config" | grep -q '^url = "http://127\.0\.0\.1:' || exit 97
exec /usr/bin/curl "$@" <<CONFIG
$config
CONFIG
"#,
    );
}

#[test]
fn api_protocol_clients() {
    let live = Live::new();
    let base = http::serve(&live, |req| {
        assert_eq!(req.header("authorization"), Some("Bearer invented-once"));
        assert_eq!(req.header("x-fleet"), Some("blue"));
        let (code, mime, body) = match req.line.as_str() {
            "POST /graphql?token=invented%2Bquery HTTP/1.1" => {
                let data: Value = serde_json::from_slice(&req.body).unwrap();
                assert_eq!(data["variables"]["id"], 42);
                assert_eq!(data["operationName"], "ship");
                assert_eq!(data["query"], "query ship($id: ID!) {\n  ship(id: $id)\n}");
                (
                    200,
                    "application/json",
                    r#"{"data":{"ship":"Buoy","echo":["invented-once","Bearer invented-once","/graphql?token=invented%2Bquery"]},"errors":[{"message":"No speed"}]}"#,
                )
            }
            "POST /watch HTTP/1.1" => {
                assert_eq!(req.header("accept"), Some("text/event-stream"));
                (
                    200,
                    "text/event-stream",
                    "event: next\ndata: {\"data\":{\"port\":1}}\n\nevent: next\ndata: {\"errors\":[{\"message\":\"late\"}]}\n\nevent: complete\ndata:\n\nevent: next\ndata: invalid\n\n",
                )
            }
            "POST /incomplete HTTP/1.1" => (
                200,
                "text/event-stream",
                "event: next\ndata: {\"data\":{}}\n\n",
            ),
            "POST /soap HTTP/1.1" => {
                let modern = req.header("soapaction").is_none();
                let body = String::from_utf8(req.body.clone()).unwrap();
                assert!(body.contains("<List/>"));
                if modern {
                    let kind = "application/soap+xml; charset=utf-8; action=\"urn:list\"";
                    assert_eq!(req.header("content-type"), Some(kind));
                    return Some((
                        200,
                        "Content-Type: application/soap+xml\r\n".into(),
                        body.into_bytes(),
                    ));
                }
                assert_eq!(req.header("soapaction"), Some("\"urn:list\""));
                (500, "text/xml", SOAP)
            }
            "GET /events HTTP/1.1" => {
                assert_eq!(req.header("last-event-id"), Some("3"));
                assert_eq!(req.header("accept"), Some("text/event-stream"));
                (
                    200,
                    "text/event-stream; charset=utf-8",
                    ":ping\r\nevent: ship\nid: 4\nretry: 50\ndata: a\ndata:b\n\ndata: c\r\rdata: incomplete",
                )
            }
            "GET /bad HTTP/1.1" => (200, "application/json", "{}"),
            _ => return None,
        };
        Some((
            code,
            format!("Content-Type: {mime}\r\nSet-Cookie: invented-cookie\r\n"),
            body.as_bytes().to_vec(),
        ))
    });
    loopback_curl(&live);
    let call = |action: &str, input: &Value| {
        live.said(&["api", action, "--json"], &input.to_string(), &[])
    };
    let schema = json!({"data":{"__schema":{"queryType":{"name":"Root"},"types":[{"name":"Root","fields":[
        {"name":"ship","args":[{"name":"id","type":{"kind":"NON_NULL","ofType":{"name":"ID"}}}]}
    ]}]}}});
    let template = &call("schema", &schema)["data"][0];
    assert_eq!(template["variables"], json!({"id":null}));
    let pair =
        |key: &str, value: &str| json!({"key":key,"value":value,"enabled":true,"description":""});
    let query = json!({"id":"r","name":"Ship","url":format!("{base}/graphql"),"folder":"","method":"POST",
        "headers":[pair("Authorization","Bearer {{token}}"),pair("X-Fleet","blue")],"description":"",
        "body":template["body"], "settings":{"timeoutMs":30000,"followRedirects":false,"verifyTls":true,"httpVersion":"Auto","maxRedirects":10},
        "client":{"kind":"GraphQL","schema":schema.to_string(),"operationName":template["name"],"variables":"{\"id\":42}"}});
    let library = json!({"revision":0,"workspaces":[{"id":"w","name":"Local","environments":[],"collections":[
        {"id":"c","name":"Harbor","description":"","variables":[],"requests":[query]}]}]});
    assert_eq!(call("save", &library)["ok"], true);
    let saved = call("list", &Value::Null);
    let mut request = saved["data"]["workspaces"][0]["collections"][0]["requests"][0].clone();
    assert_eq!(request, query);
    let input = |req: &Value| {
        json!({
            "request":req,
            "authorization":{"":pair("Authorization","Bearer {{token}}")},
            "variables":[pair("token","invented-once"),pair("echo","invented+query")]
        })
    };
    let send = |req: &Value| {
        let mut draft = input(req);
        if req["auth"] == "inherit" {
            draft["connection"] = json!({"origin":base});
        }
        let result = call("protocol", &draft);
        assert!(!result.to_string().contains("invented-"));
        result
    };
    request["auth"] = json!("inherit");
    assert!(
        send(&request)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("conflicting")
    );
    request["headers"] = json!([pair("X-Fleet", "blue")]);
    request["url"] = json!(format!("{base}/graphql?token={{{{echo}}}}"));
    let denied = call("protocol", &input(&request));
    assert_eq!(denied["error"]["details"]["reason"], "confirm_origin");
    let gql = send(&request);
    assert_eq!(gql["data"]["events"][1]["data"]["ship"], "Buoy", "{gql}");
    assert_eq!(gql["data"]["events"][1]["errors"][0]["message"], "No speed");
    assert_eq!(
        gql["data"]["events"][1]["data"]["echo"],
        json!(["[redacted]", "[redacted]", "[redacted]"])
    );
    let mut roots = schema.clone();
    roots["data"]["__schema"]["subscriptionType"] = json!({"name":"Root"});
    roots["data"]["__schema"]["mutationType"] = json!({"name":"Root"});
    let operations = call("schema", &roots);
    assert!(
        operations["data"][1]["body"]
            .as_str()
            .unwrap()
            .starts_with("mutation ship")
    );
    request["body"] = operations["data"][2]["body"].clone();
    request["client"]["schema"] = json!(roots.to_string());
    request["client"]["stream"] = json!(true);
    request["url"] = json!(format!("{base}/watch"));
    let subscription = send(&request);
    assert_eq!(
        subscription["data"]["events"][1]["data"]["port"], 1,
        "{subscription}"
    );
    assert_eq!(
        subscription["data"]["events"][2]["errors"][0]["message"],
        "late"
    );
    request["url"] = json!(format!("{base}/incomplete"));
    assert!(
        send(&request)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("before the complete event")
    );
    completion::graphql(&live, input(&request));
    request["client"]["variables"] = json!("[]");
    assert_eq!(send(&request)["ok"], false);
    request["client"] = json!({"kind":"SOAP","action":"urn:list"});
    request["url"] = json!(format!("{base}/soap"));
    assert_eq!(send(&request)["ok"], false);
    request["body"] = json!(SOAP.replace(
        "<s:Fault><faultstring>Missing ship</faultstring></s:Fault>",
        "<List/>"
    ));
    let soap_request = request.clone();
    let soap = send(&request);
    assert_eq!(soap["data"]["events"][0]["status"], 500, "{soap}");
    assert_eq!(soap["data"]["events"][1]["fault"], true);
    // A 1.1 envelope is not sent as 1.2.
    let mut modern = request.clone();
    modern["client"]["version"] = json!("1.2");
    assert_eq!(send(&modern)["ok"], false);
    let envelope = modern["body"].as_str().unwrap().replace(
        "http://schemas.xmlsoap.org/soap/envelope/",
        "http://www.w3.org/2003/05/soap-envelope",
    );
    modern["body"] = json!(envelope);
    let answer = send(&modern);
    assert_eq!(answer["data"]["events"][1]["type"], "soap", "{answer}");
    request["client"] = json!({"kind":"SSE","lastEventId":"3","eventName":"ship"});
    request["url"] = json!(format!("{base}/events"));
    request["body"] = json!("");
    let stream = send(&request);
    let events = &stream["data"]["events"];
    assert_eq!(events[1]["data"], "a\nb", "{stream}");
    assert!(events[1]["receivedAt"].is_number());
    assert_eq!(events[1]["matches"], true);
    assert_eq!(events[2]["matches"], false);
    assert_eq!(events[2]["id"], "4");
    assert_eq!(events[2]["retryMs"], 50);
    assert_eq!(events.as_array().unwrap().len(), 3);
    let stream_request = request.clone();
    request["url"] = json!(format!("{base}/bad"));
    assert_eq!(send(&request)["ok"], false);
    request["client"]["lastEventId"] = json!("{{token}}");
    assert!(
        send(&request)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("literal")
    );
    request = stream_request.clone();
    request["url"] = json!("http://outside.invalid/");
    assert!(
        send(&request)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Use TLS")
    );
    assert_eq!(call("list", &Value::Null), saved);

    for action in ["send", "snippet"] {
        assert_eq!(call(action, &input(&query))["ok"], false);
    }
    request["headers"] = json!([]);
    request["auth"] = Value::Null;
    request["url"] = json!("mqtt://127.0.0.1:1");
    request["client"] = json!({"kind":"MQTT","topic":"fleet/#","expected":""});
    assert!(
        send(&request)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("wildcards")
    );
    request["url"] = json!("ws://127.0.0.1:1");
    request["client"] = json!({"kind":"Socket.IO","event":"connect","expected":""});
    assert!(
        send(&request)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("reserved")
    );
    brokers::kafka(&live, input(&query));
    brokers::socket_io(&live, input(&query));
    peers::mqtt(&live, input(&query));
    peers::websocket(&live, input(&query));
    completion::binary(&live, input(&query));
    peers::grpc(&live, input(&query));

    // Cancel the whole follow as the desktop does. The delayed peer must see EOF promptly.
    for mut delayed in [query, soap_request, stream_request] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        delayed["url"] = json!(format!("{origin}/slow"));
        let mut draft = input(&delayed);
        draft["connection"] = json!({"origin":origin});
        let mut child = live
            .command(&["api", "protocol", "--follow", "--json"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        assert_eq!(lines.next().unwrap().unwrap(), r#"{"type":"ready"}"#);
        writeln!(child.stdin.as_mut().unwrap(), "{draft}").unwrap();
        listener.set_nonblocking(true).unwrap();
        let started = std::time::Instant::now();
        let mut peer = loop {
            if let Ok((stream, _)) = listener.accept() {
                break stream;
            }
            assert!(started.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(10));
        };
        peer.set_nonblocking(false).unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut buf = [0; 4096];
        assert!(peer.read(&mut buf).unwrap() > 0);
        if delayed["client"]["kind"] == "SSE" {
            peer.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\ndata: live\n\n",
            )
            .unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(lines.nth(1));
            });
            let event = rx
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .unwrap()
                .unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&event).unwrap()["data"],
                "live"
            );
        }
        assert!(
            Command::new("/bin/kill")
                .args(["-KILL", "--", &format!("-{}", child.id())])
                .status()
                .unwrap()
                .success()
        );
        assert!(!child.wait().unwrap().success());
        peer.read_to_end(&mut vec![]).unwrap();
    }
}
