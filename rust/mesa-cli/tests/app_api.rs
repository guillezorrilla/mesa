//! API Studio accepts payloads only on stdin. A preview and a send never change the library.

use crate::common::Live;
use serde_json::json;
use std::os::unix::fs::PermissionsExt;

#[test]
fn api_library_guards_revisions_and_keeps_runtime_values_out() {
    let live = Live::new();
    let call = |action: &str, input: &str| live.said(&["api", action, "--json"], input, &[]);
    let file = live.home.join(".mesa/default/api.json");
    let empty = json!({"revision":0, "workspaces":[]});
    assert_eq!(call("list", "")["data"], empty);
    let preview = call(
        "import",
        r#"{"info":{"name":"Tide","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},"item":[{"name":"Buoy","request":{"method":"GET","url":"https://example.invalid/buoy"}}]}"#,
    );
    assert_eq!(
        preview["data"]["collections"][0]["name"], "Tide",
        "{preview}"
    );
    assert!(!file.exists());

    let mut library = json!({"revision":0, "workspaces":[{
        "id":"harbor","name":"Harbor","collections":preview["data"]["collections"],"environments":[]
    }]});
    let saved = call("save", &library.to_string());
    library["revision"] = json!(1);
    assert_eq!(saved["data"], library, "{saved}");
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(
        call("save", &empty.to_string())["error"]["code"],
        "conflict"
    );

    let mut draft = library.clone();
    let collection = &mut draft["workspaces"][0]["collections"][0];
    collection["variables"] =
        json!([{"key":"api_key","value":"invented-secret","enabled":false,"description":""}]);
    let mut request = collection["requests"][0].clone();
    let refused = call("save", &draft.to_string());
    assert_eq!(refused["error"]["code"], "usage");
    assert!(!refused.to_string().contains("invented-secret"));

    request["url"] = json!("file:///invented-secret");
    let send = json!({"request":request,"variables":[]});
    let failed = call("send", &send.to_string());
    assert_eq!(failed["ok"], false);
    assert!(!failed.to_string().contains("invented-secret"));
    assert_eq!(call("list", "")["data"], library);
}

#[test]
fn api_workspace_roundtrip() {
    let live = Live::new();
    let call = |action: &str, input: &str| live.said(&["api", action, "--json"], input, &[]);
    let workspace = |id: &str| {
        let request = format!("{id}-request");
        let env = format!("{id}-env");
        json!({
            "id":id,"name":id,
            "view":{"current":request,"tabs":[request],"activeEnv":env},
            "environments":[{"id":env,"name":"Staging","variables":[
                {"key":"host","value":format!("https://{id}.invalid"),"enabled":true,"description":""}
            ]}],
            "collections":[{
                "id":format!("{id}-fleet"),"name":"Fleet","variables":[],"description":"",
                "source":{"project":id,"session":format!("session-{id}"),"file":"api/openapi.yaml"},
                "requests":[{
                    "id":request,"name":"List","folder":"Fleet/Ships","method":"GET",
                    "url":"{{host}}/ships","headers":[],"body":"","description":"",
                    "settings":{"timeoutMs":30000,"followRedirects":false,"maxRedirects":10,
                        "verifyTls":true,"httpVersion":"Auto"}
                }]
            }]
        })
    };
    let mut library = json!({"revision":0,"activeWorkspace":"west",
        "workspaces":[workspace("east"), workspace("west")]});
    let saved = call("save", &library.to_string());
    library["revision"] = json!(1);
    assert_eq!(saved["data"], library, "{saved}");
    assert_eq!(call("list", "")["data"], library);

    let stale = library.to_string();
    library["workspaces"][0]["archived"] = json!(true);
    assert_eq!(call("save", &library.to_string())["data"]["revision"], 2);
    library["revision"] = json!(2);
    assert_eq!(call("save", &stale)["error"]["code"], "conflict");

    for (path, wrong) in [
        ("/activeWorkspace", json!("east")),
        ("/workspaces/1/view/tabs", json!(["east-request"])),
        (
            "/workspaces/1/view/tabs",
            json!(["west-request", "west-request"]),
        ),
        ("/workspaces/1/view/activeEnv", json!("east-env")),
        ("/workspaces/1/view/current", json!("east-fleet")),
        (
            "/workspaces/1/collections/0/source/file",
            json!("../outside.yaml"),
        ),
    ] {
        let mut draft = library.clone();
        *draft.pointer_mut(path).unwrap() = wrong;
        assert_eq!(
            call("save", &draft.to_string())["error"]["code"],
            "usage",
            "{path}"
        );
    }
    let mut archived = library.clone();
    archived["activeWorkspace"] = json!("");
    archived["workspaces"][1]["archived"] = json!(true);
    assert_eq!(
        call("save", &archived.to_string())["error"]["code"],
        "usage"
    );
    assert_eq!(call("list", "")["data"], library);
}

#[test]
fn api_exchange_replay_encodes_fields_and_exports_only_templates() {
    let live = Live::new();
    live.tool(
        "curl",
        r#"[ "$*" = "-q -K -" ] || exit 97
cat > "$0.input"
printf 'HTTP/1.1 201 Created\r\nContent-Type: application/json\r\n\r\n{"ok":true}'"#,
    );
    let pair =
        |key: &str, value: &str| json!({"key":key,"value":value,"enabled":true,"description":""});
    let mut draft = json!({
        "request":{
            "id":"r","name":"Create","folder":"","description":"","method":"POST",
            "url":"{{host}}/buoy?name={{name}}&tag=a%20b&tag={{ name }}",
            "headers":[pair("Authorization","Bearer {{token}}"),
                pair("content-type","{{media}}; charset=utf-8")],
            "body":"name={{name}}&empty=",
            "settings":{"timeoutMs":30000,"followRedirects":false,"maxRedirects":10,
                "verifyTls":true,"httpVersion":"Auto"},
            "checks":[{"kind":"status","value":201}]
        },
        "variables":[pair("host","https://example.invalid"),pair("name","A&B+C #"),
            pair("token","invented-secret"),pair("media","application/x-www-form-urlencoded")]
    });
    let call = |action: &str, draft: &serde_json::Value| {
        let (status, out, err) = live.run(&["api", action, "--json"], &draft.to_string(), &[]);
        assert_eq!(status, Some(0), "{out} {err}");
        assert!(!out.contains("invented-secret") && !err.contains("invented-secret"));
        serde_json::from_str::<serde_json::Value>(&out).unwrap()["data"].clone()
    };
    let input = live.bin.join("curl.input");
    let exported = call("snippet", &draft);
    let snippet = exported["snippet"].as_str().unwrap();
    assert!(snippet.contains("{{host}}/buoy?name={{name}}"));
    assert!(snippet.contains("Authorization: Bearer {{token}}"));
    assert!(snippet.contains("--data-raw '{{body}}'"));
    assert!(!snippet.contains("example.invalid") && !snippet.contains("A&B"));
    assert!(!input.exists());

    let response = call("send", &draft);
    assert_eq!(response["status"], 201);
    assert_eq!(response["body"], r#"{"ok":true}"#);
    assert_eq!(response["bytes"], 11);
    assert_eq!(response["headers"][0]["key"], "content-type");
    assert_eq!(response["outcomes"][0]["passed"], true);
    let config = std::fs::read_to_string(&input).unwrap();
    assert!(config.contains(r#"request = "POST""#));
    assert!(config.contains(r#"header = "Authorization: Bearer invented-secret""#));
    assert!(config.contains(
        r#"url = "https://example.invalid/buoy?name=A%26B%2BC+%23&tag=a%20b&tag=A%26B%2BC+%23""#
    ));
    assert!(config.contains(r#"data-raw = "name=A%26B%2BC+%23&empty=""#));

    draft["variables"][3]["value"] = json!("text/plain");
    call("send", &draft);
    let config = std::fs::read_to_string(&input).unwrap();
    assert!(config.contains(r#"data-raw = "name=A&B+C #&empty=""#));
    assert!(!live.home.join(".mesa/default/api.json").exists());
}
