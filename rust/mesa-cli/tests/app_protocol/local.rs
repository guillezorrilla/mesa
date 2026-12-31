//! What stays on this Mac: kept cookies and certificates, saved examples behind a mock, a capture
//! of one origin, and a Unix domain socket.
use super::{loopback_curl, peers::started};
use crate::common::{Live, http};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::net::UnixListener;

fn draft(url: &str, settings: Value) -> Value {
    let mut all = json!({"timeoutMs":5000,"followRedirects":true,"verifyTls":true,"httpVersion":"Auto","maxRedirects":10});
    let more = settings.as_object().unwrap().clone();
    all.as_object_mut().unwrap().extend(more);
    json!({"variables":[],"request":{"id":"r","name":"Ship","url":url,"folder":"","method":"GET",
        "headers":[],"description":"","body":"","settings":all}})
}

fn send(live: &Live, input: &Value) -> Value {
    live.said(&["api", "send", "--json"], &input.to_string(), &[])
}

fn jar(live: &Live, input: Value) -> Value {
    live.said(&["api", "jar", "--json"], &input.to_string(), &[])
}

/// One request as a client writes it, and the whole answer.
fn ask(url: &str, request: &str) -> String {
    let mut tcp = TcpStream::connect(url.trim_start_matches("http://")).unwrap();
    let host = url.trim_start_matches("http://");
    tcp.write_all(request.replace("HOST", host).as_bytes())
        .unwrap();
    let mut answer = String::new();
    let _ = tcp.read_to_string(&mut answer);
    answer
}

#[test]
fn api_jar_keeps_cookies_for_the_host_that_set_them() {
    let live = Live::new();
    let base = http::serve(&live, |req| {
        let cookie = req.header("cookie").unwrap_or_default().to_owned();
        let head = match req.line.as_str() {
            "GET /in HTTP/1.1" => {
                "Set-Cookie: dock=invented-kept; Path=/; Max-Age=600\r\nSet-Cookie: gone=1; Expires=Wed, 21 Oct 2015 07:28:00 GMT\r\nSet-Cookie: deep=2; Path=/other\r\nLocation: /home\r\n"
            }
            "GET /lang HTTP/1.1" => "Set-Cookie: lang=en; Path=/\r\n",
            _ => "",
        };
        let code = if head.contains("Location") { 302 } else { 200 };
        // A body that repeats a cookie would be masked.
        let sent = match cookie.as_str() {
            "" => "none",
            "dock=invented-kept" => "kept",
            "lang=en" => "sent",
            _ => "other",
        };
        Some((code, head.into(), sent.into()))
    });
    loopback_curl(&live);
    let mut input = draft(&format!("{base}/in"), json!({"cookies":true}));
    input["connection"] = json!({"origin":base});
    input["jar"] = json!("west");
    let file = live.home.join(".mesa/default/api-jar.json");
    let mut off = input.clone();
    off["request"]["settings"]["cookies"] = json!(false);
    assert_eq!(send(&live, &off)["data"]["body"], "none");
    assert!(!file.exists());
    let first = send(&live, &input);
    assert_eq!(first["data"]["status"], 200, "{first}");
    assert_eq!(first["data"]["body"], "kept");

    input["request"]["url"] = json!(format!("{base}/later"));
    assert_eq!(send(&live, &input)["data"]["body"], "kept");
    // Another workspace, or a request that leaves cookies off, sends none.
    let mut other = input.clone();
    other["jar"] = json!("east");
    assert_eq!(send(&live, &other)["data"]["body"], "none");
    off["request"]["url"] = input["request"]["url"].clone();
    assert_eq!(send(&live, &off)["data"]["body"], "none");

    let listed = jar(&live, json!({"workspace":"west","action":"list"}));
    let cookies = listed["data"]["cookies"].as_array().unwrap();
    assert_eq!(cookies.len(), 2, "{listed}");
    assert!(!listed.to_string().contains("invented-kept"));
    assert!(
        !std::fs::read_to_string(&file)
            .unwrap()
            .contains("invented-kept")
    );

    let host = cookies[0]["host"].clone();
    let gone =
        json!({"workspace":"west","action":"removeCookie","host":host,"path":"/","key":"dock"});
    assert_eq!(jar(&live, gone)["data"]["cookies"][0]["key"], "deep");
    assert_eq!(send(&live, &input)["data"]["body"], "none");
    let clear = json!({"workspace":"west","action":"clearCookies"});
    assert_eq!(jar(&live, clear.clone())["data"]["cookies"], json!([]));

    // A short kept value is sent and masks nothing.
    input["request"]["url"] = json!(format!("{base}/lang"));
    assert_eq!(send(&live, &input)["data"]["status"], 200);
    input["request"]["url"] = json!(format!("{base}/later"));
    assert_eq!(send(&live, &input)["data"]["body"], "sent");

    // A jar nobody can read stops only the requests that need it, until it is cleared.
    for broken in ["{\"sealed\":\"AAAA\"}", "torn"] {
        std::fs::write(&file, broken).unwrap();
        assert_eq!(send(&live, &input)["ok"], false);
        assert_eq!(send(&live, &off)["data"]["body"], "none");
        assert_eq!(jar(&live, clear.clone())["data"]["cookies"], json!([]));
        assert_eq!(send(&live, &input)["data"]["body"], "none");
    }
}

#[test]
fn api_run_keeps_its_own_cookies_between_steps() {
    let live = Live::new();
    let base = http::serve(&live, |req| {
        let signed = req.header("cookie") == Some("dock=invented-kept");
        Some(match req.line.as_str() {
            "GET /in HTTP/1.1" => (
                200,
                "Set-Cookie: dock=invented-kept; Path=/\r\n".into(),
                "{}".into(),
            ),
            _ if signed && req.header("x-csrf-token") == Some("made") => {
                (200, String::new(), "{}".into())
            }
            _ => (401, String::new(), "{}".into()),
        })
    });
    loopback_curl(&live);
    let step = |id: &str, more: Value| {
        let mut request = draft(&format!("{base}/{id}"), json!({"cookies":true}))["request"].take();
        request["id"] = json!(id);
        for (key, value) in more.as_object().unwrap() {
            request[key] = value.clone();
        }
        request
    };
    // What a script made goes in any header, and a note in an example is not a value to supply.
    let later = json!({
        "headers":[{"key":"X-CSRF-Token","value":"{{ref}}","enabled":true,"description":""}],
        "runnerHooks":{"sets":[{"name":"ref","value":"made"}]},
        "examples":[{"id":"e","name":"Old","method":"GET","url":"{{elsewhere}}","status":200}]
    });
    let plan = json!({"connection":{"origin":base},
        "collection":{"id":"c","name":"Dock","description":"","variables":[],
            "requests":[step("in", json!({})), step("orders", later)]}});
    let run = live.said(&["api", "run", "--json"], &plan.to_string(), &[]);
    assert_eq!(run["data"]["state"], "passed", "{run}");
    assert_eq!(run["data"]["steps"][1]["status"], 200, "{run}");
    // The profile's jar is not part of a run.
    assert!(!live.home.join(".mesa/default/api-jar.json").exists());
}

/// A Smithy route whose last label takes several segments, imported and sent with the real curl.
#[test]
fn api_greedy_route_sends_every_segment() {
    let live = Live::new();
    let base = http::serve(&live, |req| {
        Some((
            200,
            String::new(),
            json!({"line":req.line}).to_string().into(),
        ))
    });
    loopback_curl(&live);
    let model = r#"$version: "2"
namespace harbor
service Charts { version: "1", operations: [ReadChart] }
@readonly
@http(method: "GET", uri: "/ports/{port}/charts/{chart+}/tiles")
operation ReadChart { input := { @required @httpLabel port: String, @required @httpLabel chart: String } }
"#;
    let preview = live.said(&["api", "import", "--json"], model, &[]);
    let request = &preview["data"]["collections"][0]["requests"][0];
    assert_eq!(
        request["url"], "{{baseUrl}}/ports/{{port}}/charts/{{chart+}}/tiles",
        "{preview}"
    );
    let with = |chart: &str| {
        let row = |key: &str, value: &str| json!({"key":key,"value":value,"enabled":true,"description":""});
        let input = json!({"request":request,"variables":[
            row("baseUrl", &base), row("port", "kelp"), row("chart+", chart)]});
        send(&live, &input)
    };
    let sent = with("north/bay 7/a?b#c");
    let body: Value =
        serde_json::from_str(sent["data"]["body"].as_str().unwrap_or("null")).unwrap();
    assert_eq!(
        body["line"], "GET /ports/kelp/charts/north/bay%207/a%3Fb%23c/tiles HTTP/1.1",
        "{sent}"
    );
    // A dot segment would reach another route, so nothing is sent.
    let climbed = with("north/../../admin");
    assert!(climbed.to_string().contains("segment"), "{climbed}");

    let mut saved = request.clone();
    saved["examples"] = json!([{"id":"a","name":"Chart","method":"GET","url":request["url"],"status":200,
        "responseBody":"tiles"}]);
    started(
        &live,
        &["api", "mock"],
        json!({"requests":[saved]}),
        |next, _| {
            let url = next()["url"].as_str().unwrap().to_owned();
            let get = |path: &str| ask(&url, &format!("GET {path} HTTP/1.1\r\nHost: HOST\r\n\r\n"));
            assert!(get("/ports/kelp/charts/north/bay/7/tiles").ends_with("tiles"));
            next();
            assert!(get("/ports/kelp/charts/tiles").starts_with("HTTP/1.1 404"));
            next();
        },
    );
}

#[test]
fn api_unix_socket_reaches_a_real_socket() {
    let live = Live::new();
    loopback_curl(&live);
    // The kernel allows about a hundred bytes, fewer than a fixture home's path may have.
    let path = std::env::temp_dir().join(format!("mesa-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0; 4096];
        let size = stream.read(&mut buf).unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nport")
            .unwrap();
        String::from_utf8_lossy(&buf[..size]).into_owned()
    });
    let mut input = draft("http://127.0.0.1:1/ships", json!({"unixSocket":true}));
    input["connection"] = json!({"origin":"http://127.0.0.1:1","unixSocket":path});
    let result = send(&live, &input);
    let _ = std::fs::remove_file(&path);
    assert_eq!(result["data"]["body"], "port", "{result}");
    assert!(server.join().unwrap().starts_with("GET /ships HTTP/1.1"));
}

#[test]
fn api_filter_reads_part_of_a_body() {
    let live = Live::new();
    let filter = |query: &str, body: &str| {
        let input = json!({"query":query,"body":body}).to_string();
        live.said(&["api", "filter", "--json"], &input, &[])
    };
    let body = r#"{"ships":[{"id":1},{"id":2}]}"#;
    let found = filter("$.ships[*].id", body);
    assert_eq!(found["data"]["matches"], json!(["1", "2"]), "{found}");
    assert_eq!(
        filter("//id", "<a><id>7</id></a>")["data"]["matches"][0],
        "7"
    );
    assert_eq!(filter("$.ships[", body)["ok"], false);
}

#[test]
fn api_mock_answers_with_saved_examples_and_conditions() {
    let live = Live::new();
    let example = |id: &str, name: &str, method: &str, url: &str, status: u16, body: &str| {
        json!({"id":id,"name":name,"method":method,"url":url,"status":status,
            "responseHeaders":[{"key":"Content-Type","value":"application/json","enabled":true,"description":""}],
            "responseBody":body})
    };
    let mut request = draft("{{host}}/ships/:id", json!({}))["request"].clone();
    request["examples"] = json!([
        example("a", "One", "GET", "{{host}}/ships/:id", 200, "{\"id\":0}"),
        example("b", "Kelp", "GET", "{{host}}/ships/7", 200, "{\"id\":7}"),
        example(
            "c",
            "Late",
            "GET",
            "{{host}}/ships/7?late=1",
            200,
            "{\"late\":true}"
        ),
        example(
            "d",
            "Gone",
            "GET",
            "{{host}}/ships/7",
            404,
            "{\"gone\":true}"
        ),
    ]);
    started(
        &live,
        &["api", "mock"],
        json!({"requests":[request]}),
        |next, stdin| {
            let url = next()["url"].as_str().unwrap().to_owned();
            let get = |path: &str, more: &str| {
                ask(
                    &url,
                    &format!("GET {path} HTTP/1.1\r\nHost: HOST\r\n{more}\r\n"),
                )
            };
            assert!(get("/ships/9", "").ends_with("{\"id\":0}"));
            let call = next();
            assert_eq!(
                (&call["status"], &call["example"]),
                (&json!(200), &json!("One")),
                "{call}"
            );
            assert!(get("/ships/7", "").ends_with("{\"id\":7}"));
            assert!(get("/ships/7?late=1", "").ends_with("{\"late\":true}"));
            assert!(get("/ships/7", "X-Mock-Response-Code: 404\r\n").starts_with("HTTP/1.1 404"));
            assert!(get("/ports", "").starts_with("HTTP/1.1 404"));
            for _ in 0..4 {
                next();
            }
            // A page elsewhere whose name points here is not answered.
            let far = ask(
                &url,
                "GET /ships/7 HTTP/1.1\r\nHost: outside.invalid\r\n\r\n",
            );
            assert!(far.starts_with("HTTP/1.1 403"), "{far}");

            let mut tell = |line: Value| {
                writeln!(stdin, "{line}").unwrap();
                assert_eq!(next()["type"], "set");
            };
            tell(json!({"condition":{"status":503}}));
            assert!(get("/ships/7", "").starts_with("HTTP/1.1 503"));
            next();
            tell(json!({"condition":{"malformed":true}}));
            assert!(!get("/ships/7", "").ends_with("{\"id\":7}"));
            next();
            tell(json!({"condition":{"disconnect":true}}));
            assert_eq!(get("/ships/7", ""), "");
            next();
            tell(json!({"reset":{}}));
            tell(json!({"condition":{"limit":1}}));
            assert!(get("/ships/7", "").starts_with("HTTP/1.1 200"));
            assert!(get("/ships/7", "").starts_with("HTTP/1.1 429"));
        },
    );
}

#[test]
fn api_mock_asks_the_handler_before_its_examples() {
    let live = Live::new();
    let handler = live.cwd.join("handler.sh");
    std::fs::write(
        &handler,
        r#"
echo ready
n=0
while read -r call; do
    n=$((n + 1))
    case "$call" in
        *'"path":"/count"'*'"later":"1"'*) printf '{"status":201,"headers":{"X-Tide":"high"},"body":{"calls":%s}}\n' "$n" ;;
        *'"path":"/environment"'*) printf '{"body":"%s"}\n' "${CANARY-none}" ;;
        *'"path":"/odd"'*) echo 'not an answer'; echo '{"body":"late"}' ;;
        *'"path":"/more"'*) printf '{"body":"one"}\nnoise\n' ;;
        *'"path":"/end"'*) exit 0 ;;
        *) echo null ;;
    esac
done
"#,
    )
    .unwrap();
    let mut request = draft("{{host}}/ships", json!({}))["request"].clone();
    request["examples"] = json!([{"id":"a","name":"One","method":"GET","url":"{{host}}/ships",
        "status":200,"responseBody":"saved"}]);
    let command = format!("/bin/sh '{}'", handler.display());
    started(
        &live,
        &["api", "mock"],
        json!({"requests":[request],"handler":command}),
        |next, stdin| {
            let url = next()["url"].as_str().unwrap().to_owned();
            let get = |path: &str| {
                let answer = ask(&url, &format!("GET {path} HTTP/1.1\r\nHost: HOST\r\n\r\n"));
                (answer, next())
            };
            let (answer, call) = get("/count?later=1");
            assert!(
                answer.starts_with("HTTP/1.1 201") && answer.contains("X-Tide: high"),
                "{answer}"
            );
            assert!(answer.contains("application/json") && answer.ends_with("{\"calls\":1}"));
            assert_eq!(
                (&call["handler"], &call["status"]),
                (&json!(true), &json!(201))
            );
            assert!(get("/environment").0.ends_with("none"));
            let (answer, call) = get("/ships");
            assert!(answer.ends_with("saved"));
            assert_eq!(call["example"], "One");
            // What else it prints never becomes the answer to a later call.
            assert!(get("/odd").0.starts_with("HTTP/1.1 502"));
            assert!(get("/count?later=1").0.ends_with("{\"calls\":1}"));
            assert!(get("/more").0.ends_with("one"));
            std::thread::sleep(std::time::Duration::from_millis(100));
            assert!(get("/count?later=1").0.ends_with("{\"calls\":3}"));
            assert!(get("/end").0.starts_with("HTTP/1.1 502"));
            // It starts again after it ended, and with a reset.
            assert!(get("/count?later=1").0.ends_with("{\"calls\":1}"));
            writeln!(stdin, "{}", json!({"reset":{}})).unwrap();
            assert_eq!(next()["type"], "set");
            assert!(get("/count?later=1").0.ends_with("{\"calls\":1}"));
            writeln!(stdin, "{}", json!({"condition":{"status":503}})).unwrap();
            assert_eq!(next()["type"], "set");
            assert!(get("/count").0.starts_with("HTTP/1.1 503"));
        },
    );
}

#[test]
fn api_capture_passes_one_origin_and_masks_what_it_shows() {
    let live = Live::new();
    let base = http::serve(&live, |req| {
        assert_eq!(req.header("authorization"), Some("Bearer invented-once"));
        assert_eq!(req.body, b"{\"name\":\"Kelp\"}");
        let head = "Content-Type: application/json\r\nSet-Cookie: dock=invented-kept\r\n";
        let body = r#"{"id":7,"token":"invented-token"}"#;
        Some((201, head.into(), body.into()))
    });
    let input = json!({"origin":base,"minutes":1});
    started(&live, &["api", "capture"], input, |next, _| {
        let url = next()["url"].as_str().unwrap().to_owned();
        let post = "POST /ships?token=invented-query&page=2 HTTP/1.1\r\nHost: HOST\r\nAuthorization: Bearer invented-once\r\nContent-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"name\":\"Kelp\"}";
        let answer = ask(&url, post);
        assert!(answer.starts_with("HTTP/1.1 201") && answer.contains("invented-token"));
        // `next` itself refuses any line with an invented private value.
        let kept = next();
        assert_eq!(kept["type"], "exchange", "{kept}");
        let request = &kept["request"];
        assert_eq!(
            request["url"],
            format!("{base}/ships?token={{{{token}}}}&page=2")
        );
        assert_eq!(request["headers"][0]["value"], "Bearer {{authorization}}");
        assert_eq!(request["body"], "{\"name\":\"Kelp\"}");
        assert_eq!(request["examples"][0]["status"], 201);
        let library = json!({"revision":0,"workspaces":[{"id":"west","name":"West","environments":[],
            "collections":[{"id":"c","name":"Captured","description":"","variables":[],"requests":[request]}]}]});
        let saved = live.said(&["api", "save", "--json"], &library.to_string(), &[]);
        assert_eq!(saved["ok"], true, "{saved}");

        let outside = "GET http://outside.invalid/ HTTP/1.1\r\nHost: outside.invalid\r\n\r\n";
        assert!(ask(&url, outside).starts_with("HTTP/1.1 403"));
        assert_eq!(next(), json!({"type":"outside","method":"GET"}));
    });
}

/// A person's save keeps a credential in a variable, and no file or agent sees it.
#[test]
fn api_secrets_are_saved_sealed_and_for_a_person_only() {
    let live = Live::new();
    live.local_network();
    let row =
        |key: &str, value: &str| json!({"key":key,"value":value,"enabled":true,"description":""});
    let mut request = draft("{{base}}/ships", json!({}))["request"].clone();
    // The header makes an ordinary name a credential.
    request["headers"] = json!([row("Authorization", "Bearer {{harbor}}")]);
    let library = json!({"revision":0,"workspaces":[{"id":"w","name":"West",
        "collections":[{"id":"c","name":"Ships","description":"","requests":[request],
            "variables":[row("harbor", "invented-one"), row("base", "http://127.0.0.1:1")]}],
        "environments":[{"id":"e","name":"Stage",
            "variables":[row("harbor", ""), row("harbor", "invented-two"), row("ref", "{{base}}")]}]}]});
    let plain = ["api", "save", "--json"];
    let (code, out, _) = live.run(&plain, &library.to_string(), &[]);
    assert_eq!(code, Some(2), "{out}");
    let person = ["api", "save", "--json", "--secrets"];
    let agent = [("MESA_SESSION_ID", "s1")];
    let (code, out, _) = live.run(&person, &library.to_string(), &agent);
    assert_ne!(code, Some(0), "{out}");
    let saved = live.said(&person, &library.to_string(), &[]);
    assert_eq!(saved["data"]["revision"], 1, "{saved}");

    let value = |library: &Value, at: &str| library["data"]["workspaces"][0].pointer(at).cloned();
    let blank = live.said(&["api", "list", "--json"], "", &[]);
    assert_eq!(
        value(&blank, "/collections/0/variables/0/value"),
        Some(json!(""))
    );
    assert_eq!(
        value(&blank, "/collections/0/variables/1/value"),
        Some(json!("http://127.0.0.1:1"))
    );
    let full = live.said(&["api", "list", "--json", "--secrets"], "", &[]);
    assert_eq!(
        value(&full, "/collections/0/variables/0/value"),
        Some(json!("invented-one"))
    );
    assert_eq!(
        value(&full, "/environments/0/variables/0/value"),
        Some(json!(""))
    );
    assert_eq!(
        value(&full, "/environments/0/variables/1/value"),
        Some(json!("invented-two"))
    );
    let seen = live.said(&["api", "list", "--json", "--secrets"], "", &agent);
    assert_eq!(seen["data"]["secretsUnavailable"], true);
    assert!(!seen.to_string().contains("invented"));

    let secrets = ["api", "secrets", "--json"];
    let set = json!({"workspace":"w","set":{"r":{"basic":{"password":"invented-three"}}}});
    live.said(&secrets, &set.to_string(), &[]);
    let read = json!({"workspace":"w"}).to_string();
    let kept = live.said(&secrets, &read, &[]);
    assert_eq!(
        kept["data"]["auth"]["r"]["basic"]["password"],
        "invented-three"
    );
    assert_ne!(live.run(&secrets, &read, &agent).0, Some(0));
    assert!(crate::common::holding(&live.home, "invented-").is_empty());

    // An agent's save leaves the values, and a person's removal of the request ends its own.
    let mut next = blank["data"].clone();
    live.said(&plain, &next.to_string(), &[]);
    next = live.said(&["api", "list", "--json", "--secrets"], "", &[])["data"].clone();
    assert_eq!(
        next["workspaces"][0]["collections"][0]["variables"][0]["value"],
        "invented-one"
    );
    next["workspaces"][0]["collections"][0]["requests"] = json!([]);
    live.said(&person, &next.to_string(), &[]);
    assert_eq!(live.said(&secrets, &read, &[])["data"]["auth"], json!({}));
    // Nothing sends it now, and it is still no plain text. Cleared, it is gone.
    assert!(crate::common::holding(&live.home, "invented-").is_empty());
    let first = "/workspaces/0/collections/0/variables/0/value";
    let list = ["api", "list", "--json", "--secrets"];
    next = live.said(&list, "", &[])["data"].clone();
    assert_eq!(next.pointer(first), Some(&json!("invented-one")));

    // An import's undo keeps its own values, so a later edit is told from the import.
    *next.pointer_mut(first).unwrap() = json!("");
    let revision = next["revision"].clone();
    let snapshot = |value: &str| {
        json!({"id":"w","name":"West","collections":[],"environments":[
        {"id":"e2","name":"Import","variables":[row("apiToken", value)]}]})
    };
    let mut before = snapshot("");
    before["environments"] = json!([]);
    next["workspaces"][0]["environments"]
        .as_array_mut()
        .unwrap()
        .push(snapshot("invented-new")["environments"][0].clone());
    next["importUndo"] = json!({"revision":revision,"counts":"1 environment",
        "destinations":[{"before":before,"draft":snapshot("")}]});
    live.said(&person, &next.to_string(), &[]);
    let full = live.said(&list, "", &[])["data"].clone();
    assert_eq!(full.pointer(first), Some(&json!("")));
    let at = "environments/1/variables/0/value";
    assert_eq!(
        full.pointer(&format!("/workspaces/0/{at}")),
        Some(&json!("invented-new"))
    );
    let draft = "/importUndo/destinations/0/draft/environments/0/variables/0/value";
    assert_eq!(full.pointer(draft), Some(&json!("")));
}
