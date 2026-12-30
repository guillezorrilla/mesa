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

    draft["connection"] = json!({"origin":"https://example.invalid"});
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

#[test]
fn api_request_editor() {
    let live = Live::new();
    let call = |action: &str, input: &serde_json::Value| {
        live.said(&["api", action, "--json"], &input.to_string(), &[])
    };
    let mut draft = json!({
        "request":{
            "id":"r","name":"Create","folder":"","description":"","method":"POST",
            "url":"https://example.invalid/ships?t%61g=a%20b&tag=&&flag&to%6ben=private&page=%32#private",
            "params":[{"part":"tag=kept%2B","description":"first","enabled":false}],
            "headers":[
                {"key":"Authorization","value":"Bearer private","enabled":true,"description":""},
                {"key":"X-Disabled","value":"private","enabled":false,"description":""},
                {"key":"X-Tag","value":"","enabled":true,"description":""},
                {"key":"x-tag","value":"private","enabled":true,"description":""}
            ],
            "body":"{\"id\":9007199254740993,\"id\":{{order-id}},\"name\":\"private\"}",
            "bodyDraft":{"mode":"raw","format":"JSON","file":"private"},
            "settings":{"timeoutMs":30000,"followRedirects":false,"maxRedirects":10,
                "verifyTls":true,"httpVersion":"Auto","noCache":true,"compression":true,
                "connectMs":2500,"cookies":true}
        },
        "variables":[{"key":"token","value":"private","description":"","enabled":true}]
    });
    for (language, marker) in [
        ("curl", "X-Tag;"),
        ("fetch", "fetch("),
        ("python", "requests.request("),
        ("swift", "URLSession"),
        ("http", "HTTP/1.1"),
    ] {
        draft["language"] = json!(language);
        let reply = call("snippet", &draft);
        assert!(!reply.to_string().contains("private"));
        let snippet = reply["data"]["snippet"].as_str().unwrap();
        assert!(
            snippet.contains(marker)
                && snippet.contains("t%61g={{value}}&tag=&&{{query}}&to%6ben={{secret}}&page=%32")
        );
        assert!(snippet.contains("Bearer {{token}}") && snippet.contains("{{body}}"));
        assert!(!snippet.contains("X-Disabled"));
        assert!(snippet.contains("Cache-Control") && snippet.contains("no-cache"));
        let notes = reply["data"]["notes"].to_string();
        assert!(notes.contains("{{query}}") && notes.contains("cookies"));
        if language == "curl" {
            assert!(snippet.contains("--compressed") && snippet.contains("--connect-timeout 2.5"));
        }
        if language == "python" {
            assert!(reply["data"]["notes"].to_string().contains("repeated"));
        }
    }
    draft["language"] = json!("curl");
    draft["request"]["body"] = json!("");
    draft["request"]["bodyDraft"] = json!({"mode":"binary","format":"Text","file":"private"});
    let reply = call("snippet", &draft);
    let snippet = reply["data"]["snippet"].as_str().unwrap();
    assert!(snippet.contains("application/octet-stream") && snippet.contains("@<FILE>"));
    assert!(!reply.to_string().contains("private"));
    draft["request"]["bodyDraft"] = json!({"mode":"form-data","format":"Text"});
    assert_eq!(call("snippet", &draft)["error"]["code"], "usage");
    draft["request"]["bodyDraft"] = json!({"mode":"form-data","format":"Text","multipart":[
        {"key":"image","value":"private","enabled":true,"file":true,"description":""}
    ]});
    let reply = call("snippet", &draft);
    assert!(
        reply["data"]["snippet"]
            .as_str()
            .unwrap()
            .contains("image=@<FILE>")
    );
    assert!(!reply.to_string().contains("private"));
    assert!(!live.home.join(".mesa/default/api.json").exists());

    let mut request = draft["request"].clone();
    request["url"] = json!("https://example.invalid");
    request["headers"] = json!([]);
    request["body"] = json!("");
    let mut library = json!({"revision":0,"workspaces":[{
        "id":"lab","name":"Lab","environments":[],
        "presets":[{"kind":"headers","name":"Trace","rows":[
            {"key":"X-Trace","value":"{{trace}}","enabled":true,"description":""}]}],
        "collections":[{"id":"c","name":"Fleet","description":"","variables":[],"requests":[request]}]
    }]});
    assert_eq!(call("save", &library)["data"]["revision"], 1);
    library["revision"] = json!(1);
    assert_eq!(call("list", &json!(null))["data"], library);
    let mut unsafe_preset = library.clone();
    unsafe_preset["workspaces"][0]["presets"] = json!([{"kind":"params","name":"Login","rows":[{"part":"password=%7B%7Blogin%7D%7D","enabled":true,"description":""}]}]);
    unsafe_preset["workspaces"][0]["collections"][0]["variables"] =
        json!([{"key":"login","value":"private","description":"","enabled":true}]);
    assert_eq!(call("save", &unsafe_preset)["error"]["code"], "usage");
    library["workspaces"][0]["collections"][0]["requests"][0]["params"][0]["part"] =
        json!("api%5fkey=private");
    assert_eq!(call("save", &library)["error"]["code"], "usage");
}

#[test]
fn api_exchange_replay() {
    let live = Live::new();
    live.tool("curl",r#"[ "$*" = "-q -K -" ] || exit 97
input=$(cat)
echo hit >> "$0.calls"
case "$input" in
  *'/partial"'*)
    printf 'HTTP/1.1 401 Unauthorized\r\n\r\nHTTP/2 200\r\nContent-Type: text/event-stream\r\n\r\ndata: {"ok":true}\n\ndata: private-tail\342\202'
    printf '0.001 0.003 0.005 0.025 0.028 76' >&2
    exit 28 ;;
  *'/blob"'*) printf 'HTTP/2 200\r\n\r\n\000private-binary'; exit ;;
  *'/anonymous"'*)
    case "$input" in *Authorization*|*'user ='*) exit 96 ;; esac
    printf 'HTTP/2 204\r\n\r\n'; exit ;;
  *'/start"'*) printf 'HTTP/2 303\r\nLocation: /end?token=private-hop\r\nSet-Cookie: id=private-received\r\n\r\n'; exit ;;
  *'/end?'*)
    case "$input" in *'Content-Type:'*|*'data-raw'*|*'Cookie:'*) exit 95 ;; esac
    printf 'HTTP/2 200\r\nX-Test: private-received\r\n\r\nprivate-hop'; exit ;;
  *stream*) printf 'HTTP/1.1 100 Continue\r\n\r\nHTTP/2 200\r\nContent-Type: text/event-stream\r\n\r\ndata: {"password":"private-text"}\n\n'; exit ;;
  *slow*) exec sleep 10 ;;
  *redirect*) printf 'HTTP/1.1 307 Redirect\r\nLocation: https://other.invalid\r\n\r\n'; exit ;;
esac
case "$input" in *'Authorization: Bearer invented-secret'*) ;; *) exit 98 ;; esac
case "$input" in *'Cookie: shop=private-cookie'*) ;; *) exit 99 ;; esac
printf '0.001 0.003 0.005 0.025 0.028' >&2
case "$input" in
  *corrected*) printf 'HTTP/2 201\r\n\r\n{"saved":true}' ;;
  *) printf 'HTTP/2 422\r\nSet-Cookie: jar=private-response\r\nX-Echo: invented-secret\r\n\r\n{"error":"invalid","token":"private-value"}' ;;
esac"#);
    let pair =
        |key: &str, value: &str| json!({"key":key,"value":value,"enabled":true,"description":""});
    let mut draft = json!({
        "attempt":"first", "variables":[], "once":[pair("login","invented-secret")],
        "connection":{"origin":"https://shop.invalid","cookies":[{"enabled":true,"key":"shop","value":"private-cookie","path":"/api"}]},
        "authorization":{"":pair("Authorization","Basic {{other}}"),"Shop":pair("Authorization","Bearer {{login}}")},
        "request":{"id":"r","name":"Checkout","folder":"Shop/Orders","description":"","method":"POST",
            "url":"https://shop.invalid/api/orders","headers":[],"body":"invalid","auth":"inherit",
            "settings":{"timeoutMs":30000,"followRedirects":true,"maxRedirects":3,"cookies":true,
                "verifyTls":true,"httpVersion":"Auto","tls":"1.2","connectMs":2000},
            "checks":[{"kind":"status","value":201}]}
    });
    let call = |data: &serde_json::Value| {
        let (_, out, err) = live.run(&["api", "send", "--json"], &data.to_string(), &[]);
        for secret in ["invented-secret", "private-"] {
            assert!(!out.contains(secret) && !err.contains(secret));
        }
        serde_json::from_str::<serde_json::Value>(&out).unwrap()
    };
    let hits = || {
        std::fs::read_to_string(live.bin.join("curl.calls"))
            .unwrap_or_default()
            .lines()
            .count()
    };
    let mut unconfirmed = draft.clone();
    unconfirmed["connection"] = json!({});
    assert_eq!(
        call(&unconfirmed)["error"]["details"]["reason"],
        "confirm_origin"
    );
    let mut conflict = draft.clone();
    conflict["request"]["headers"] = json!([pair("{{name}}", "other")]);
    conflict["variables"] = json!([pair("name", "Authorization")]);
    assert!(
        call(&conflict)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("conflicting")
    );
    assert_eq!(hits(), 0);
    draft["request"]["checks"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"header","value":{"name":"X-Echo","equals":""}}));
    let first = call(&draft);
    assert_eq!(first["data"]["outcomes"][1]["actual"], "[redacted]");
    draft["attempt"] = json!("second");
    draft["request"]["body"] = json!("corrected");
    let second = call(&draft);
    assert_eq!(hits(), 2);
    assert_eq!(first["data"]["status"], 422, "{first}");
    assert_eq!(first["data"]["outcomes"][0]["passed"], false);
    assert_eq!(first["data"]["exchange"]["inputBytes"], 7);
    assert_eq!(
        first["data"]["exchange"]["hops"][0]["timing"]["waiting"],
        20
    );
    assert_eq!(first["data"]["headers"][0]["value"], "jar=[redacted]");
    assert_eq!(second["data"]["status"], 201);
    assert_eq!(second["data"]["outcomes"][0]["passed"], true);
    assert_eq!(second["data"]["exchange"]["inputBytes"], 9);
    draft["request"]["url"] = json!("https://other.invalid/api/orders");
    assert_eq!(call(&draft)["ok"], false);
    assert_eq!(hits(), 2);
    draft["request"]["url"] = json!("https://shop.invalid/api/redirect");
    assert!(
        call(&draft)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("different origin")
    );
    assert_eq!(hits(), 3);
    draft["attempt"] = json!("slow");
    draft["request"]["url"] = json!("https://shop.invalid/api/slow");
    std::thread::scope(|scope| {
        let run = scope.spawn(|| call(&draft));
        let start = std::time::Instant::now();
        while hits() < 4 && start.elapsed().as_secs() < 3 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(call(&json!({"cancel":"slow"}))["data"]["cancelled"], true);
        let failure = run.join().unwrap();
        assert!(
            failure["error"]["message"]
                .as_str()
                .unwrap()
                .contains("cancelled. Write outcome unknown")
        );
    });
    assert_eq!(hits(), 4);
    draft["request"]["url"] = json!("https://shop.invalid/api/stream");
    let stream = call(&draft);
    assert_eq!(stream["data"]["body"], "[redacted]");
    assert_eq!(stream["data"]["exchange"]["hops"][0]["protocol"], "HTTP/2");
    draft["request"]["auth"] = json!("blocked");
    assert_eq!(call(&draft)["ok"], false);
    assert_eq!(hits(), 5);
    let mut indirect = draft.clone();
    indirect["request"]["auth"] = serde_json::Value::Null;
    indirect["request"]["body"] = json!("{{token}}");
    indirect["variables"] = json!([pair("token", "invented-secret")]);
    indirect["once"] = json!([]);
    indirect["connection"] = json!({});
    indirect["request"]["settings"]["cookies"] = json!(false);
    assert_eq!(
        call(&indirect)["error"]["details"]["reason"],
        "confirm_origin"
    );
    draft["request"]["auth"] = json!("inherit");
    draft["request"]["url"] = json!("https://shop.invalid/partial");
    let mut negotiated = draft.clone();
    negotiated["request"]["auth"] = json!("digest");
    negotiated["connection"]["credentials"] =
        json!({"username":"demo","password":"invented-secret"});
    let timeout = call(&negotiated);
    assert_eq!(timeout["ok"], false);
    let partial = &timeout["error"]["details"]["partial"];
    assert_eq!(partial["status"], 200);
    assert_eq!(partial["exchange"]["incomplete"], true);
    assert_eq!(partial["exchange"]["binary"], false);
    assert_eq!(partial["body"], "data: {\"ok\":true}\n\n");
    assert_eq!(partial["outcomes"], json!([]));
    draft["request"]["url"] = json!("https://shop.invalid/blob");
    let blob = call(&draft);
    assert_eq!(blob["data"]["exchange"]["binary"], true);
    assert_eq!(blob["data"]["body"], "[redacted]");
    draft["request"]["headers"] = json!([pair("Content-Type", "text/plain")]);
    draft["request"]["url"] = json!("https://shop.invalid/api/start");
    let redirected = call(&draft);
    assert_eq!(redirected["data"]["exchange"]["hops"][1]["method"], "GET");
    assert_eq!(redirected["data"]["headers"][0]["value"], "[redacted]");
    assert_eq!(redirected["data"]["body"], "[redacted]");
    draft["authorization"]["Shop/Orders"] = json!("none");
    draft["request"]["url"] = json!("https://shop.invalid/anonymous");
    draft["once"] = json!([]);
    assert_eq!(call(&draft)["data"]["status"], 204);
    draft["authorization"]["Shop/Orders"] = json!("hawk");
    assert_eq!(call(&draft)["ok"], false);
    assert_eq!(hits(), 10);
    assert!(!live.home.join(".mesa/default/api.json").exists());
}

#[test]
fn api_migration_roundtrip() {
    let live = Live::new();
    live.local_network();
    let call = |action: &str, input: &str| {
        let result = live.said(&["api", action, "--json"], input, &[]);
        assert!(!result.to_string().contains("canary"));
        result
    };
    let pasted = call(
        "import",
        r#"curl --disable --globoff --proto '=http,https' \
        -XPATCH --url 'https://example.invalid/ships?limit=2' \
        -H 'Authorization: Bearer canary' -H 'X-Tag: sea' -H 'X-Tag: tide' \
        --json '{"name":"Blue Bay"}' --max-time 2.5"#,
    );
    let request = &pasted["data"]["collections"][0]["requests"][0];
    assert_eq!(request["method"], "PATCH");
    assert_eq!(request["auth"], "blocked");
    assert_eq!(request["headers"][1]["value"], "sea");
    assert_eq!(request["headers"][2]["value"], "tide");
    assert_eq!(request["body"], r#"{"name":"Blue Bay"}"#);
    assert_eq!(request["settings"]["timeoutMs"], 2500);
    let form = call("import", "curl https://example.invalid -d a=1 -d b=2");
    let row = &form["data"]["collections"][0]["requests"][0];
    assert_eq!(row["method"], "POST");
    assert_eq!(row["body"], "a=1&b=2");
    for unsafe_input in [
        "-d @canary",
        "-H @canary",
        "-K canary",
        "--next",
        "-d $(canary)",
        "https://canary.invalid",
        "--insecure",
    ] {
        assert_eq!(
            call(
                "import",
                &format!("curl https://example.invalid {unsafe_input}")
            )["ok"],
            false
        );
    }
    let index = call(
        "import",
        r#"{"workspace":{"name":"canary","collections":[{"id":"port","name":"canary"}],"environments":[{"access":false}],"monitors":[{"url":"https://canary.invalid"}]}}"#,
    );
    let empty = call("import", r#"{"collections":[]}"#);
    assert_eq!(empty["data"]["sourceKind"], "Workspace");
    let refs = &index["data"]["references"];
    assert_eq!(refs[0]["status"], "Missing");
    assert_eq!(refs[1]["status"], "Requires access");
    assert_eq!(refs[2]["status"], "Unsupported");
    let wrapped = call(
        "import",
        r#"{"collection":{"info":{"_postman_id":"port"},"variable":[{"key":"login","value":"canary"}],"item":[{"request":"https://example.invalid?token={{login}}"}]}}"#,
    );
    let port = &wrapped["data"]["collections"][0];
    assert!(port["postmanId"].is_string());
    assert_eq!(refs[0]["postmanId"], port["postmanId"]);
    assert_eq!(port["variables"][0]["enabled"], false);
    let split = call(
        "import",
        r#"{
        "info":{"name":"Routes"},
        "item":[{"name":"List","request":{"method":"GET",
            "header":[{"key":"Authorization","value":"Basic {{login}}"}],
            "url":"https://example.invalid/list?token={{access}}"
        }}]
    }"#,
    );
    assert_eq!(
        split["data"]["credentialVariables"],
        json!(["access", "login"])
    );
    let events = call(
        "import",
        r#"{
        "info":{"name":"Routes"},
        "event":[{"listen":"test","script":{"exec":"pm.test('canary', () => { pm.response.to.have.status(201); });"}}],
        "item":[
            {"name":"Handled","request":"https://example.invalid/one"},
            {"name":"Blocked","request":"https://example.invalid/two",
             "event":[{"listen":"test","script":{"exec":["canary();"]}}]}
        ]
    }"#,
    );
    let items = &events["data"]["collections"][0]["requests"];
    assert_eq!(items[0]["checks"], json!([{"kind":"status","value":201}]));
    assert_eq!(items[1]["requiresScript"], true);
    assert_eq!(
        events["data"]["unsupported"],
        json!({"Requests blocked by unsupported scripts": 1})
    );
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let collection = r#"{
        "info":{"name":"Harbor","_postman_id":"harbor"},
        "event":[{"listen":"test","disabled":true,"script":{"exec":["canary"]}},
                 {"listen":"test","disabled":true,"script":{"exec":["canary"]}}],
        "auth":{"type":"bearer","value":"canary"},
        "item":[{"id":"buoy","request":"https://example.invalid","response":[{"body":"canary"}]}]
    }"#;
    for (name, content) in [
        ("West/collection.json", collection),
        (
            "East/collection.json",
            r#"{"info":{"name":"Harbor","_postman_id":"other"},"item":[]}"#,
        ),
        ("East/broken.json", "{canary"),
        ("../unsafe.json", collection),
        (
            "local.json",
            r#"{"name":"Local","values":[{"key":"login","value":"private-canary"}]}"#,
        ),
        (
            "routes.json",
            r#"{"info":{"name":"API"},"item":[{"request":{"method":"GET","url":"https://example.invalid","header":[{"key":"Authorization","value":"Basic {{login}}"}]}}]}"#,
        ),
        (
            "West/index.json",
            r#"{"collections":{"harbor":"canary"},"monitors":[{"id":"canary"}],"environments":["shared"],"globals":["shared"]}"#,
        ),
        (
            "env.json",
            r#"{"id":"shared","_postman_variable_scope":"environment","values":[]}"#,
        ),
        (
            "globals.json",
            r#"{"id":"shared","_postman_variable_scope":"globals","values":[]}"#,
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    let mut encoded = crate::common::identity::encode(&bytes)
        .replace('-', "+")
        .replace('_', "/");
    while !encoded.len().is_multiple_of(4) {
        encoded.push('=');
    }
    let inventory = call("archive", &format!("base64:{encoded}"));
    let entries = inventory["data"].as_array().expect("ZIP inventory");
    assert_eq!(entries.len(), 9);
    let listed = &entries[6]["data"]["references"];
    assert_eq!(listed[0]["file"], 1);
    assert_eq!(listed[1]["file"], 8);
    assert_eq!(listed[2]["file"], 9);
    assert_eq!(listed[3]["status"], "Unsupported");
    let shared = &entries[7]["data"]["environments"][0]["postmanId"];
    let listing = json!({"sourceKind":"Workspace","references":[
        {"kind":"Environment","status":"Missing","postmanId":shared},
        {"kind":"Globals","status":"Missing","postmanId":shared}
    ]});
    let env_source = json!({"sourceKind":entries[7]["data"]["sourceKind"],"postmanId":shared});
    let globals_source = json!({"sourceKind":entries[8]["data"]["sourceKind"],"postmanId":shared});
    let loose = |sources| call("plan", &json!({"sources":sources}).to_string())["data"][0].clone();
    let partial = loose(json!([listing, env_source]));
    assert_eq!(partial[0]["file"], 2);
    assert_eq!(partial[1]["status"], "Missing");
    let complete = loose(json!([listing, env_source, globals_source]));
    assert_eq!(complete[0]["file"], 2);
    assert_eq!(complete[1]["file"], 3);
    let ambiguous = loose(json!([listing, env_source, env_source, globals_source]));
    assert_eq!(ambiguous[0]["status"], "Multiple files");
    assert_eq!(ambiguous[1]["file"], 4);
    assert!(!inventory.to_string().contains("private-canary"));
    assert_eq!(
        entries[4]["data"]["environments"][0]["variables"][0]["enabled"],
        false
    );
    assert_eq!(entries[0]["file"], "West/collection.json");
    assert_eq!(entries[1]["file"], "East/collection.json");
    assert!(entries[2]["error"].is_string() && entries[3]["error"].is_string());
    let original = &entries[0]["data"];
    assert_eq!(
        original["resources"],
        json!([
            {"kind":"Disabled script marker","scope":"collection","status":"Preserved inertly"},
            {"kind":"Disabled script marker","scope":"collection","status":"Preserved inertly"},
            {"kind":"Authorization","scope":"collection","status":"Requires access"},
            {"kind":"Saved example","scope":"request","status":"Unsupported"}
        ])
    );
    let mut draft = original["collections"][0].clone();
    assert_eq!(
        draft["description"]
            .as_str()
            .unwrap()
            .matches("collection, test, disabled")
            .count(),
        2
    );
    let header = &draft["requests"][0]["headers"][0];
    assert_eq!(header["value"], "Bearer {{token}}");
    assert_eq!(header["enabled"], false);
    draft["name"] = json!("canary");
    draft["requests"][0]["url"] = json!("https://example.invalid/canary?canary=canary");
    draft["requests"][0]["body"] = json!("canary");
    let template = call("export", &draft.to_string());
    for (field, value) in [
        ("client", json!({"kind":"WebSocket","expected":""})),
        ("requiresScript", json!(true)),
        ("runnerHooks", json!({"waitMs": 5})),
    ] {
        let mut unsafe_template = draft.clone();
        unsafe_template["requests"][0][field] = value;
        assert_eq!(call("export", &unsafe_template.to_string())["ok"], false);
    }
    let imported = call("import", &template["data"].to_string());
    assert_eq!(
        imported["data"]["collections"][0]["requests"][0]["method"],
        "GET"
    );
    assert_eq!(call("list", "")["data"]["revision"], 0);
    assert_eq!(original["unsupported"], json!({"Saved examples":1}));
    let env = call(
        "import",
        r#"{"id":"bay","name":"Bay","_postman_variable_scope":"globals","values":[{"key":"token","value":"canary"}]}"#,
    );
    let workspace = json!({"id":"west","name":"West","collections":original["collections"],"environments":env["data"]["environments"]});
    let other = json!({"id":"east","name":"East","collections":[],"environments":[]});
    let before = call(
        "save",
        &json!({"revision":0,"workspaces":[workspace,other]}).to_string(),
    )["data"]
        .clone();
    let renamed = call(
        "import",
        r#"{"info":{"name":"Port","_postman_id":"harbor"},"item":[{"id":"buoy","request":"https://example.invalid/new"}]}"#,
    );
    let collision = call("import", r#"{"name":"Bay","id":"another","values":[]}"#);
    assert_eq!(call("import", "{canary")["ok"], false);
    let mut input = json!({"workspace":workspace,"incoming":{"collections":renamed["data"]["collections"],"environments":collision["data"]["environments"]}});
    let plan = |input: &serde_json::Value| call("plan", &input.to_string())["data"].clone();
    let copy = plan(&input);
    assert_eq!(copy[0]["matchKind"], "postmanId");
    assert_eq!(copy[0]["action"], "copy");
    assert_eq!(copy[1]["matchKind"], "name");
    assert_eq!(copy[1]["name"], "Bay (2)");
    input["all"] = json!("skip");
    assert!(
        plan(&input)
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["action"] == "skip")
    );
    input["all"] = json!("replace");
    let replace = plan(&input);
    assert_eq!(replace, plan(&input));
    assert_eq!(replace[0]["targetId"], workspace["collections"][0]["id"]);
    let request = &input["incoming"]["collections"][0]["requests"][0];
    assert_eq!(
        replace[0]["requestIds"][request["id"].as_str().unwrap()],
        workspace["collections"][0]["requests"][0]["id"]
    );
    assert_eq!(replace[1]["targetId"], workspace["environments"][0]["id"]);
    let mut merge = input.clone();
    merge["all"] = json!("merge");
    merge["workspace"]["environments"][0]["variables"] = json!([{"key":"host","value":"canary"}]);
    merge["incoming"]["environments"][0]["variables"] =
        json!([{"key":"host"},{"key":"fresh"},{"key":"dup"},{"key":"dup"}]);
    merge["incoming"]["collections"][0]["requests"][0]["name"] = json!("Renamed");
    merge["incoming"]["collections"][0]["requests"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"fresh","name":"Survey"}));
    let merged = plan(&merge);
    assert_eq!(merged[0]["action"], "merge");
    assert_eq!(merged[0]["additions"]["requests"], json!(["fresh"]));
    assert_eq!(merged[1]["additions"]["variables"], json!([1]));
    let mut contested = input.clone();
    contested["incoming"]["environments"] = json!([
        {"id":"one","name":"Bay"},{"id":"two","name":"Bay"}
    ]);
    let blocked = plan(&contested);
    for row in &blocked.as_array().unwrap()[1..] {
        assert_eq!(row["action"], "skip");
        assert_eq!(row["matchKind"], "ambiguous");
        assert!(row["targetId"].is_null());
    }
    contested["choices"] = json!({"two":"replace"});
    assert_eq!(call("plan", &contested.to_string())["ok"], false);
    contested["choices"] = json!({"two":"copy"});
    assert_eq!(plan(&contested)[2]["name"], "Bay (2)");
    assert_eq!(call("list", "")["data"], before);
    let mut updated = before.clone();
    let w = &mut updated["workspaces"][0];
    w["collections"] = input["incoming"]["collections"].clone();
    w["collections"][0]["id"] = replace[0]["targetId"].clone();
    w["collections"][0]["requests"][0]["id"] =
        replace[0]["requestIds"][request["id"].as_str().unwrap()].clone();
    let mut prior = workspace.clone();
    prior["collections"][0]["description"] = json!("private unsaved draft");
    updated["importUndo"] = json!({
        "revision":before["revision"], "counts":"1 replaced",
        "destinations":[{"before":prior,"draft":updated["workspaces"][0]}]
    });
    let mut unsafe_undo = updated.clone();
    unsafe_undo["importUndo"]["destinations"][0]["before"]["collections"][0]["variables"] =
        json!([{"key":"token","value":"canary","enabled":true,"description":""}]);
    assert_eq!(
        call("save", &unsafe_undo.to_string())["error"]["code"],
        "usage"
    );
    let header =
        json!({"key":"Authorization","value":"Bearer {{login}}","enabled":true,"description":""});
    for side in ["before", "draft"] {
        for preset in [false, true] {
            let mut unsafe_undo = updated.clone();
            let destination = &mut unsafe_undo["workspaces"][0];
            if preset {
                destination["presets"] = json!([{"kind":"headers","name":"Login","rows":[header]}]);
            } else {
                destination["collections"][0]["requests"][0]["headers"] = json!([header]);
            }
            let entry = &mut unsafe_undo["importUndo"]["destinations"][0];
            entry["before"]["collections"] = json!([]);
            entry["draft"]["collections"] = json!([]);
            entry[side]["environments"][0]["variables"] = json!([
                {"key":"login","value":"private-canary","enabled":true,"description":""}
            ]);
            let rejected = call("save", &unsafe_undo.to_string());
            assert_eq!(
                rejected["error"]["details"]["reason"],
                "invalid_import_undo"
            );
        }
    }
    let mut unnamed = updated.clone();
    unnamed["importUndo"]["destinations"][0]["before"]["collections"][0]["requests"][0]["name"] =
        json!("");
    assert_eq!(
        call("save", &unnamed.to_string())["error"]["details"]["reason"],
        "invalid_import_undo"
    );
    unnamed.as_object_mut().unwrap().remove("importUndo");
    unnamed["workspaces"][0]["collections"][0]["requests"][0]["name"] = json!("");
    let invalid_library = call("save", &unnamed.to_string());
    assert_eq!(invalid_library["error"]["code"], "usage");
    assert!(invalid_library["error"]["details"]["reason"].is_null());
    assert_eq!(call("list", "")["data"], before);
    let applied = call("save", &updated.to_string());
    assert_eq!(
        applied["data"]["workspaces"][0]["collections"][0]["name"],
        "Port"
    );
    assert_eq!(
        call("save", &updated.to_string())["error"]["code"],
        "conflict"
    );
    let file = live.home.join(".mesa/default/api.json");
    let disk = std::fs::read_to_string(&file).unwrap();
    assert!(!disk.contains("private unsaved draft") && !disk.contains("importUndo"));
    let mut reopened = call("list", "")["data"].clone();
    assert_eq!(reopened, applied["data"]);
    assert_eq!(reopened["importUndo"]["revision"], 2);
    assert_eq!(reopened["importUndo"]["destinations"][0]["before"], prior);
    let mut stale = updated.clone();
    stale["revision"] = json!(2);
    assert_eq!(call("save", &stale.to_string())["ok"], false);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), disk);
    reopened["workspaces"][0] = reopened["importUndo"]["destinations"][0]["before"].take();
    reopened.as_object_mut().unwrap().remove("importUndo");
    assert_eq!(call("save", &reopened.to_string())["data"]["revision"], 3);
    assert_eq!(
        call("list", "")["data"]["workspaces"],
        json!([prior, other])
    );
    assert!(
        !std::fs::read_to_string(file)
            .unwrap()
            .contains("sealedUndo")
    );
}

#[test]
fn api_backend_sync() {
    let live = Live::new();
    live.tool("lsof", "exit 1");
    let root = live.home.join("code/lantern-cove");
    let file = root.join("openapi.json");
    let draft = |stdin: &str| {
        let answer = live.said(&["api", "draft", "lantern-cove", "--json"], stdin, &[]);
        assert_eq!(answer["ok"], true, "{answer}");
        assert!(!answer.to_string().contains("do-not-copy"));
        answer["data"].clone()
    };
    let mut spec = json!({"openapi":"3.1.0","servers":[{"url":"http://localhost:4242"}],
        "paths":{"/ships":{"get":{"responses":{"200":{}}}}}});
    std::fs::write(&file, spec.to_string()).unwrap();
    let first = draft("");
    assert_eq!(first["created"], 1);
    assert_eq!(first["collection"]["requests"].as_array().unwrap().len(), 1);
    assert_eq!(draft(""), first);
    // A same-name import must not acquire the checkout's stable ID, even after detach.
    let mut collision = json!({
        "workspace":{"collections":[first["collection"]],"environments":[]},
        "incoming":{"collections":[{"id":"outside","name":first["collection"]["name"]}],"environments":[]}
    });
    let plan =
        |data: &serde_json::Value| live.said(&["api", "plan", "--json"], &data.to_string(), &[]);
    let preview = plan(&collision);
    assert_eq!(preview["data"][0]["matchKind"], "backend");
    assert_eq!(preview["data"][0]["action"], "copy");
    assert!(preview["data"][0]["targetId"].is_null());
    collision["all"] = json!("replace");
    assert_eq!(plan(&collision)["data"][0]["action"], "skip");
    collision["choices"] = json!({"outside":"replace"});
    assert_eq!(plan(&collision)["ok"], false);
    let mut status = live.json(&["git", "status", "lantern-cove", "--json"], &[])["data"].clone();
    status["known"] = first["revision"].clone();
    assert_eq!(draft(&status.to_string()), json!({"unchanged":true}));
    live.git(&root, &["add", "openapi.json"]);
    live.git(&root, &["commit", "-m", "Baseline"]);
    spec["components"] = json!({"securitySchemes":{"auth":{"type":"http","scheme":"bearer"}}});
    spec["paths"]["/ships"]["get"]["summary"] = json!("List ships");
    spec["paths"]["/ships"]["post"] = json!({
        "security":[{"auth":[]}],
        "requestBody":{"content":{"application/json":{"example":{"token":"do-not-copy"},
            "schema":{"properties":{"size":{"type":"integer"}}}}}},
        "responses":{"201":{}}
    });
    std::fs::write(&file, spec.to_string()).unwrap();
    let next = draft("");
    assert_eq!(next["created"], 1);
    assert_eq!(next["changed"], 1);
    assert_eq!(next["collection"]["id"], first["collection"]["id"]);
    let request = &next["collection"]["requests"][1];
    assert_eq!(request["url"], "{{baseUrl}}/ships");
    assert_eq!(
        next["collection"]["variables"][0]["value"],
        "http://localhost:4242"
    );
    assert_eq!(request["headers"][0]["value"], "Bearer {{token}}");
    assert_eq!(request["body"], r#"{"size":1}"#);
    assert_eq!(
        request["description"],
        "The JSON body is inferred from its schema. The credential is a placeholder."
    );
    assert_eq!(request["checks"][0]["value"], 201);
    assert_eq!(
        next["owners"][request["id"].as_str().unwrap()],
        "openapi.json"
    );
    let other = live.root.join("other");
    live.git(
        &root,
        &["worktree", "add", "-b", "other", other.to_str().unwrap()],
    );
    std::fs::write(
        other.join("swagger.yaml"),
        r#"
openapi: 3.0.3
servers:
  - url: http://localhost:4343
paths:
  /ships/{id}:
    patch:
      parameters:
        - name: id
          in: path
          schema:
            type: integer
"#,
    )
    .unwrap();
    let other_draft = live.json(
        &[
            "api",
            "draft",
            "lantern-cove",
            "--checkout",
            other.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    let other_collection = &other_draft["data"]["collection"];
    assert_ne!(other_collection["id"], next["collection"]["id"]);
    assert_eq!(
        other_collection["requests"][0]["url"],
        "{{baseUrl}}/ships/{{id}}"
    );
    assert_eq!(
        other_draft["data"]["server"],
        json!({"url":"http://localhost:4343","running":false})
    );
    assert!(
        other_collection["requests"][0]["description"]
            .as_str()
            .unwrap()
            .contains("integer")
    );
    let routes = root.join("routes.ts");
    std::fs::write(
        &routes,
        r#"
        // app.get('/do-not-copy', ignored);
        /*
        app.get('/do-not-copy', ignored);
        */
        const snippet = `
        app.get('/do-not-copy', ignored);
        `;
        app.get('/ships', list);
        router.patch('/ships/:id', verifyJwt, update);
        app.post('/ships', create);
        app.get('/do-not-copy' + part, ignored);
        app.listen(4545);
        throw new Error('do-not-copy');
    "#,
    )
    .unwrap();
    let mixed = draft("");
    assert_eq!(mixed["collection"]["requests"].as_array().unwrap().len(), 3);
    assert_eq!(mixed["collection"]["requests"][1], *request);
    let patch = &mixed["collection"]["requests"][2];
    assert_eq!(patch["url"], "http://localhost:4545/ships/{{id}}");
    assert_eq!(patch["headers"][0]["value"], "Bearer {{token}}");
    assert_eq!(patch["checks"][0]["value"], 200);
    assert_eq!(patch["body"], "{}");
    assert_eq!(
        patch["description"],
        "The route and its inputs are inferred. Status 200 is assumed. The JSON body is an empty \
         placeholder. Supply {{id}} (string) before sending. The credential is a placeholder."
    );
    assert_eq!(draft(""), mixed);
    let moved = root.join("moved.ts");
    std::fs::rename(&routes, &moved).unwrap();
    let renamed = draft("");
    assert_eq!(renamed["owners"][patch["id"].as_str().unwrap()], "moved.ts");
    assert_eq!(renamed["collection"], mixed["collection"]);
    std::fs::write(
        &moved,
        "app.get('/ships', list);\napp.listen(4545);\napp.listen(4343);",
    )
    .unwrap();
    std::fs::write(&file, r#"{"openapi":"3.0.0","paths":{}}"#).unwrap();
    let ambiguous = draft("");
    assert_eq!(
        ambiguous["collection"]["requests"][0]["url"],
        "{{baseUrl}}/ships"
    );
    std::fs::write(&file, spec.to_string()).unwrap();
    std::fs::remove_file(moved).unwrap();
    let previous = json!({"changes":[{"path":"openapi.json","index":" ","workingTree":"M"}],
        "owners":mixed["owners"]});
    assert_eq!(
        draft(&previous.to_string())["retired"],
        json!([patch["id"]])
    );
    let app = other.join("main.py");
    std::fs::write(
        &app,
        r#"
        @router.patch("/ships/{id}", status_code=202)
        async def update(id: int, active: bool, token: str = "do-not-copy"):
            pass
        @app.route("/cargo/<int:id>", methods=["GET", "POST"])
        def cargo(id):
            pass
        uvicorn.run(app, port=4343)
    "#,
    )
    .unwrap();
    std::fs::remove_file(other.join("swagger.yaml")).unwrap();
    let python = live.json(
        &[
            "api",
            "draft",
            "lantern-cove",
            "--checkout",
            other.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert!(!python.to_string().contains("do-not-copy"));
    assert_eq!(python["data"]["created"], 3);
    let typed = &python["data"]["collection"]["requests"][0];
    assert_eq!(typed["id"], other_collection["requests"][0]["id"]);
    assert_ne!(typed["id"], patch["id"]);
    assert_eq!(typed["checks"][0]["value"], 202);
    assert_eq!(typed["url"], "{{baseUrl}}/ships/{{id}}?active={{active}}");
    assert!(typed["description"].as_str().unwrap().contains("boolean"));

    std::fs::write(&file, r#"{"info":{"name":"do-not-copy"},"item":[]}"#).unwrap();
    let invalid = draft("");
    assert!(
        invalid["warnings"][0]
            .as_str()
            .unwrap()
            .contains("OpenAPI 3")
    );
    assert_eq!(invalid["retired"], json!([]));
    // A queued Git deletion cannot retire restored operations, even after a parse failure.
    let mut stale = json!({"changes":[{"path":"openapi.json","index":"D","workingTree":" "}],
        "owners":next["owners"],"known":invalid["revision"]});
    let unreadable = draft(&stale.to_string());
    assert_eq!(unreadable["retired"], json!([]));
    assert_eq!(unreadable["compared"], json!([]));
    stale["known"] = unreadable["revision"].clone();
    std::fs::write(&file, spec.to_string()).unwrap();
    let recovered = draft(&stale.to_string());
    assert_eq!(recovered["collection"], next["collection"]);
    assert_eq!(recovered["sources"], next["sources"]);
    assert_eq!(recovered["retired"], json!([]));
    std::fs::remove_file(file).unwrap();
    assert_eq!(
        draft("")["retired"][0],
        first["collection"]["requests"][0]["id"]
    );
    assert!(!live.home.join(".mesa/default/api.json").exists());

    // An explicit library save retains links without storing the input document.
    // Both POSTs are new relative to Git, but only one will change its path.
    spec["paths"]["/cargo"] = json!({"post":{}});
    std::fs::write(root.join("openapi.json"), spec.to_string()).unwrap();
    let next = draft("");
    let mut linked = next["collection"].clone();
    linked["origin"] = json!({"project":"lantern-cove","session":"aaaaaaaa","file":"openapi.json",
        "owners":next["owners"],"head":next["head"],"accepted":next["versions"],
        "baseUrl":"http://localhost:4242"});
    let library = json!({"revision":0,"workspaces":[{"id":"w","name":"Local",
        "collections":[linked],"environments":[]}]});
    let saved = live.said(&["api", "save", "--json"], &library.to_string(), &[]);
    assert_eq!(
        saved["data"]["workspaces"][0]["collections"][0], linked,
        "{saved}"
    );
    let renamed = spec.to_string().replace("/ships", "/vessels");
    live.git(&root, &["mv", "openapi.json", "new-openapi.json"]);
    std::fs::write(root.join("new-openapi.json"), renamed).unwrap();
    let moved = draft("");
    assert_eq!(moved["moves"].as_object().unwrap().len(), 2, "{moved}");
    assert_eq!(moved["created"], 1); // /cargo is still new relative to Git.
    assert_eq!(moved["changed"], 2);
    assert_eq!(moved["retired"], json!([]));
    // Keeping the old GET after retirement must not link it to another GET later.
    let mut library = saved["data"].clone();
    let get = first["collection"]["requests"][0]["id"].as_str().unwrap();
    library["workspaces"][0]["collections"][0]["origin"]["accepted"][get] = json!("retired");
    assert_eq!(
        live.said(&["api", "save", "--json"], &library.to_string(), &[])["ok"],
        true
    );
    spec["paths"].as_object_mut().unwrap().remove("/ships");
    spec["paths"]["/other"] = json!({"get":{}});
    std::fs::write(root.join("new-openapi.json"), spec.to_string()).unwrap();
    let stale = draft("");
    assert_eq!(stale["moves"], json!({}), "{stale}");
    std::fs::remove_file(root.join("new-openapi.json")).unwrap();
    // A clean branch after restart still reconciles a linked file.
    live.git(&root, &["add", "-u"]);
    live.git(&root, &["commit", "-m", "Retire ships"]);
    assert_eq!(draft("")["retired"].as_array().unwrap().len(), 3);
}

#[test]
fn api_backend_sync_follows_cumulative_renames_without_reusing_accepted_moves() {
    let live = Live::new();
    let root = live.home.join("code/lantern-cove");
    let branch = live.root.join("reef");
    // Keep enough unchanged lines for Git to detect the rename across the route edit.
    let routes = "import { app } from './server';\nimport { list } from './ships';\napp.get('/ships', list);\n";
    std::fs::write(root.join("a.ts"), routes).unwrap();
    live.git(&root, &["add", "a.ts"]);
    live.git(&root, &["commit", "-m", "List ships"]);
    live.git(
        &root,
        &["worktree", "add", "-b", "reef", branch.to_str().unwrap()],
    );
    let draft = || {
        let response = live.json(
            &[
                "api",
                "draft",
                "lantern-cove",
                "--checkout",
                branch.to_str().unwrap(),
                "--json",
            ],
            &[],
        );
        assert_eq!(response["ok"], true, "{response}");
        response["data"].clone()
    };
    let save = |data: &serde_json::Value, revision: u64| {
        let mut linked = data["collection"].clone();
        linked["origin"] = json!({"project":"lantern-cove","session":"aaaaaaaa","file":data["sources"][0]["path"],
            "owners":data["owners"],"head":data["head"],"accepted":data["versions"]});
        let library = json!({"revision":revision,"workspaces":[{"id":"w","name":"Local",
            "collections":[linked],"environments":[]}]});
        let saved = live.said(&["api", "save", "--json"], &library.to_string(), &[]);
        assert_eq!(saved["ok"], true, "{saved}");
        saved["data"]["revision"].as_u64().unwrap()
    };
    live.git(&branch, &["mv", "a.ts", "b.ts"]);
    live.git(&branch, &["commit", "-m", "Move to b"]);
    let first = draft();
    let revision = save(&first, 0);
    live.git(&branch, &["mv", "b.ts", "c.ts"]);
    let renamed = routes.replace("/ships', list", "/vessels', list");
    std::fs::write(branch.join("c.ts"), &renamed).unwrap();
    live.git(&branch, &["commit", "-am", "Move to c and rename route"]);
    let moved = draft();
    let old = first["collection"]["requests"][0]["id"].as_str().unwrap();
    assert_eq!(
        moved["moves"][old], moved["collection"]["requests"][0]["id"],
        "{moved}"
    );
    assert_eq!(moved["changed"], 1);
    assert_eq!(moved["created"], 0);
    assert_eq!(moved["retired"], json!([]));

    save(&moved, revision);
    std::fs::write(
        branch.join("c.ts"),
        format!("{renamed}app.get('/cargo', list);\n"),
    )
    .unwrap();
    let added = draft();
    assert_eq!(added["moves"], json!({}), "{added}");
    assert_eq!(added["changed"], 0);
    assert_eq!(added["created"], 2); // Both routes are new since the branch forked.
}

#[test]
fn api_backend_sync_follows_each_checkout_port_and_its_commits() {
    let live = Live::new();
    let root = live.home.join("code/lantern-cove");
    let other = root.join("reef");
    live.git(
        &root,
        &["worktree", "add", "-b", "reef", other.to_str().unwrap()],
    );
    live.session("aaaaaaaa", json!({}));
    live.session(
        "bbbbbbbb",
        json!({"worktree":{"path":other.to_str().unwrap(),"branch":"reef","base":"main"}}),
    );
    live.write(
        ".mesa/default/sessions/logs/aaaaaaaa.log",
        "API on http://localhost:4242/\n",
    );
    live.write(
        ".mesa/default/sessions/logs/bbbbbbbb.log",
        "Old http://localhost:4242/ and API on http://localhost:4343/\n",
    );
    let spec = json!({"openapi":"3.0.0","servers":[{"url":"https://localhost:4242"}],
        "paths":{"/ships":{"get":{}, "post":{}}}});
    for checkout in [&root, &other] {
        std::fs::write(checkout.join("openapi.json"), spec.to_string()).unwrap();
    }
    let draft = |checkout: &std::path::Path, stdin: &str| {
        let answer = live.said(
            &[
                "api",
                "draft",
                "lantern-cove",
                "--checkout",
                checkout.to_str().unwrap(),
                "--json",
            ],
            stdin,
            &[],
        );
        assert_eq!(answer["ok"], true, "{answer}");
        answer["data"].clone()
    };
    for failure in ["echo unavailable >&2; exit 1", "exit 2"] {
        live.tool("lsof", failure);
        assert_eq!(draft(&other, "")["collection"]["variables"], json!([]));
    }
    live.tool("lsof", "exit 1");
    let stopped = draft(&other, "");
    assert_eq!(
        stopped["server"],
        json!({"url":"https://localhost:4242","running":false})
    );
    // The declared port has no matching log. Ownership alone must invalidate a cached draft.
    let mut scan = json!({"changes":[{"path":"openapi.json","index":"?","workingTree":"?"}]});
    live.write(".mesa/default/sessions/logs/bbbbbbbb.log", "");
    let offline = draft(&other, &scan.to_string());
    assert_eq!(offline["server"], stopped["server"]);
    scan["known"] = offline["revision"].clone();
    assert_eq!(draft(&other, &scan.to_string()), json!({"unchanged":true}));
    live.tool(
        "lsof",
        &format!(
            r#"case "$*" in
  *"-d cwd"*) echo 'p10
n{}
p20
n{}' ;;
  *) echo 'p10
n*:4242
p20
n127.0.0.1:4343
n127.0.0.1:4444' ;;
esac"#,
            root.display(),
            other.display()
        ),
    );
    let occupied = draft(&other, &scan.to_string());
    assert_eq!(occupied["collection"]["variables"], json!([]));
    scan["known"] = occupied["revision"].clone();
    assert_eq!(draft(&other, &scan.to_string()), json!({"unchanged":true}));
    live.write(
        ".mesa/default/sessions/logs/bbbbbbbb.log",
        "Old http://localhost:4242/ and API on http://localhost:4343/\n",
    );
    assert_eq!(
        draft(&other, &scan.to_string())["server"]["url"],
        "http://localhost:4343"
    );
    let (first, second) = std::thread::scope(|scope| {
        let parent = scope.spawn(|| draft(&root, ""));
        let child = draft(&other, "");
        (parent.join().unwrap(), child)
    });
    for (draft, url) in [
        (&first, "https://localhost:4242"),
        (&second, "http://localhost:4343"),
    ] {
        assert_eq!(draft["server"], json!({"url":url,"running":true}));
        assert_eq!(draft["collection"]["variables"][0]["value"], url);
        assert_eq!(draft["created"], 2);
    }
    assert_ne!(first["collection"]["id"], second["collection"]["id"]);
    // A stale log and declaration cannot claim the nested worktree's listener.
    std::fs::write(
        root.join("openapi.json"),
        spec.to_string().replace("4242", "4343"),
    )
    .unwrap();
    for log in ["Old http://localhost:4343/\n", ""] {
        live.write(".mesa/default/sessions/logs/aaaaaaaa.log", log);
        let blocked = draft(&root, "");
        assert!(blocked["server"].is_null());
        assert_eq!(blocked["collection"]["variables"], json!([]));
        assert!(
            blocked["warnings"]
                .to_string()
                .contains("declared listener")
        );
    }
    live.write(
        ".mesa/default/sessions/logs/bbbbbbbb.log",
        "http://localhost:4343/ and http://localhost:4444/\n",
    );
    let ambiguous = draft(&other, "");
    assert!(ambiguous["server"].is_null());
    assert!(ambiguous["warnings"].to_string().contains("Choose one"));
    assert_eq!(ambiguous["collection"]["variables"], json!([]));
    live.write(
        ".mesa/default/sessions/logs/bbbbbbbb.log",
        "http://localhost:4343/\n",
    );
    // Starting the server moves the variable and leaves every request as it was.
    assert_eq!(second["versions"], stopped["versions"]);
    assert!(second["warnings"].to_string().contains("serves"));

    live.git(&other, &["add", "openapi.json"]);
    live.git(&other, &["commit", "-m", "Add ships"]);
    let committed = draft(&other, "");
    assert_eq!(committed["created"], 2);
    assert_eq!(committed["collection"], second["collection"]);
    std::fs::create_dir(other.join("api")).unwrap();
    live.git(&other, &["mv", "openapi.json", "api/openapi.json"]);
    live.git(&other, &["commit", "-m", "Move the contract"]);
    let kept = json!({"changes":[], "owners":second["owners"]}).to_string();
    let moved = draft(&other, &kept);
    assert_eq!(moved["retired"], json!([]));
    assert_eq!(moved["collection"], second["collection"]);
    let mut less = spec;
    less["paths"]["/ships"]
        .as_object_mut()
        .unwrap()
        .remove("post");
    std::fs::write(other.join("api/openapi.json"), less.to_string()).unwrap();
    live.git(&other, &["commit", "-am", "Remove a route"]);
    let removed = draft(&other, &kept);
    assert_eq!(removed["created"], 1);
    assert_eq!(removed["retired"].as_array().unwrap().len(), 1);
    assert!(!live.home.join(".mesa/default/api.json").exists());
}

#[test]
fn api_backend_draft_separates_credentials_and_omits_password_examples() {
    let live = Live::new();
    let pin = json!({"type":"string", "format":"password"});
    let spec = json!({
        "openapi":"3.1.0",
        "servers":[{"url":"https://example.test"}],
        "components":{"securitySchemes":{
            "login":{"type":"http","scheme":"bearer"},
            "access":{"type":"apiKey","in":"header","name":"X-Access"}
        }},
        "security":[{"login":[]}],
        "paths":{
            "/invites/{token}":{"post":{
                "parameters":[{"in":"query","name":"token2","required":true}],
                "requestBody":{"content":{"application/json":{
                    "schema":{"properties":{"size":{"type":"integer"},"pin":pin}},
                    "example":{"size":3,"pin":"do-not-copy"}
                }}}
            }},
            "/members":{"put":{
                "security":[{"access":[]}],
                "parameters":[{"in":"query","name":"apiKey","required":true}],
                "requestBody":{"content":{"application/json":{"schema":{
                    "properties":{"entries":{"type":"array","items":{"properties":{"pin":pin}}}},
                    "example":{"entries":[{"pin":"do-not-copy"}]}
                }}}}
            }},
            "/login":{"patch":{
                "requestBody":{"content":{"application/json":{"schema":{
                    "properties":{"pin":pin,"active":{"type":"boolean"}}
                }}}}
            }}
        }
    });
    std::fs::write(
        live.home.join("code/lantern-cove/openapi.json"),
        spec.to_string(),
    )
    .unwrap();
    let answer = live.said(&["api", "draft", "lantern-cove", "--json"], "", &[]);
    assert_eq!(answer["ok"], true, "{answer}");
    assert!(!answer.to_string().contains("do-not-copy"));
    let requests = answer["data"]["collection"]["requests"].as_array().unwrap();
    let request = |method: &str| requests.iter().find(|r| r["method"] == method).unwrap();
    let invite = request("POST");
    assert_eq!(
        invite["url"],
        "https://example.test/invites/{{token}}?token2={{token2}}"
    );
    assert_eq!(invite["headers"][0]["value"], "Bearer {{token3}}");
    assert_eq!(invite["body"], r#"{"size":1}"#);
    let members = request("PUT");
    assert_eq!(
        members["url"],
        "https://example.test/members?apiKey={{apiKey}}"
    );
    assert_eq!(members["headers"][0]["value"], "{{apiKey2}}");
    assert_eq!(members["body"], "{}");
    assert_eq!(request("PATCH")["body"], r#"{"active":true}"#);
}

fn exchange_curl(live: &Live) {
    live.tool(
        "curl",
        r#"[ "$*" = "-q -K -" ] || exit 97
input=$(cat)
case "$input" in
  *'tlsv1.3'*) exit 4 ;;
  *'url = "http://127.0.0.1:'*) printf '%s\n' "$input" | /usr/bin/curl -q --noproxy '*' -K - ;;
  *) exit 98 ;;
esac"#,
    );
}

#[test]
fn api_exchange_replay_authentication() {
    let live = Live::new();
    let origin = crate::common::http::serve(&live, |request| {
        let auth = request.header("authorization").unwrap_or_default();
        let ok = match request.line.split_whitespace().nth(1)? {
            "/basic" => auth == "Basic YWxpY2U6ZXhhbXBsZQ==",
            "/digest" if auth.is_empty() => {
                return Some((
                    401,
                    "WWW-Authenticate: Digest realm=\"local\", nonce=\"made-up\", qop=\"auth\"\r\n"
                        .into(),
                    vec![],
                ));
            }
            "/digest" => auth.starts_with("Digest ") && auth.contains("response="),
            "/aws" => {
                auth.starts_with("AWS4-HMAC-SHA256 Credential=invented-id/")
                    && auth.contains("/us-east-1/execute-api/aws4_request")
                    && auth.contains("Signature=")
                    && request.header("x-amz-security-token") == Some("invented-session")
            }
            "/ntlm" => auth.starts_with("NTLM TlRMTVNTUA"),
            "/key" => request.header("x-shop") == Some("invented-key"),
            "/bearer" => auth == "Bearer invented-jwt",
            "/redirect" => {
                return Some((
                    307,
                    "Location: http://127.0.0.1:1/blocked\r\n".into(),
                    vec![],
                ));
            }
            _ => false,
        };
        let echo = request.header("x-shop").unwrap_or(auth);
        Some((
            if ok { 200 } else { 403 },
            format!("X-Echo: {echo}\r\n"),
            echo.as_bytes().to_vec(),
        ))
    });
    exchange_curl(&live);
    let mut input = json!({
        "request":{"id":"r","name":"Check","folder":"A/B","description":"","method":"GET",
            "url":format!("{origin}/basic"),"headers":[],"body":"","auth":"inherit",
            "settings":{"timeoutMs":5000,"followRedirects":true,"maxRedirects":2,
                "verifyTls":true,"httpVersion":"Auto"}},
        "variables":[], "authorization":{"":"digest","A":"basic"},
        "connection":{"origin":origin,"credentials":{"username":"alice","password":"example"}}
    });
    let send = |data: &serde_json::Value| {
        let (_, out, err) = live.run(&["api", "send", "--json"], &data.to_string(), &[]);
        for secret in [
            "invented-",
            "alice",
            "example",
            "YWxpY2U6",
            "TlRMTVNTUA",
            "Signature=",
            "response=",
        ] {
            assert!(!out.contains(secret) && !err.contains(secret));
        }
        serde_json::from_str::<serde_json::Value>(&out).unwrap()
    };
    let check = |data: &serde_json::Value| {
        let reply = send(data);
        assert_eq!(reply["data"]["status"], 200, "{reply}");
        assert_eq!(reply["data"]["body"], "[redacted]");
        assert_eq!(reply["data"]["headers"][0]["value"], "[redacted]");
    };
    check(&input);
    input["connection"]["origin"] = json!("https://other.invalid");
    assert_eq!(send(&input)["ok"], false);
    input["connection"]["origin"] = json!(origin);
    input["request"]["url"] = json!(format!("{origin}/redirect"));
    assert!(
        send(&input)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("different origin")
    );
    input["request"]["headers"] = json!([{"key":"Authorization","value":"Bearer invented-override","enabled":true,"description":""}]);
    assert!(
        send(&input)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("conflicting")
    );
    input["request"]["headers"] = json!([]);
    for method in ["digest", "ntlm"] {
        input["request"]["auth"] = json!(method);
        input["request"]["url"] = json!(format!("{origin}/{method}"));
        check(&input);
    }
    input["request"]["auth"] = json!("awsSigV4");
    input["request"]["url"] = json!(format!("{origin}/aws"));
    input["connection"]["credentials"] = json!({"accessKey":"invented-id","secretKey":"invented-secret",
        "region":"us-east-1","service":"execute-api","sessionToken":"invented-session"});
    check(&input);
    input["connection"]["credentials"]["service"] = json!("bad\nurl");
    assert_eq!(send(&input)["ok"], false);
    input["connection"] = json!({"origin":origin});
    assert_eq!(send(&input)["ok"], false);
    input["request"]["auth"] = json!("inherit");
    for (path, key, value) in [
        ("key", "X-Shop", "{{login}}"),
        ("bearer", "Authorization", "Bearer {{login}}"),
    ] {
        input["authorization"]["A"] = json!({"key":key,"value":value,"enabled":true,"description": if path == "key" {"API key authorization"} else {""}});
        input["once"] = json!([{"key":"login","value": if path == "key" {"invented-key"} else {"invented-jwt"},"enabled":true,"description":""}]);
        input["request"]["url"] = json!(format!("{origin}/{path}"));
        check(&input);
    }
    assert!(!live.home.join(".mesa/default/api.json").exists());
}

#[test]
fn api_exchange_replay_providers() {
    use crate::common::{identity::encode, touch::base64};
    use ring::hmac;
    const SECRET: &str = "invented-signing-secret-for-local-test-only";
    let live = Live::new();
    let origin = crate::common::http::serve(&live, |request| {
        let auth = request.header("authorization")?;
        let ok = match request.line.split_whitespace().nth(1)? {
            "/jwt" => {
                let (message, signature) = auth.strip_prefix("Bearer ")?.rsplit_once('.')?;
                let key = hmac::Key::new(hmac::HMAC_SHA256, SECRET.as_bytes());
                encode(hmac::sign(&key, message.as_bytes()).as_ref()) == signature
            }
            "/oauth2" => auth == "Bearer invented-access",
            "/oauth1" => auth.starts_with("OAuth ") && auth.contains("oauth_signature=\""),
            "/hawk" => {
                let field = |name: &str| auth.split_once(name)?.1.split_once('"').map(|p| p.0);
                let time = field("ts=\"")?;
                let nonce = field("nonce=\"")?;
                let port = request.header("host")?.split_once(':')?.1;
                let text =
                    format!("hawk.1.header\n{time}\n{nonce}\nGET\n/hawk\n127.0.0.1\n{port}\n\n\n");
                let key = hmac::Key::new(hmac::HMAC_SHA256, SECRET.as_bytes());
                base64(hmac::sign(&key, text.as_bytes()).as_ref()) == field("mac=\"")?
            }
            "/edgeGrid" => auth.starts_with("EG1-HMAC-SHA256 ") && auth.contains(";signature="),
            "/asap" => auth.starts_with("Bearer ey") && auth.matches('.').count() == 2,
            _ => false,
        };
        Some((
            if ok { 200 } else { 403 },
            format!("X-Echo: {auth}\r\n"),
            auth.as_bytes().to_vec(),
        ))
    });
    exchange_curl(&live);
    let key = std::process::Command::new("openssl")
        .args([
            "genpkey",
            "-algorithm",
            "RSA",
            "-pkeyopt",
            "rsa_keygen_bits:2048",
        ])
        .output()
        .unwrap();
    assert!(key.status.success());
    let der = String::from_utf8(key.stdout)
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('-'))
        .collect::<String>();
    let send = |data: &serde_json::Value| {
        let (_, out, err) = live.run(&["api", "send", "--json"], &data.to_string(), &[]);
        for private in [
            "invented-",
            "Bearer ey",
            "oauth_signature=",
            "EG1-HMAC",
            der.as_str(),
        ] {
            assert!(!out.contains(private) && !err.contains(private));
        }
        serde_json::from_str::<serde_json::Value>(&out).unwrap()
    };
    for (scheme, credentials) in [
        (
            "jwt",
            json!({"issuer":"invented-id","audience":"invented-app","signingSecret":SECRET}),
        ),
        (
            "asap",
            json!({"issuer":"invented-id","audience":"invented-app","keyId":"invented-id/key","privateKey":der}),
        ),
        (
            "oauth1",
            json!({"consumerKey":"invented-client","consumerSecret":SECRET,"token":"invented-token","tokenSecret":SECRET}),
        ),
        ("oauth2", json!({"accessToken":"invented-access"})),
        ("hawk", json!({"hawkId":"invented-id","hawkKey":SECRET})),
        (
            "edgeGrid",
            json!({"clientToken":"invented-client","clientSecret":SECRET,"accessToken":"invented-access"}),
        ),
    ] {
        let mut input = json!({
            "request":{"id":"r","name":"Check","folder":"A","description":"","method":"GET",
                "url":format!("{origin}/{scheme}"),"headers":[],"body":"","auth":"inherit",
                "settings":{"timeoutMs":5000,"followRedirects":true,"maxRedirects":2,
                    "verifyTls":true,"httpVersion":"Auto"}},
            "variables":[], "authorization":{"A":scheme},
            "connection":{"origin":origin,"credentials":credentials}
        });
        let reply = send(&input);
        assert_eq!(reply["data"]["status"], 200, "{scheme}");
        assert_eq!(reply["data"]["body"], "[redacted]");
        assert_eq!(reply["data"]["headers"][0]["value"], "[redacted]");
        input["request"]["auth"] = json!(scheme);
        if matches!(scheme, "oauth1" | "hawk" | "edgeGrid") {
            input["request"]["body"] = json!("unsigned");
            assert!(
                send(&input)["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("without a body")
            );
            input["request"]["body"] = json!("");
        }
        if scheme == "oauth2" {
            input["connection"]["origin"] = json!("https://127.0.0.1:1");
            input["request"]["url"] = json!("https://127.0.0.1:1/oauth2");
            input["request"]["settings"]["verifyTls"] = json!(false);
            assert!(
                send(&input)["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("verified HTTPS")
            );
            input["request"]["settings"]["verifyTls"] = json!(true);
            input["request"]["settings"]["tls"] = json!("1.3");
            assert!(
                send(&input)["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("requested feature")
            );
        }
        input["connection"]["credentials"] = serde_json::Value::Null;
        assert_eq!(send(&input)["ok"], false);
    }
}

#[test]
fn api_exchange_replay_interrupted() {
    use crate::common::http::Request;
    use std::io::Write;
    let live = Live::new();
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", server.local_addr().unwrap());
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let refused = format!("http://{}", closed.local_addr().unwrap());
    // Allow only this fixture's exact destinations and options. Exec so cancellation reaches curl.
    live.tool(
        "curl",
        &format!(r#"[ "$*" = "-q -K -" ] || exit 97
input=$(cat)
seen=no
while IFS= read -r option; do
  case "$option" in
    'url = "{origin}/drop"'|'url = "{origin}/hold"'|'url = "{origin}/hold-digest"'|'url = "{refused}/"')
      [ "$seen" = no ] || exit 98
      seen=yes ;;
    silent|include|globoff|no-location|no-buffer|digest|'proto = "=http,https"'|'request = "POST"') ;;
    'max-time = '*|'max-filesize = '*|'write-out = '*|'dump-header = "/dev/stderr"'|'user = "alice:example"') ;;
    *) exit 98 ;;
  esac
done <<CONFIG
$input
CONFIG
[ "$seen" = yes ] || exit 98
exec /usr/bin/curl -q --noproxy '*' -K - <<CONFIG
$input
CONFIG"#),
    );
    let (sent, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut held = vec![];
        for mut stream in server.incoming().flatten() {
            let Some(request) = Request::read(&stream) else {
                continue;
            };
            if request.line.contains("/hold-digest") && request.header("authorization").is_none() {
                let _ = stream.write_all(b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"local\", nonce=\"made-up\", qop=\"auth\"\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
                continue;
            }
            // Two complete events, then part of a third. The chunked body never ends.
            let events = "data: {\"n\":1}\n\ndata: {\"n\":2}\n\ndata: private-tail";
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{events}\r\n",
                events.len()
            );
            let hold = request.line.contains("/hold");
            sent.send(request.line).unwrap();
            if hold {
                held.push(stream);
            }
        }
    });
    let send = |url: String| {
        let mut input = json!({"attempt":"live","variables":[],"request":{
            "id":"r","name":"Watch","folder":"","description":"","method":"POST","url":url,
            "headers":[],"body":"","checks":[{"kind":"status","value":200}],
            "settings":{"timeoutMs":20000,"followRedirects":false,"maxRedirects":0,
                "verifyTls":true,"httpVersion":"Auto"}}});
        if url.ends_with("/hold-digest") {
            input["request"]["auth"] = json!("digest");
            input["connection"] =
                json!({"origin":origin,"credentials":{"username":"alice","password":"example"}});
        }
        let (_, out, err) = live.run(&["api", "send", "--json"], &input.to_string(), &[]);
        assert!(!out.contains("private-") && !err.contains("private-"));
        serde_json::from_str::<serde_json::Value>(&out).unwrap()["error"].clone()
    };
    let message = |error: &serde_json::Value| error["message"].as_str().unwrap().to_owned();
    let partial = |error: &serde_json::Value| {
        let partial = &error["details"]["partial"];
        assert_eq!(partial["status"], 200, "{error}");
        assert_eq!(partial["body"], "data: {\"n\":1}\n\ndata: {\"n\":2}\n\n");
        assert_eq!(partial["exchange"]["incomplete"], true);
        assert_eq!(partial["outcomes"], json!([]));
    };

    let dropped = send(format!("{origin}/drop"));
    partial(&dropped);
    assert!(message(&dropped).starts_with("Connection ended"));
    assert!(message(&dropped).contains("Write outcome unknown"));
    received.try_recv().unwrap();

    for path in ["hold", "hold-digest"] {
        std::thread::scope(|scope| {
            let run = scope.spawn(|| send(format!("{origin}/{path}")));
            received
                .recv_timeout(std::time::Duration::from_secs(10))
                .unwrap();
            // Let curl pass on the events it has.
            std::thread::sleep(std::time::Duration::from_millis(500));
            let cancel = json!({"cancel":"live"}).to_string();
            let reply = live.said(&["api", "send", "--json"], &cancel, &[]);
            assert_eq!(reply["data"]["cancelled"], true);
            let cancelled = run.join().unwrap();
            partial(&cancelled);
            assert!(message(&cancelled).contains("cancelled. Write outcome unknown"));
        });
    }
    drop(closed);
    let refused = message(&send(refused));
    assert!(refused.contains("Nothing was sent"), "{refused}");
    assert!(!refused.contains("Write outcome unknown"));
    assert!(received.try_recv().is_err());
}

#[test]
fn api_uploads() {
    use crate::common::{http, touch::base64};
    let live = Live::new();
    let path = live.cwd.join("buoy.bin");
    std::fs::write(&path, b"invented\0\xff").unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let second = live.cwd.join("tag.txt");
    std::fs::write(&second, b"@literal").unwrap();
    let (sent, received) = std::sync::mpsc::channel();
    let origin = http::serve(&live, move |request| {
        let echo = if request.body.windows(10).any(|part| part == b"secretname") {
            br#"{"code":"secretname"}"#.to_vec()
        } else {
            request.body.clone()
        };
        sent.send(request).unwrap();
        Some((200, String::new(), echo))
    });
    live.tool(
        "curl",
        &format!(
            r#"[ "$*" = "-q -K -" ] || exit 97
config=$(cat)
case "$config" in
  *'url = "{origin}/upload"'*) printf '%s\n' "$config" | /usr/bin/curl -q --noproxy '*' -K - ;;
  *) exit 97 ;;
esac"#
        ),
    );
    let send = |draft: &serde_json::Value| {
        let reply = live.said(&["api", "send", "--json"], &draft.to_string(), &[]);
        assert!(
            !reply.to_string().contains("invented") && !reply.to_string().contains(&base64(&bytes))
        );
        reply
    };
    let mut draft = json!({
        "request":{"id":"r","name":"Upload","folder":"","description":"","method":"POST",
            "url":format!("{origin}/upload"),"headers":[],"body":"",
            "bodyDraft":{"mode":"binary","format":"Text","file":path},
            "settings":{"timeoutMs":5000,"followRedirects":false,"maxRedirects":10,
                "verifyTls":true,"httpVersion":"Auto"}},
        "variables":[{"key":"tag","value":"@literal","enabled":true,"description":""}]
    });
    assert_eq!(send(&draft)["ok"], false);
    draft["files"] = json!([{"name":"buoy.bin","base64":base64(&bytes)}]);
    assert_eq!(send(&draft)["ok"], false);
    draft["request"]["bodyDraft"]["file"] = json!("buoy.bin");
    assert_eq!(send(&draft)["error"]["details"]["reason"], "confirm_origin");
    draft["connection"] = json!({"origin":"https://example.invalid"});
    assert_eq!(send(&draft)["ok"], false);
    assert!(received.try_recv().is_err());
    draft["request"]["auth"] = json!("basic");
    draft["connection"] =
        json!({"origin":origin,"credentials":{"username":"alice","password":"example"}});
    let reply = send(&draft);
    assert_eq!(reply["data"]["body"], "[redacted]", "{reply}");
    let investigate = |draft: &serde_json::Value, response: &serde_json::Value| {
        let input = json!({"kind":"investigate","question":"What happened?",
            "request": draft["request"],"response":response["data"]});
        let answer = live.said(&["api", "investigate", "--json"], &input.to_string(), &[]);
        let prompt = answer["data"]["prompt"].as_str().unwrap();
        assert!(prompt.contains("POST [host]/upload") && prompt.contains("HTTP "));
        for private in [
            "alice",
            "YWxpY2U6ZXhhbXBsZQ==",
            "buoy.bin",
            "tag.txt",
            "@literal",
            "hiddenlabel",
            "secretname",
            &base64(&bytes),
        ] {
            assert!(!answer.to_string().contains(private), "{answer}");
        }
    };
    investigate(&draft, &reply);
    let binary = received.try_recv().unwrap();
    assert_eq!(binary.body, bytes);
    assert_eq!(
        binary.header("authorization"),
        Some("Basic YWxpY2U6ZXhhbXBsZQ==")
    );
    draft["request"].as_object_mut().unwrap().remove("auth");
    draft["connection"] = json!({"origin":origin});
    assert_eq!(
        binary.header("content-type"),
        Some("application/octet-stream")
    );
    assert_eq!(reply["data"]["exchange"]["inputBytes"], bytes.len());

    draft["request"]["bodyDraft"] = json!({"mode":"form-data","format":"Text","multipart":[
        {"key":"tag","value":"{{tag}}","enabled":true,"description":""},
        {"key":"off","value":path,"file":true,"enabled":false,"description":""},
        {"key":"tag","value":"","enabled":true,"description":""},
        {"key":"tag","value":"buoy.bin","file":true,"enabled":true,"description":""},
        {"key":"tag","value":"tag.txt","file":true,"enabled":true,"description":""}
    ]});
    let preview = live.said(
        &["api", "snippet", "--json"],
        &json!({"request": draft["request"]}).to_string(),
        &[],
    );
    let snippet = preview["data"]["snippet"].as_str().unwrap();
    assert_eq!(snippet.matches("tag=@<FILE>").count(), 2);
    assert!(!snippet.contains("buoy.bin") && !snippet.contains("tag.txt"));
    draft["files"].as_array_mut().unwrap().push(json!({
        "index":4, "key":"tag", "name":"tag.txt", "base64":base64(&std::fs::read(&second).unwrap())
    }));
    draft["files"][0]["key"] = json!("tag");
    draft["files"][0]["index"] = json!(2);
    assert_eq!(send(&draft)["ok"], false);
    draft["files"][0]["index"] = json!(3);
    let reply = send(&draft);
    assert_eq!(reply["data"]["body"], "[redacted]", "{reply}");
    investigate(&draft, &reply);
    let form = received.try_recv().unwrap();
    let boundary = form
        .header("content-type")
        .unwrap()
        .strip_prefix("multipart/form-data; boundary=")
        .unwrap();
    let field = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"tag\"");
    let mut expected = format!("{field}\r\n\r\n@literal\r\n{field}\r\n\r\n\r\n{field}; filename=\"buoy.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
    expected.extend(&bytes);
    expected.extend(format!("\r\n{field}; filename=\"tag.txt\"\r\nContent-Type: application/octet-stream\r\n\r\n@literal\r\n--{boundary}--\r\n").as_bytes());
    assert_eq!(form.body, expected);
    assert_eq!(reply["data"]["exchange"]["inputBytes"], expected.len());
    draft["files"][0]["base64"] = json!(base64(&vec![0; 1 << 20]));
    assert!(
        send(&draft)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("1 MiB")
    );
    draft["request"]["bodyDraft"]["multipart"][3]["enabled"] = json!(false);
    draft["request"]["bodyDraft"]["multipart"][4]["enabled"] = json!(false);
    assert_eq!(send(&draft)["ok"], false);
    draft["files"] = json!([]);
    assert_eq!(send(&draft)["data"]["status"], 200);
    assert!(received.try_recv().unwrap().body.starts_with(b"--"));
    // Neutral field names do not make a one-time value safe to echo.
    draft["once"] = json!([{"key":"tag","value":"hiddenlabel","enabled":true,"description":""}]);
    let reply = send(&draft);
    assert_eq!(reply["data"]["body"], "[redacted]");
    investigate(&draft, &reply);
    assert!(received.try_recv().unwrap().body.starts_with(b"--"));
    draft["once"] = json!([]);
    draft["request"]
        .as_object_mut()
        .unwrap()
        .remove("bodyDraft");
    draft["request"]["body"] = json!(r#"{"variables":{"password":"secretname"}}"#);
    let reply = send(&draft);
    assert_eq!(reply["data"]["body"], "[redacted]");
    investigate(&draft, &reply);
    received.try_recv().unwrap();
    assert!(received.try_recv().is_err());
    assert!(!live.home.join(".mesa/default/api.json").exists());
}

#[test]
fn api_investigate_retest() {
    let live = Live::new();
    let request = json!({
        "id":"r","name":"Add order","folder":"","method":"POST","description":"private-note",
        "url":"https://private-host.invalid/api/v1/orders/private-id?limit=5&token=private-token",
        "headers":[
            {"key":"Authorization","value":"Bearer private-token","enabled":true,"description":""},
            {"key":"Content-Type","value":"application/json","enabled":true,"description":""}
        ],
        "body":r#"{"quantity":"private-value","notes":{"private@mail.invalid":1}}"#,
        "settings":{"timeoutMs":1000,"followRedirects":false,"maxRedirects":0,"verifyTls":true,"httpVersion":"Auto"}
    });
    let refused = json!({
        "status":422,"elapsedMs":12,"bytes":90,"outcomes":[],
        "headers":[{"key":"set-cookie","value":"private-cookie","enabled":true,"description":""}],
        "body":r#"{"detail":[{"loc":["body","quantity"],"msg":"private-value","type":"int_type"}]}"#
    });
    let ask = |args: &[&str], input: serde_json::Value| {
        let args = [&["api", "investigate", "--json"], args].concat();
        live.said(&args, &input.to_string(), &[])
    };
    let project = ["--project", "lantern-cove"];
    let asked = ask(
        &project,
        json!({"kind":"investigate","question":"Why?","request":request,"response":refused}),
    );
    let prompt = asked["data"]["prompt"].as_str().unwrap();
    assert!(!asked.to_string().contains("private"), "{asked}");
    for part in [
        "POST [host]/api/v1/orders/:segment",
        "\"quantity\"",
        "\"int_type\"",
        "HTTP 422",
        "Project: lantern-cove",
    ] {
        assert!(prompt.contains(part), "no {part} in {prompt}");
    }
    let attachments = asked["data"]["attachments"].as_array().unwrap();
    let preview = ask(
        &project,
        json!({"kind":"investigate","request":request,"response":refused}),
    );
    assert_eq!(preview["data"]["attachments"], asked["data"]["attachments"]);
    assert!(preview["data"]["prompt"].is_null());
    for attachment in attachments {
        let text = attachment["text"].as_str().unwrap();
        assert_eq!(prompt.matches(text).count(), 1);
    }
    assert!(prompt.contains("exact field") && prompt.contains("smallest correction"));
    assert!(prompt.contains("```mesa-request") && prompt.contains("```mesa-fix"));
    assert!(!prompt.contains("Start the answer"));
    assert_eq!(asked["data"]["finding"]["kind"], "validation");

    let previous = ask(
        &[],
        json!({"kind":"investigate","request":request,
            "sent":{"method":"PUT","route":"/api/:segment","inputBytes":15},"response":refused}),
    );
    let original = previous["data"]["attachments"][0]["text"].as_str().unwrap();
    assert!(original.contains("PUT [host]/api/:segment (15 bytes)"));
    assert!(!original.contains("POST"));

    // The new response stays visible even after a large page of data. Only exact matches drop out.
    let mut large = refused.clone();
    let page = vec![json!({"id":1,"name":"private","value":"private","note":"private"}); 100];
    large["body"] = json!(
        json!({"data":page,"detail":[{"loc":["body","quantity"],"type":"int_type"}]}).to_string()
    );
    let mut wide = request.clone();
    let mut fields = json!({"quantity":"private-value"});
    for i in 0..40 {
        fields[format!("extra{i}")] = json!("private");
    }
    wide["body"] = json!(fields.to_string());
    let prioritized = ask(
        &[],
        json!({"kind":"investigate","request":wide,"response":large}),
    );
    let input = prioritized["data"]["attachments"][0]["text"]
        .as_str()
        .unwrap();
    assert!(input.contains(r#""quantity":"<string>""#) && input.contains("(sample)"));
    assert!(!input.contains("private"));
    let mut known = attachments.clone();
    known.push(json!({"kind":"unknown","text":"private-note"}));
    let follow = ask(
        &project,
        json!({
            "kind":"investigate","question":"Which rule failed?", "known":known, "knownRevision":asked["data"]["revision"],
            "request":request, "response":large
        }),
    );
    let next_prompt = follow["data"]["prompt"].as_str().unwrap();
    assert_eq!(follow["data"]["attachments"].as_array().unwrap().len(), 1);
    assert_eq!(follow["data"]["revision"], asked["data"]["revision"]);
    assert!(next_prompt.contains("Same masked context: request, project."));
    assert!(next_prompt.contains("int_type") && next_prompt.contains("(sample)"));
    assert!(!next_prompt.contains(r#""data":"#));
    assert!(next_prompt.contains("mesa-request") && next_prompt.contains("mesa-fix"));
    assert!(!next_prompt.contains("private") && !next_prompt.contains("<request>"));

    // Irrelevant data adds little, a follow-up is smaller, and a fresh session gets it all again.
    let fresh = ask(
        &project,
        json!({"kind":"investigate","question":"Which rule failed?",
            "request":request, "response":large}),
    );
    let fresh = fresh["data"]["prompt"].as_str().unwrap();
    assert!(large["body"].as_str().unwrap().len() > 5_000);
    assert!(fresh.len() < 2_600, "{} bytes", fresh.len());
    assert!(next_prompt.len() < fresh.len());
    assert!(fresh.contains("<request>") && fresh.contains("Project: lantern-cove"));
    assert!(fresh.contains("int_type") && !fresh.contains("Same masked context"));

    // A removed project leaves nothing of it, and a 200 of the wrong type is a contract finding.
    let mut wrong = refused.clone();
    wrong["status"] = json!(200);
    wrong["body"] = json!(r#"{"quantity":"private-value"}"#);
    wrong["outcomes"] = json!([{"label":"JSON contains /id","passed":false}]);
    let detached = ask(
        &[],
        json!({"kind":"investigate","question":"Why?","response":wrong}),
    );
    let prompt = detached["data"]["prompt"].as_str().unwrap();
    assert_eq!(detached["data"]["finding"]["kind"], "contract");
    assert!(
        !prompt.contains("lantern-cove") && !prompt.contains("private"),
        "{prompt}"
    );
    assert!(
        prompt.contains("Test failed: JSON contains /id"),
        "{prompt}"
    );

    // The failed type is outside the array sample. Never copy the raw actual value.
    wrong["body"] = json!(json!({"data":page}).to_string());
    wrong["outcomes"] = json!([{"label":"/data/99/name is number","passed":false,
        "actual":"string: private-value"}]);
    let mismatch = ask(
        &[],
        json!({"kind":"ask","question":"Why?","response":wrong}),
    );
    let message = mismatch["data"]["prompt"].as_str().unwrap();
    assert!(message.contains("/data/99/name is number, received string"));
    assert!(message.contains("expected and received types"));
    assert!(!message.contains("private") && !message.contains("mesa-"));

    let typed = ask(
        &[],
        json!({"kind":"investigate","question":"Why?",
        "response":{"status":422,"elapsedMs":1,"bytes":120,"headers":[],
        "body":r#"{"issues":[{"field":"quantity","expected":"integer","received":"string","input":"private-value"},{"expected":"private","received":"private"}]}"#}}),
    );
    let message = typed["data"]["prompt"].as_str().unwrap();
    assert!(
        message.contains(r#""expected":"integer""#) && message.contains(r#""received":"string""#)
    );
    assert!(message.contains("quantity") && !message.contains("private"));

    // A plain question and a coverage question need no proposal format.
    let plain = ask(&[], json!({"kind":"ask","question":"What is a 422?"}));
    let plain = plain["data"]["prompt"].as_str().unwrap();
    assert!(plain.len() < 400 && plain.contains("Stop when answered"));
    assert!(plain.contains("No HTTP") && !plain.contains("mesa-"));
    let mut outcomes = vec![json!({"label":"Status equals 200","passed":true}); 31];
    outcomes.push(json!({"label":"JSON contains /meta/count","passed":false}));
    wrong["outcomes"] = json!(outcomes);
    wrong["body"] = json!(json!({"data":page,"meta":{"total":20}}).to_string());
    let tests = ask(
        &project,
        json!({"kind":"tests","question":"What is missing?","response":wrong}),
    );
    let tests = tests["data"]["prompt"].as_str().unwrap();
    assert!(tests.contains("existing coverage") && !tests.contains("mesa-request"));
    // A missing test comes back as a task that runs nothing until it is approved.
    assert!(tests.contains("```mesa-fix") && tests.contains("until the person approves"));
    assert!(
        tests.contains("Tests passed: 31")
            && tests.contains("Test failed: JSON contains /meta/count")
    );
    assert!(tests.contains(r#""meta":{"total":"<integer>"}"#));

    let secret = format!("Is ghp_{} valid?", "a1".repeat(20));
    let blocked = ask(&[], json!({"kind":"ask","question":secret}));
    assert_eq!(blocked["ok"], false);
    assert!(!blocked.to_string().contains("ghp_"));

    // A correction changes only what it names; code that moved since offers nothing.
    let reply = "Correct the request.\n```mesa-request\n[{\"in\":\"body\",\"at\":\"/quantity\",\"value\":1},{\"in\":\"query\",\"at\":\"limit\",\"value\":\"10\"}]\n```";
    let propose = |revision: &str, reply: &str| {
        let args = [
            "api",
            "proposal",
            "--json",
            "--project",
            "lantern-cove",
            "--revision",
            revision,
        ];
        live.said(
            &args,
            &json!({"reply":reply,"request":request}).to_string(),
            &[],
        )["data"]
            .clone()
    };
    let revision = asked["data"]["revision"].as_str().unwrap();
    let proposal = propose(revision, reply);
    assert_eq!(proposal["changes"][0]["after"], "1", "{proposal}");
    let next = &proposal["request"];
    assert!(
        next["url"]
            .as_str()
            .unwrap()
            .ends_with("?limit=10&token=private-token")
    );
    let body: serde_json::Value = serde_json::from_str(next["body"].as_str().unwrap()).unwrap();
    assert_eq!(
        body,
        json!({"quantity":1,"notes":{"private@mail.invalid":1}})
    );
    assert_eq!(next["headers"], request["headers"]);
    assert_eq!(propose("0000000", reply)["kind"], "stale");
    let fix = "Backend defect.\n```mesa-fix\nReturn quantity as a number.\n```";
    assert_eq!(
        propose(revision, fix)["task"],
        "Return quantity as a number."
    );

    // An uncommitted edit after the question makes its answer stale too, at the same commit.
    let handler = "code/lantern-cove/orders.rs";
    live.write(handler, "// before");
    live.git(&live.home.join("code/lantern-cove"), &["add", "orders.rs"]);
    assert_eq!(propose(revision, fix)["kind"], "stale");
    let dirty = ask(&project, json!({"kind":"investigate","question":"Why?"}));
    let version = dirty["data"]["revision"].as_str().unwrap();
    let (commit, print) = version.split_once('+').unwrap();
    assert!(!dirty["data"]["prompt"].as_str().unwrap().contains(print));
    assert_eq!(propose(version, fix)["kind"], "fix");
    let again = || {
        ask(
            &project,
            json!({"kind":"investigate","question":"Still?",
        "known":dirty["data"]["attachments"], "knownRevision":version}),
        )
    };
    assert_eq!(again()["data"]["attachments"], json!([]));
    live.write(handler, "// after");
    let refreshed = again();
    assert_eq!(refreshed["data"]["attachments"][0]["kind"], "project");
    assert!(
        !refreshed["data"]["prompt"]
            .as_str()
            .unwrap()
            .contains("Same masked context")
    );
    assert_eq!(propose(version, fix)["kind"], "stale");
    assert_eq!(propose(commit, fix)["kind"], "fix");

    // A file git does not track yet counts by its content's change, not only its name.
    live.write("code/lantern-cove/draft.rs", "// one");
    let draft = ask(&project, json!({"kind":"investigate","question":"Why?"}));
    let version = draft["data"]["revision"].as_str().unwrap();
    assert_eq!(propose(version, fix)["kind"], "fix");
    live.write("code/lantern-cove/draft.rs", "// a second version");
    assert_eq!(propose(version, fix)["kind"], "stale");

    // Changes git cannot read are never confirmed, even when it fails the same way twice.
    for failing in ["*' diff '*", "*' ls-files '*"] {
        live.tool(
            "git",
            &format!(
                "case \" $* \" in {failing}) exit 1 ;; esac\nPATH=/usr/bin:/bin\nexec git \"$@\"\n"
            ),
        );
        let unread = ask(&project, json!({"kind":"investigate","question":"Why?"}));
        let version = unread["data"]["revision"].as_str().unwrap();
        assert!(version.ends_with("+unverified"), "{version}");
        assert_eq!(propose(version, fix)["kind"], "stale");
    }
    assert!(!live.home.join(".mesa/default/api.json").exists());
}

#[test]
fn api_test_coverage_rechecks_a_saved_response_offline() {
    let live = Live::new();
    let check = |checks: serde_json::Value| {
        let response = json!({"status":422,"elapsedMs":32,"bytes":60,
            "headers":[{"key":"content-type","value":"application/json","enabled":true,"description":""}],
            "body":r#"{"errors":[{"field":"berth"}],"token":"invented-secret","note":null}"#});
        let input = json!({"checks":checks,"response":response}).to_string();
        live.said(&["api", "check", "--json"], &input, &[])
    };
    let failing = json!({"kind":"status","value":201});
    let typed = json!({"kind":"jsonType","value":{"pointer":"/errors","type":"array"}});
    let first = check(json!([failing, typed]));
    assert_eq!(
        first["data"]["outcomes"],
        json!([
            {"label":"Status equals 201","passed":false,"expected":"201","actual":"422"},
            {"label":"/errors is array","passed":true,"expected":"array","actual":"array"},
        ]),
        "{first}"
    );
    assert!(!first.to_string().contains("invented-secret"));

    // A suggestion never repeats a check or contradicts one that fails, and passes once added.
    let suggested = first["data"]["suggestions"].as_array().unwrap();
    let mut all = vec![failing.clone(), typed];
    for row in suggested {
        assert_eq!(row["outcome"]["passed"], true, "{row}");
        assert_ne!(row["check"]["kind"], "status");
        assert!(!all.contains(&row["check"]));
        all.push(row["check"].clone());
    }
    assert!(all.contains(
        &json!({"kind":"jsonEquals","value":{"pointer":"/errors/0/field","equals":"\"berth\""}})
    ));
    let again = check(json!(all));
    assert_eq!(again["data"]["suggestions"], json!([]), "{again}");
    assert_eq!(again["data"]["outcomes"][0]["passed"], false);
    let nullable = check(json!([{"kind":"jsonType","value":{"pointer":"/note","type":"string"}}]));
    assert_eq!(nullable["data"]["outcomes"][0]["passed"], false);
    assert!(
        !nullable["data"]["suggestions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["check"] == json!({"kind":"jsonPointer","value":"/note"}))
    );

    // Only the selected worktree has this route. Its test file is never executed.
    let checkout = live.home.join("review");
    let path = checkout.to_str().unwrap();
    live.git(
        &live.home.join("code/lantern-cove"),
        &["worktree", "add", "--detach", path],
    );
    live.write(
        "review/tests/orders.test.js",
        r#"throw Error("private-code");
api.get('/v1/orders').expect(422);
api.post('/v1/orders').set('Content-Type', 'application/json; charset=utf-8').expect(201);
api.post('/v1/orders/bulk').expect(422);
api.post('/v1/orders'); api.post('/other')
  .expect(422);"#,
    );
    live.write(
        "review/src/latest.ts",
        "api.post('/v1/orders').expect(422);",
    );
    live.write(
        "review/openapi.json",
        r#"{"openapi":"3.0.3","servers":[{"url":"/default"}],"paths":{
            "/orders":{"servers":[{"url":"/other"}],"post":{
                "servers":[{"url":"https://example.invalid/v1/"}],
                "responses":{"201":{},"422":{}}
            }},
            "/v1/orders":{"post":{"responses":{"409":{}}}}
        }}"#,
    );
    let input = json!({
        "kind":"tests", "question":"Which cases are missing?", "contract":"openapi.json",
        "request":{"id":"r","name":"Orders","folder":"","method":"POST","description":"",
            "url":"https://example.invalid/v1/orders?key=private-query","headers":[],"body":"",
            "checks":[failing],"settings":{"timeoutMs":1000,"followRedirects":false,
            "maxRedirects":0,"verifyTls":true,"httpVersion":"Auto"}},
        "response":{"status":422,"elapsedMs":32,"bytes":2,"headers":[],"body":"{}",
            "outcomes":first["data"]["outcomes"]}
    });
    let investigate = |input: &serde_json::Value| {
        live.said(
            &[
                "api",
                "investigate",
                "--project",
                "lantern-cove",
                "--checkout",
                path,
                "--json",
            ],
            &input.to_string(),
            &[],
        )
    };
    let asked = investigate(&input);
    let data = &asked["data"];
    assert_eq!(
        data["coverage"]["matches"],
        json!([
            {"path":"tests/orders.test.js","line":3,"status":201},
            {"path":"tests/orders.test.js","line":5,"status":null}
        ]),
        "{asked}"
    );
    // Unknown, then matched by a test that did not run beside a check that ran and failed.
    assert_eq!(
        data["coverage"]["cases"],
        json!([
            {"status":422,"name":"Invalid input at the validation boundary","test":null,
             "check":null,"gap":"Invalid input at the validation boundary, expect HTTP 422."},
            {"status":201,"name":"Valid request","check":false,"gap":null,
             "test":{"path":"tests/orders.test.js","line":3,"status":201}}
        ]),
        "{asked}"
    );
    let prompt = data["prompt"].as_str().unwrap();
    let root = data["coverage"]["checkout"].as_str().unwrap();
    assert_eq!(std::path::Path::new(root), checkout.canonicalize().unwrap());
    assert!(!prompt.contains(root));
    let hit = &data["coverage"]["matches"][0];
    let opened = live.said(
        &[
            "files",
            "open",
            "--decide",
            "--in",
            "mesa",
            "--checkout",
            root,
            "--line",
            &hit["line"].to_string(),
            "--json",
            "--",
            "lantern-cove",
            hit["path"].as_str().unwrap(),
        ],
        "",
        &[],
    );
    assert_eq!(opened["data"]["checkout"]["path"], root, "{opened}");
    assert_eq!(opened["data"]["path"], hit["path"]);
    assert_eq!(opened["data"]["line"], 3);
    assert!(
        prompt.contains("tests/orders.test.js:3")
            && prompt.contains("Test failed: Status equals 201")
    );
    assert!(!asked.to_string().contains("private-"));
    // The assertion belongs to the chained route, not to the next request.
    live.write(
        "review/tests/boundary.test.js",
        r#"api.post('/v1/orders')
  .send({ quantity: 0 })
  .expect(422);
api.post('/v1/orders')
  .send(payload).expect(422);
api.post('/v1/orders')
  .set("Note", "escaped \"; .expect(403)").expect(422)"#,
    );
    let covered = investigate(&input);
    let case = &covered["data"]["coverage"]["cases"][0];
    assert_eq!(case["test"]["path"], "tests/boundary.test.js", "{covered}");
    assert!(case["gap"].is_null(), "{covered}");
    let prompt = covered["data"]["prompt"].as_str().unwrap();
    assert!(!prompt.contains("No matching assertion found"));
    assert_eq!(
        covered["data"]["coverage"]["matches"],
        json!([
            {"path":"tests/orders.test.js","line":3,"status":201},
            {"path":"tests/boundary.test.js","line":1,"status":422},
            {"path":"tests/boundary.test.js","line":4,"status":422},
            {"path":"tests/boundary.test.js","line":6,"status":422},
            {"path":"tests/orders.test.js","line":5,"status":null}
        ])
    );
    assert!(!covered.to_string().contains("quantity"));
    live.write("review/openapi.json",r#"{"openapi":"3.0.3","paths":{"/v1/orders":{"post":{"responses":{"200":{},"201":{},"202":{},"203":{},"204":{},"205":{},"206":{},"207":{},"503":{}}}}}}"#);
    let many = investigate(&input);
    assert_eq!(
        many["data"]["coverage"]["cases"].as_array().unwrap().len(),
        10,
        "{many}"
    );
    let mut detail = input.clone();
    detail["request"]["url"] = json!("https://example.invalid/v1/orders/7");
    detail["response"]["outcomes"] = json!([
        {"label":"Header content-type equals private-header","passed":false},
        {"label":"/errors/0/field equals private-value","passed":false},
        {"label":"Body is object","passed":false}
    ]);
    live.write(
        "review/tests/detail.test.js",
        "api.post('/v1/orders/:id').expect(201);\napi.post('/v1/orders/7'); expect(total).toBe(422);",
    );
    let detail_report = investigate(&detail);
    let prompt = detail_report["data"]["prompt"].as_str().unwrap();
    assert!(prompt.contains("Test failed: Header content-type"));
    assert!(prompt.contains("Test failed: /errors/0/field"));
    assert!(prompt.contains("Test failed: Body is object"));
    assert!(!detail_report.to_string().contains("private-"));
    let coverage = &detail_report["data"]["coverage"];
    assert_eq!(
        coverage["matches"],
        json!([
            {"path":"tests/detail.test.js","line":1,"status":201},
            {"path":"tests/detail.test.js","line":2,"status":null}
        ]),
        "{detail_report}"
    );
    let cases = coverage["cases"].as_array().unwrap();
    assert_eq!(
        cases.iter().filter(|case| !case["gap"].is_null()).count(),
        1
    );
    assert_eq!(cases[0]["status"], 422);
    detail["sent"] = json!({"method":"POST","route":"/v1/orders"});
    let stale = investigate(&detail);
    assert_eq!(stale["ok"], true, "{stale}");
    assert!(stale["data"]["coverage"].is_null());
    let refused =
        check(json!([{"kind":"jsonEquals","value":{"pointer":"/token","equals":"\"x\""}}]));
    assert_eq!(refused["error"]["code"], "usage");
    assert!(!live.home.join(".mesa/default/api.json").exists());
}

#[test]
fn api_test_coverage_follows_each_response_to_its_assertion() {
    let live = Live::new();
    let covered = |method: &str, file: &str, text: &str| {
        let path = format!("code/lantern-cove/{file}");
        live.write(&path, text);
        let input = json!({"kind":"tests","question":"Which cases are missing?",
            "request":{"id":"r","name":"Orders","folder":"","method":method,"description":"",
                "url":"https://example.invalid/v1/orders/7","headers":[],"body":"",
                "checks":[],"settings":{"timeoutMs":1000,"followRedirects":false,
                "maxRedirects":0,"verifyTls":true,"httpVersion":"Auto"}},
            "response":{"status":422,"elapsedMs":3,"bytes":2,"headers":[],"body":"{}"}});
        let args = ["api", "investigate", "--project", "lantern-cove", "--json"];
        let asked = live.said(&args, &input.to_string(), &[]);
        std::fs::remove_file(live.home.join(&path)).unwrap();
        assert!(!asked.to_string().contains("private-"), "{asked}");
        let prompt = asked["data"]["prompt"].as_str().unwrap().to_owned();
        (asked["data"]["coverage"]["cases"][0].clone(), prompt)
    };
    // Another record of the same operation, asserted on a later line.
    let jest = "it('refuses', async () => {
  const res = await api.post('/v1/orders/42').send({ note: 'private-note' });
  expect(res.status).toBe(422);
});";
    let fetch = "it('refuses', async () => {
  const res = await fetch(`${base}/v1/orders/${id}`, { method: 'POST' });
  expect(res.status).toBe(422);
});";
    let pytest = "def test_refuses(client):
    r = client.post('/v1/orders/42', json={})
    assert r.status_code == 422
";
    let go = "func TestRefuses(t *testing.T) {
	req := httptest.NewRequest(http.MethodPost, \"/v1/orders/42\", nil)
	w := httptest.NewRecorder()
	router.ServeHTTP(w, req)
	assert.Equal(t, http.StatusUnprocessableEntity, w.Code)
}";
    for (file, text) in [
        ("tests/orders.test.js", jest),
        ("tests/orders.test.ts", fetch),
        ("tests/test_orders.py", pytest),
        ("orders_test.go", go),
    ] {
        let (case, prompt) = covered("POST", file, text);
        let test = json!({"path":file,"line":2,"status":422});
        assert_eq!(case["test"], test, "{case}");
        assert!(case["gap"].is_null() && !prompt.contains("No matching assertion found"));
    }
    let get = "test('refuses', async () => {
  const { status } = await fetch('/v1/orders/7');
  expect(status).toBe(422);
});";
    assert_eq!(covered("GET", "tests/a.test.js", get).0["test"]["line"], 2);

    // A test that does not run covers nothing, and is named so it is not written twice.
    let (case, prompt) = covered("POST", "tests/a.test.js", &jest.replace("it(", "it.skip("));
    assert!(case["test"].is_null() && case["gap"].is_string(), "{case}");
    assert_eq!(
        case["skipped"],
        json!({"path":"tests/a.test.js","line":2,"status":422,"skipped":true})
    );
    assert!(
        prompt.contains("Only skipped at tests/a.test.js:2: "),
        "{prompt}"
    );
    for text in [
        "setup(); // api.post('/v1/orders/7').expect(422)",
        "const res = await api.post('/v1/orders/7');\nconst other = await api.post('/v1/carts');\nexpect(other.status).toBe(422);",
    ] {
        let (case, prompt) = covered("POST", "tests/a.test.js", text);
        assert!(
            case["test"].is_null() && case["skipped"].is_null(),
            "{case}"
        );
        assert!(prompt.contains("No matching assertion found"), "{prompt}");
    }
}

#[test]
fn api_test_coverage_proposes_what_the_contract_promises() {
    let live = Live::new();
    live.write(
        "code/lantern-cove/openapi.json",
        r##"{"openapi":"3.0.3","servers":[{"url":"/v1"}],"paths":{"/orders/{id}":{"post":{"responses":{
            "422":{"$ref":"#/components/responses/Refused"}}}}},
            "components":{"responses":{"Refused":{"content":{"application/json":{"schema":
                {"$ref":"#/components/schemas/Refusal"}}}}},
            "schemas":{"Refusal":{"type":"object","required":["errors","code","token","note"],
                "properties":{
                    "errors":{"type":"array","minItems":1,"items":{"type":"object","required":["field","rule"],
                        "properties":{"field":{"type":"string"},"rule":{"type":"string"}}}},
                    "code":{"type":"integer"},"token":{"type":"string"},
                    "note":{"type":"string","nullable":true},"extra":{"type":"string"}}}}}}"##,
    );
    let check = |args: &[&str], method: &str, checks: &serde_json::Value| {
        let input = json!({"checks":checks,
            "contract":{"file":"openapi.json","method":method,
                "url":"{{baseUrl}}/v1/orders/7?key=private-query"},
            "response":{"status":422,"elapsedMs":32,"bytes":60,"headers":[],
                "body":r#"{"errors":[{"field":"berth"}],"token":"invented-secret","note":null}"#}});
        let args = [&["api", "check", "--json"], args].concat();
        live.said(&args, &input.to_string(), &[])
    };
    let project = ["--project", "lantern-cove"];
    let mut checks = json!([{"kind":"status","value":201}]);
    let first = check(&project, "POST", &checks);
    let rows = first["data"]["suggestions"].as_array().unwrap();
    let promised: Vec<_> = rows
        .iter()
        .filter(|row| row["from"] == "contract")
        .map(|row| {
            let value = &row["check"]["value"];
            let pointer = value["pointer"].as_str().or(value.as_str()).unwrap();
            (pointer, row["outcome"]["passed"].as_bool().unwrap())
        })
        .collect();
    // The response breaks two promises. A masked token proves nothing, so it is left out.
    assert_eq!(
        promised,
        [
            ("", true),
            ("/errors", true),
            ("/errors/0", true),
            ("/errors/0/field", true),
            ("/errors/0/rule", false),
            ("/code", false),
            ("/note", true)
        ],
        "{first}"
    );
    assert!(!first.to_string().contains("invented-secret"));
    assert!(!first.to_string().contains("private-query"));

    // Accepted once, a proposal is not made again and its failure stays.
    let all = checks.as_array_mut().unwrap();
    all.extend(rows.iter().map(|row| row["check"].clone()));
    let again = check(&project, "POST", &checks);
    assert_eq!(again["data"]["suggestions"], json!([]), "{again}");
    assert_eq!(again["data"]["outcomes"][0]["passed"], false);

    let other = check(&project, "GET", &json!([]));
    assert!(
        other["data"]["note"]
            .as_str()
            .unwrap()
            .contains("no matching operation")
    );
    let rows = other["data"]["suggestions"].as_array().unwrap();
    assert!(!rows.is_empty() && rows.iter().all(|row| row["from"] == "response"));
    let names: Vec<_> = (0..100).map(|i| format!("field{i}")).collect();
    let spec = json!({"openapi":"3.0.3","paths":{"/v1/orders/{id}":{"post":{"responses":{
        "422":{"content":{"application/json":{"schema":{"type":"object","required":names}},
        "application/problem+json":{"schema":{"type":"object","required":["errors","note"],"properties":{
            "errors":{"type":"array","items":{"type":"object"}},"note":{"type":"string","nullable":true}
        }}}}}
    }}}}});
    live.write("code/lantern-cove/openapi.json", &spec.to_string());
    let captured = |mime: &str| {
        let input = json!({"checks":[{"kind":"jsonPointer","value":"/note"}],
            "contract":{"file":"openapi.json","method":"POST","url":"/v1/orders/7"},
            "response":{"status":422,"elapsedMs":1,"bytes":36,
                "headers":[{"key":"Content-Type","value":mime,"enabled":true,"description":""}],
                "body":r#"{"errors":[{}],"note":"sample"}"#}});
        live.said(
            &["api", "check", "--json", "--project", "lantern-cove"],
            &input.to_string(),
            &[],
        )
    };
    let problem = captured("Application/Problem+JSON; charset=utf-8");
    let suggestions = problem["data"]["suggestions"].as_array().unwrap();
    assert!(
        suggestions
            .iter()
            .any(|s| s["from"] == "contract" && s["check"]["value"]["pointer"] == "/errors"),
        "{problem}"
    );
    assert!(!suggestions.iter().any(|s| (s["from"] == "contract"
        && s["check"]["value"]["pointer"] == "/errors/0")
        || (s["check"]["kind"] == "jsonType" && s["check"]["value"]["pointer"] == "/note")));
    let large = captured("application/json");
    assert_eq!(large["data"]["suggestions"].as_array().unwrap().len(), 40);
    let homeless = check(&[], "POST", &json!([]));
    assert_eq!(homeless["error"]["code"], "usage");
    assert!(!live.home.join(".mesa/default/api.json").exists());
}
