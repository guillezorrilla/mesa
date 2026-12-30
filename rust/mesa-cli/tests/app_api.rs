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

#[test]
fn api_request_editor() {
    let live = Live::new();
    let call = |action: &str, input: &serde_json::Value| {
        live.said(&["api", action, "--json"], &input.to_string(), &[])
    };
    let mut draft = json!({
        "request":{
            "id":"r","name":"Create","folder":"","description":"","method":"POST",
            "url":"https://example.invalid/ships?tag=a%20b&tag=&token=private#private",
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
                "verifyTls":true,"httpVersion":"Auto"}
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
            snippet.contains(marker) && snippet.contains("tag={{value}}&tag=&token={{secret}}")
        );
        assert!(snippet.contains("Bearer {{token}}") && snippet.contains("{{body}}"));
        assert!(!snippet.contains("X-Disabled"));
        if language == "python" {
            assert!(reply["data"]["notes"].to_string().contains("repeated"));
        }
    }
    draft["request"]["bodyDraft"] = json!({"mode":"form-data","format":"Text","multipart":[
        {"key":"image","value":"private","enabled":true,"file":true,"description":""}
    ]});
    draft["language"] = json!("curl");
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
    let first = call(&draft);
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
    assert!(!live.home.join(".mesa/default/api.json").exists());
}

#[test]
fn api_migration_roundtrip() {
    let live = Live::new();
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
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let collection = r#"{
        "info":{"name":"Harbor","_postman_id":"harbor"},
        "event":[{"listen":"test","disabled":true,"script":{"exec":["canary"]}}],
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
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[0]["file"], "West/collection.json");
    assert_eq!(entries[1]["file"], "East/collection.json");
    assert!(entries[2]["error"].is_string() && entries[3]["error"].is_string());
    let original = &entries[0]["data"];
    let mut draft = original["collections"][0].clone();
    assert!(
        draft["description"]
            .as_str()
            .unwrap()
            .contains("collection, test, disabled")
    );
    let header = &draft["requests"][0]["headers"][0];
    assert_eq!(header["value"], "Bearer {{token}}");
    assert_eq!(header["enabled"], false);
    draft["name"] = json!("canary");
    draft["requests"][0]["url"] = json!("https://example.invalid/canary?canary=canary");
    draft["requests"][0]["body"] = json!("canary");
    let template = call("export", &draft.to_string());
    let imported = call("import", &template["data"].to_string());
    assert_eq!(
        imported["data"]["collections"][0]["requests"][0]["method"],
        "GET"
    );
    assert_eq!(call("list", "")["data"]["revision"], 0);
    assert_eq!(
        original["unsupported"],
        json!({"Disabled scripts":1,"Authentication settings":1,"Saved examples":1})
    );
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
    let applied = call("save", &updated.to_string());
    assert_eq!(
        applied["data"]["workspaces"][0]["collections"][0]["name"],
        "Port"
    );
    assert_eq!(
        call("save", &updated.to_string())["error"]["code"],
        "conflict"
    );
    let mut restore = before.clone();
    restore["revision"] = applied["data"]["revision"].clone();
    assert_eq!(
        call("save", &restore.to_string())["data"]["workspaces"],
        before["workspaces"]
    );
}

#[test]
fn api_backend_sync() {
    let live = Live::new();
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
    assert_eq!(request["url"], "http://localhost:4242/ships");
    assert_eq!(request["headers"][0]["value"], "Bearer {{token}}");
    assert_eq!(request["body"], r#"{"size":1}"#);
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
        "http://localhost:4343/ships/{{id}}"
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
    assert_eq!(
        typed["url"],
        "http://localhost:4343/ships/{{id}}?active={{active}}"
    );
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
    std::fs::remove_file(file).unwrap();
    assert_eq!(
        draft("")["retired"][0],
        first["collection"]["requests"][0]["id"]
    );
    assert!(!live.home.join(".mesa/default/api.json").exists());

    // An explicit library save retains links without storing the input document.
    let mut linked = next["collection"].clone();
    linked["origin"] = json!({"project":"lantern-cove","session":"aaaaaaaa","file":"openapi.json",
        "owners":next["owners"],"head":next["head"],"accepted":next["versions"]});
    let library = json!({"revision":0,"workspaces":[{"id":"w","name":"Local",
        "collections":[linked],"environments":[]}]});
    let saved = live.said(&["api", "save", "--json"], &library.to_string(), &[]);
    assert_eq!(
        saved["data"]["workspaces"][0]["collections"][0], linked,
        "{saved}"
    );
    // A clean branch after restart still reconciles a linked file.
    live.git(&root, &["add", "-u"]);
    live.git(&root, &["commit", "-m", "Retire ships"]);
    assert_eq!(draft("")["retired"].as_array().unwrap().len(), 2);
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
