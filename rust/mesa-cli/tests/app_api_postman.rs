//! Bring a Postman collection over and run it signed in. An invented curl answers, no sockets.
use crate::common::Live;
use serde_json::{Value, json};
use std::fs;

const SECRET: &str = "canary-session-value";

fn import(live: &Live, items: Value, more: Value) -> Value {
    let mut doc = json!({"info":{"name":"Harbor"},"item":items});
    doc.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let preview = live.said(&["api", "import", "--json"], &doc.to_string(), &[]);
    assert_eq!(preview["ok"], true, "{preview}");
    preview["data"].clone()
}

#[test]
fn api_postman_import_keeps_what_postman_would_send() {
    let live = Live::new();
    let data = import(
        &live,
        json!([
            {"name":"Search","request":{"method":"POST",
                "url":{"raw":"{{host}}/ships/:shipId/crew/:role?limit=2","query":[
                    {"key":"limit","value":"2","description":"Page size"},
                    {"key":"after","value":"a b","disabled":true}],
                    "variable":[{"key":"shipId","value":"{{ship}}"},{"key":"role","value":""}]},
                "body":{"mode":"urlencoded","urlencoded":[
                    {"key":"name","value":"Blue & Bay {{ship}}"},
                    {"key":"note","value":"off","disabled":true},
                    {"key":"password","value":SECRET}]}}},
            {"name":"Photo","request":{"method":"POST","url":"{{host}}/photo","body":{"mode":"formdata","formdata":[
                {"key":"tag","value":"sea","type":"text"},
                {"key":"image","type":"file","src":"/private/home/boat.png"}]}}},
            {"name":"Raw file","request":{"method":"PUT","url":"{{host}}/raw","body":{"mode":"file","file":{"src":"/private/home/a.bin"}}}},
            {"name":"Graph","protocolProfileBehavior":{"followRedirects":false,"strictSSL":false},
             "request":{"auth":{"type":"noauth"},"method":"POST","url":"{{host}}/graphql","body":{"mode":"graphql",
                "graphql":{"query":"query One($id: ID!) { ship(id: $id) { name } }","variables":"{\"id\": {{ship}}}"}}}},
            {"name":"Basic","request":{"auth":{"type":"basic","basic":[{"key":"password","value":SECRET}]},"url":"{{host}}/basic"}},
            {"name":"Keyed","request":{"auth":{"type":"apikey","apikey":[{"key":"key","value":"X-Dock"},{"key":"value","value":"{{dockKey}}"}]},"url":"{{host}}/key"}},
            {"name":"Literal","request":{"auth":{"type":"bearer","bearer":[{"key":"token","value":SECRET}]},"url":"{{host}}/literal"}},
            {"name":"Unknown","request":{"auth":{"type":"jwt","jwt":[]},"url":"{{host}}/jwt"}}
        ]),
        json!({"auth":{"type":"bearer","bearer":[{"key":"token","value":"{{access}}"}]}}),
    );
    assert!(!data.to_string().contains(SECRET) && !data.to_string().contains("/private/"));
    let requests = data["collections"][0]["requests"].as_array().unwrap();
    let named = |name: &str| requests.iter().find(|r| r["name"] == name).unwrap();

    let search = named("Search");
    assert_eq!(
        search["url"],
        "{{host}}/ships/{{ship}}/crew/{{role}}?limit=2"
    );
    assert_eq!(
        search["params"],
        json!([
            {"part":"limit=2","description":"Page size","enabled":true},
            {"part":"after=a+b","description":"","enabled":false}
        ])
    );
    assert_eq!(search["body"], "name=Blue+%26+Bay+{{ship}}");
    assert_eq!(search["bodyDraft"]["mode"], "x-www-form-urlencoded");
    assert_eq!(search["bodyDraft"]["form"][1]["enabled"], false);
    assert_eq!(search["settings"]["followRedirects"], true);
    let header = |request: &Value, key: &str| {
        request["headers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|h| h["key"] == key)
            .cloned()
            .unwrap_or_default()
    };
    // The collection's token is a template, so the request is ready once it has a value.
    assert_eq!(
        header(search, "Authorization")["value"],
        "Bearer {{access}}"
    );
    assert_eq!(header(search, "Authorization")["enabled"], true);
    assert!(search["auth"].is_null());
    assert_eq!(
        header(search, "Content-Type")["value"],
        "application/x-www-form-urlencoded"
    );

    let photo = named("Photo");
    assert_eq!(photo["bodyDraft"]["mode"], "form-data");
    assert_eq!(photo["bodyDraft"]["multipart"][1]["value"], "boat.png");
    assert_eq!(photo["bodyDraft"]["multipart"][1]["file"], true);
    assert_eq!(named("Raw file")["bodyDraft"]["file"], "a.bin");

    let graph = named("Graph");
    assert_eq!(
        graph["body"],
        r#"{"query":"query One($id: ID!) { ship(id: $id) { name } }","variables":{"id": {{ship}}}}"#
    );
    assert!(graph["auth"].is_null() && header(graph, "Authorization").is_null());
    assert_eq!(graph["settings"]["followRedirects"], false);
    // Turning verification off stays a person's choice.
    assert_eq!(graph["settings"]["verifyTls"], true);
    assert_eq!(data["unsupported"]["Custom request settings"], 1);

    assert_eq!(named("Basic")["auth"], "basic");
    assert_eq!(header(named("Keyed"), "X-Dock")["value"], "{{dockKey}}");
    assert_eq!(named("Literal")["auth"], "blocked");
    assert_eq!(header(named("Literal"), "Authorization")["enabled"], false);
    assert_eq!(named("Unknown")["auth"], "blocked");

    // What was imported can be saved.
    let library = live.said(&["api", "list", "--json"], "", &[]);
    let mut library = library["data"].clone();
    library["workspaces"] =
        json!([{"id":"w","name":"Harbor","collections":data["collections"],"environments":[]}]);
    let saved = live.said(&["api", "save", "--json"], &library.to_string(), &[]);
    assert_eq!(saved["ok"], true, "{saved}");
}

#[test]
fn api_postman_scripts_translate_common_assertions() {
    let live = Live::new();
    live.tool(
        "curl",
        "cat >/dev/null; printf 'HTTP/1.1 201 Created\\r\\nContent-Type: application/json\\r\\n\\r\\n'; cat response",
    );
    let run = |script: &str, expected: i32| {
        let data = import(
            &live,
            json!([{"name":"One","request":"https://harbor.invalid/one",
                "event":[{"listen":"test","script":{"exec":script}}]}]),
            json!({}),
        );
        assert!(!data.to_string().contains("private label"));
        let plan = json!({"collection":data["collections"][0]});
        let (code, out, err) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
        assert_eq!(code, Some(expected), "{script}\n{out} {err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    fs::write(
        live.cwd.join("response"),
        json!({"id":7,"name":"Kelp","ready":true,"tags":["sea",{"kind":"tide"}],"gone":null,"token":"abc"})
            .to_string(),
    )
    .unwrap();
    let all = r#"
        // private label: a comment with 'quotes' and pm.sendRequest()
        const body = pm.response.json();
        /* block
           comment */
        pm.test("private label", function () {
            pm.expect(pm.response.code).to.be.oneOf([200, 201]);
            pm.response.to.be.success
            pm.response.to.have.header("Content-Type");
            pm.expect(pm.response.headers.get('Content-Type')).to.eql('application/json');
        });
        pm.test(`private label`, () => {
            const tag = body.tags[1];
            pm.expect(body.id).to.eql(7);
            pm.expect(body.name).to.equal("Kelp");
            pm.expect(body.ready).to.be.true;
            pm.expect(body.gone).to.be.null;
            pm.expect(body.tags).to.be.an('array');
            pm.expect(tag).to.have.property('kind', 'tide');
            pm.expect(body).to.have.property('id');
            pm.expect(body.token).to.be.a('string');
            pm.expect(body.name).to.include("Kel");
            pm.expect(body.tags).to.include('sea');
            pm.expect(body.id).to.be.above(3);
            pm.expect(body.id).to.be.at.most(7);
            pm.expect(body.tags.length).to.eql(2);
            pm.expect(body.name).to.have.lengthOf(4);
            pm.expect(body.id).to.not.eql(3);
            pm.expect(body.name).to.not.include('Tide');
            pm.expect(body.missing).to.not.be.a('string');
            pm.expect(body.id).to.exist;
            pm.response.to.not.have.header('X-Missing');
            pm.response.to.have.jsonBody('tags.0', 'sea');
        });
        pm.test.skip("private label", () => { pm.response.to.have.status(500); });
        pm.test('private label', () => pm.expect(pm.response.text()).to.include('Kelp'));
        console.log('done', pm.response.code);
        tests['private label'] = responseCode.code === 201;
        tests['private label'] = responseTime < 60000;
    "#;
    let report = run(all, 0);
    let outcomes = report["data"]["steps"][0]["outcomes"].as_array().unwrap();
    assert_eq!(outcomes.len(), 28);
    assert!(!report.to_string().contains("Kelp"));
    let more = r#"
        const body = pm.response.json();
        pm.test('private label', () => {
            pm.expect(pm.response.headers.get('Content-Type')).to.include('json');
            pm.expect(pm.response.headers.get('Content-Type')).to.not.include('xml');
            pm.expect(body.id).to.be.closeTo(8, 1);
            pm.expect(body.tags).to.not.be.empty;
            pm.expect(body.tags).to.be.an('array').that.is.not.empty;
            pm.expect(body.id).to.be.within(1, 7);
            pm.response.to.have.status('Created');
        });
    "#;
    let report = run(more, 0);
    let outcomes = report["data"]["steps"][0]["outcomes"].as_array().unwrap();
    assert_eq!(outcomes.len(), 10);

    // Each of these is false for this response, so a translation that ignored it would pass.
    for wrong in [
        "pm.expect(pm.response.code).to.be.oneOf([200, 202])",
        "pm.response.to.be.ok",
        "pm.response.to.be.clientError",
        "pm.response.to.have.header('X-Missing')",
        "pm.expect(pm.response.headers.get('Content-Type')).to.include('xml')",
        "pm.expect(pm.response.headers.get('X-Missing')).to.not.include('xml')",
        "pm.expect(pm.response.json().id).to.eql('7')",
        "pm.expect(pm.response.json().ready).to.be.false",
        "pm.expect(pm.response.json().tags[0]).to.eql('tide')",
        "pm.expect(pm.response.json().gone).to.be.an('object')",
        "pm.expect(pm.response.json()).to.have.property('missing')",
        "pm.expect(pm.response.text()).to.include('kelp')",
        "pm.expect(pm.response.json().name).to.include('kel')",
        "pm.expect(pm.response.json().tags).to.include('se')",
        "pm.expect(pm.response.json().id).to.include(7)",
        "pm.expect(pm.response.json().id).to.be.above(7)",
        "pm.expect(pm.response.json().name).to.be.above(1)",
        "pm.expect(pm.response.json().tags.length).to.be.below(2)",
        "pm.expect(pm.response.json().id).to.not.eql(7)",
        "pm.expect(pm.response.json().gone).to.exist",
        "pm.expect(pm.response.json().missing).to.exist",
        "pm.expect(pm.response.json().id).to.be.empty",
        "pm.expect(pm.response.json().tags).to.be.empty",
        "pm.expect(pm.response.json().tags).to.be.an('array').that.is.empty",
        "pm.expect(pm.response.json().id).to.be.within(1, 6)",
        "pm.response.to.have.status('OK')",
        "pm.expect(pm.response.json().id).to.be.closeTo(9, 1)",
        // Each of these throws in Postman, where a plain opposite would pass.
        "pm.expect(pm.response.json().missing.id).to.not.eql(7)",
        "pm.expect(pm.response.json().missing).to.not.include('a')",
    ] {
        run(&format!("pm.test('t', () => {{ {wrong}; }});"), 1);
    }
    // What has no exact translation blocks before anything is sent.
    for blocked in [
        "pm.test('t', () => {});",
        "pm.test('t', () => { pm.expect(pm.response.json().id).to.not.be.above(9); });",
        "pm.test('t', () => { pm.expect(pm.response.json().id).to.be.closeTo(7, 0.5); });",
        "pm.test('t', () => { pm.expect(pm.response.json().token).to.not.eql('abc'); });",
        "pm.test('t', () => { pm.expect(other.id).to.eql(7); });",
        "pm.test('t', () => { const a = pm.response.json(); pm.response.to.have.status(201); }); pm.expect(a.id).to.eql(7);",
        "pm.test('t', () => { pm.response.to.have.status(201) pm.response.to.have.status(201) });",
        "console.log(pm.sendRequest('https://harbor.invalid'));",
        "pm.sendRequest('https://harbor.invalid');",
        "pm.response.to.have.status('Kelp');",
        "pm.test('t', () => { pm.expect(pm.response.json().tags).to.be.an('array').that.is.sorted; });",
        "if (true) { pm.response.to.have.status(201); }",
        "pm.expect(pm.response.json().token).to.eql('abc');",
        "pm.expect(pm.response.json().token).to.include('ab');",
        "pm.expect(pm.response.json().name).to.include('');",
        "/* never closed pm.response.to.have.status(201);",
    ] {
        assert_eq!(
            run(blocked, 2)["error"]["details"]["reason"],
            "unsupported_script",
            "{blocked}"
        );
    }
}

#[test]
fn api_postman_run_signs_in_and_keeps_tokens_at_their_origin() {
    let live = Live::new();
    live.tool(
        "curl",
        r#"
config=$(cat)
printf '%s\n--\n' "$config" >> sent
case "$config" in
  *'/login'*) body='{"data":{"token":"canary-session-value","userId":42}}' ;;
  *) body='{"ok":true}' ;;
esac
printf 'HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n%s' "$body"
"#,
    );
    let login = "const res = pm.response.json(); pm.test('in', () => { pm.response.to.have.status(200); pm.environment.set('token', res.data.token); pm.environment.set('userId', res.data.userId); });";
    let data = import(
        &live,
        json!([
            {"name":"Login","event":[{"listen":"test","script":{"exec":login}}],
             "request":{"auth":{"type":"basic"},"method":"POST","url":"https://harbor.invalid/login"}},
            {"name":"Me","request":{"url":"https://harbor.invalid/users/{{userId}}?at={{$timestamp}}"}},
            {"name":"Again","request":{"url":"https://harbor.invalid/users/{{userId}}/again"}},
            {"name":"Elsewhere","request":{"url":"https://other.invalid/collect"}}
        ]),
        json!({"auth":{"type":"bearer","bearer":[{"key":"token","value":"{{token}}"}]},
               "variable":[{"key":"token","value":""}]}),
    );
    let collection = &data["collections"][0];
    let ids: Vec<&Value> = collection["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["id"])
        .collect();
    let run = |plan: Value, expected: i32| {
        let _ = fs::remove_file(live.cwd.join("sent"));
        let (code, out, _) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
        assert_eq!(code, Some(expected), "{out}");
        assert!(!out.contains(SECRET) && !out.contains("canary-pass"));
        let sent = fs::read_to_string(live.cwd.join("sent")).unwrap_or_default();
        (serde_json::from_str::<Value>(&out).unwrap(), sent)
    };
    let connection = json!({"origin":"https://harbor.invalid","credentials":{"username":"mate","password":"canary-pass"}});

    let (refused, sent) = run(json!({"collection":collection,"selection":ids[..3]}), 2);
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("connection.origin")
    );
    assert!(sent.is_empty());

    let (report, sent) = run(
        json!({"collection":collection,"selection":ids[..3],"connection":connection}),
        0,
    );
    assert_eq!(report["data"]["steps"].as_array().unwrap().len(), 3);
    let hops: Vec<&str> = sent.split("--\n").collect();
    assert!(hops[0].contains("mate:canary-pass") && !hops[0].contains(SECRET));
    for (hop, path) in [(hops[1], "/users/42?at=1"), (hops[2], "/users/42/again")] {
        assert!(hop.contains(path), "{hop}");
        assert!(hop.contains(&format!("Authorization: Bearer {SECRET}")));
        assert!(!hop.contains("canary-pass"));
    }

    // Repeating a step sends what supplies its values first, and nothing else.
    let (report, sent) = run(
        json!({"collection":collection,"selection":ids[..3],"connection":connection,"retry":[{"row":1,"requestIndex":2}]}),
        0,
    );
    let repeated: Vec<&Value> = report["data"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["requestIndex"])
        .collect();
    assert_eq!(repeated, [0, 2]);
    assert!(!sent.contains("?at="));

    // Sign-in that cannot work stops the run before its first request.
    let blank =
        json!({"origin":"https://harbor.invalid","credentials":{"username":"","password":""}});
    let mut late = collection.clone();
    late["requests"][1]["headers"] = json!([]);
    late["requests"][1]["url"] = json!("https://harbor.invalid/open");
    let (_, sent) = run(
        json!({"collection":late,"selection":[ids[1], ids[0]],"connection":blank}),
        2,
    );
    assert!(sent.is_empty());

    // Authorization inherited from the collection uses the captured token too.
    let mut inherits = collection.clone();
    inherits["authorization"] = json!({"":inherits["requests"][1]["headers"][0]});
    inherits["requests"][1]["headers"] = json!([]);
    inherits["requests"][1]["auth"] = json!("inherit");
    inherits["requests"][0]["auth"] = Value::Null;
    let (_, sent) = run(json!({"collection":inherits,"selection":ids[..2]}), 0);
    assert!(sent.contains(&format!("Authorization: Bearer {SECRET}")));

    // Load on this Mac may sign in as well.
    let here = serde_json::from_str::<Value>(
        &collection
            .to_string()
            .replace("https://harbor.invalid", "http://127.0.0.1:9"),
    )
    .unwrap();
    let local = json!({"origin":"http://127.0.0.1:9","credentials":{"username":"mate","password":"canary-pass"}});
    let (report, _) = run(
        json!({"collection":here,"selection":ids[..3],"connection":local,"load":{"users":2,"durationMs":1500}}),
        0,
    );
    assert!(report["data"]["load"]["byRequest"][1]["requests"].as_u64() > Some(0));

    // The same token never follows a request to another server.
    let (report, sent) = run(
        json!({"collection":collection,"selection":[ids[0],ids[3]],"connection":connection}),
        1,
    );
    assert_eq!(report["data"]["steps"][1]["error"], "request");
    assert!(!sent.contains("other.invalid"));

    // A value given for the run goes to its confirmed origin, and not beyond it.
    let once = json!([{"key":"token","value":"canary-pass","enabled":true,"description":""}]);
    let mut bare = collection.clone();
    bare["requests"][1]["url"] = json!("https://harbor.invalid/me");
    let (_, sent) = run(
        json!({"collection":bare,"selection":[ids[1]],"once":once,"connection":{"origin":"https://harbor.invalid"}}),
        0,
    );
    assert!(sent.contains("Bearer canary-pass"));
    let (_, sent) = run(
        json!({"collection":bare,"selection":[ids[3]],"once":once,"connection":{"origin":"https://harbor.invalid"}}),
        2,
    );
    assert!(sent.is_empty());
    run(
        json!({"collection":bare,"selection":[ids[1]],"once":once}),
        2,
    );
}

#[test]
fn api_run_reports_and_line_data() {
    let live = Live::new();
    live.tool(
        "curl",
        "cat >/dev/null; printf 'HTTP/1.1 200 OK\\r\\n\\r\\n{}'",
    );
    let data = import(
        &live,
        json!([{"name":"<private> & name","request":"https://harbor.invalid/{{ship}}",
            "event":[{"listen":"test","script":{"exec":"pm.response.to.have.status(201);"}}]}]),
        json!({}),
    );
    let plan = json!({"collection":data["collections"][0],"bail":true,
        "dataset":{"format":"ndjson","text":"{\"ship\":\"one\"}\n\n{\"ship\":\"two\"}\n"}});
    let (code, out, _) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
    assert_eq!(code, Some(1), "{out}");
    let report = serde_json::from_str::<Value>(&out).unwrap()["data"].clone();
    assert_eq!(report["planned"], 2);
    let render = |format: &str| live.run(&["api", "report", format], &report.to_string(), &[]);
    let (code, junit, _) = render("junit");
    assert_eq!(code, Some(0));
    assert!(
        junit.contains(r#"tests="2" failures="1" errors="0" skipped="1""#),
        "{junit}"
    );
    assert!(junit.contains(r#"<failure message="Status equals 201"/>"#));
    let (_, html, _) = render("html");
    assert!(html.contains("1 of 2 steps ran, 1 failed.") && !html.contains("private"));
    assert_eq!(render("pdf").0, Some(2));
}

#[test]
fn api_run_repeats_failed_rows_and_measures_load() {
    let live = Live::new();
    live.tool(
        "curl",
        r#"
config=$(cat)
printf 'x\n' >> sent
case "$config" in *'/bad'*) status=500 ;; *) status=200 ;; esac
printf 'HTTP/1.1 %s X\r\n\r\n{}' "$status"
"#,
    );
    let library = |host: &str| {
        import(
            &live,
            json!([{"name":"One","request":format!("{host}/{{{{path}}}}"),
                "event":[{"listen":"test","script":{"exec":"pm.response.to.have.status(200);"}}]}]),
            json!({}),
        )["collections"][0]
            .clone()
    };
    let run = |plan: Value, expected: i32| {
        let (code, out, err) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
        assert_eq!(code, Some(expected), "{out} {err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let here = library("http://127.0.0.1:9");
    let data = json!({"format":"csv","text":"path\nok\nbad\nok\n"});
    let step = |row: usize, index: usize| json!({"row":row,"requestIndex":index});
    let report = run(
        json!({"collection":here,"dataset":data,"retry":[step(2, 0)]}),
        1,
    );
    let steps = report["data"]["steps"].as_array().unwrap();
    assert_eq!((steps.len(), &steps[0]["row"]), (1, &json!(2)));
    assert_eq!(report["data"]["planned"], 1);
    for retry in [
        json!([]),
        json!([step(0, 0)]),
        json!([step(4, 0)]),
        json!([step(1, 1)]),
    ] {
        run(json!({"collection":here,"dataset":data,"retry":retry}), 2);
    }

    let load = |more: Value| {
        let mut load = json!({"users":3,"durationMs":1500});
        load.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        load
    };
    let ok = json!([{"key":"path","value":"ok","enabled":true,"description":""}]);
    let report = run(
        json!({"collection":here,"variables":ok,"load":load(json!({}))}),
        0,
    );
    let figures = &report["data"]["load"];
    assert!(figures["requests"].as_u64().unwrap() >= 3 && figures["failed"] == 0);
    assert!(figures["p50Ms"].as_u64() <= figures["p95Ms"].as_u64());
    assert_eq!(figures["byRequest"][0]["requests"], figures["requests"]);

    let mixed = |more: Value, expected: i32| {
        run(
            json!({"collection":here,"dataset":data,"load":load(more)}),
            expected,
        )["data"]
            .clone()
    };
    let report = mixed(json!({}), 1);
    assert!(report["load"]["failures"]["HTTP 500 failed a check"].as_u64() > Some(0));
    assert_eq!(report["load"]["broken"], json!(["More than 0% failed"]));
    mixed(json!({"maxFailedPercent":100}), 0);

    let (code, _, err) = live.run(&["api", "report", "junit"], &report.to_string(), &[]);
    assert!(code == Some(2) && err.contains("load run"), "{err}");

    // Another machine never gets load, whatever the variables say.
    std::fs::remove_file(live.cwd.join("sent")).unwrap();
    let away = library("https://harbor.invalid");
    run(
        json!({"collection":away,"variables":ok,"load":load(json!({}))}),
        2,
    );
    run(
        json!({"collection":here,"variables":ok,"load":{"users":21,"durationMs":1500}}),
        2,
    );
    assert!(!live.cwd.join("sent").exists());
}

#[test]
fn api_run_load_fails_when_the_server_stops_answering() {
    let live = Live::new();
    // Each user gets one answer, then silence.
    live.tool(
        "curl",
        r#"
cat >/dev/null
if mkdir answered 2>/dev/null; then printf 'HTTP/1.1 200 OK\r\n\r\n{}'; exit 0; fi
exec sleep 20
"#,
    );
    let data = import(
        &live,
        json!([{"name":"One","request":"http://127.0.0.1:9/one"}]),
        json!({}),
    );
    let plan = json!({"collection":data["collections"][0],"load":{"users":1,"durationMs":2500}});
    let (code, out, _) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
    assert_eq!(code, Some(1), "{out}");
    let report = serde_json::from_str::<Value>(&out).unwrap()["data"]["load"].clone();
    assert_eq!(
        (&report["requests"], &report["unfinished"]),
        (&json!(1), &json!(1))
    );
    assert!(report["broken"][0].as_str().unwrap().contains("unanswered"));
}

#[test]
fn api_postman_import_clears_keys_in_paths_and_keeps_generated_names() {
    let live = Live::new();
    let key = format!("ghp_{}", "a1B2".repeat(9));
    let data = import(
        &live,
        json!([{"name":"Hook","request":{"method":"POST",
            "url":{"raw":"https://harbor.invalid/hooks/:id","variable":[{"key":"id","value":key}]},
            "body":{"mode":"urlencoded","urlencoded":[{"key":"request id","value":"a b {{$guid}}"}]}}}]),
        json!({}),
    );
    assert!(!data.to_string().contains(&key));
    let hook = &data["collections"][0]["requests"][0];
    assert_eq!(hook["url"], "https://harbor.invalid/hooks/{{id}}");
    assert_eq!(hook["body"], "request+id=a+b+{{$guid}}");
}

#[test]
fn api_postman_pre_request_values_are_sent_in_a_run() {
    let live = Live::new();
    live.tool("curl", "cat >>sent; printf 'HTTP/1.1 200 OK\\r\\n\\r\\n{}'");
    let before = |script: &str| {
        import(
            &live,
            json!([{"name":"One","request":"https://harbor.invalid/{{dock}}/{{trip}}?at={{when}}",
                "event":[{"listen":"prerequest","script":{"exec":script}}]},
                {"name":"Two","request":"https://harbor.invalid/again/{{trip}}"}]),
            json!({}),
        )["collections"][0]
            .clone()
    };
    let collection = before(
        "pm.environment.set('dock', 'north'); pm.variables.set('trip', pm.variables.replaceIn('{{$guid}}'));\npm.collectionVariables.set('when', new Date().toISOString());",
    );
    let plan = json!({"collection":collection}).to_string();
    let (code, out, _) = live.run(&["api", "run", "--json"], &plan, &[]);
    assert_eq!(code, Some(0), "{out}");
    let sent = fs::read_to_string(live.cwd.join("sent")).unwrap();
    let trip = |start: &str| {
        let rest = sent.split(start).nth(1).unwrap_or_else(|| panic!("{sent}"));
        rest[..36].to_owned()
    };
    assert_eq!(trip("/north/"), trip("/again/"));
    assert!(sent.contains("?at=20"));
    // A credential, another script or a template of its own never becomes a value.
    for blocked in [
        "pm.environment.set('token', 'abc');",
        "pm.environment.set('dock', other());",
        "pm.environment.set('dock', '{{token}}');",
        "pm.sendRequest('https://harbor.invalid');",
    ] {
        let plan = json!({"collection":before(blocked)}).to_string();
        let (code, out, _) = live.run(&["api", "run", "--json"], &plan, &[]);
        assert_eq!(code, Some(2), "{blocked}\n{out}");
    }
}

#[test]
fn api_run_follows_the_next_request_and_skips_of_postman_scripts() {
    let live = Live::new();
    live.tool(
        "curl",
        r#"
config=$(cat)
path=$(printf '%s\n' "$config" | sed -n 's|^url = "http://127.0.0.1:9/\([a-z]*\).*|\1|p')
printf '%s ' "$path" >> sent
n=$(grep -o poll sent | wc -l | tr -d ' ')
case "$path" in poll) body="{\"tries\":$n}" ;; text) body=plain ;; *) body='{}' ;; esac
printf 'HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nLocation: /done\r\n\r\n%s' "$body"
"#,
    );
    let item = |name: &str, listen: &str, script: &str| {
        json!({"name":name,"request":format!("http://127.0.0.1:9/{}", name.to_lowercase()),
            "event":[{"listen":listen,"script":{"exec":script}}]})
    };
    let poll = "const body = pm.response.json(); if (body.tries < 3) { pm.execution.setNextRequest('Poll'); } else { postman.setNextRequest('Last'); }";
    let collection = import(
        &live,
        json!([
            item(
                "Maybe",
                "prerequest",
                "if (pm.variables.get('tide') === 'low') { pm.execution.skipRequest(); }"
            ),
            item("Poll", "test", poll),
            item(
                "Passed",
                "test",
                "pm.test('ok', () => pm.response.to.have.status(200));"
            ),
            // The report masks this header, and the rule still reads it.
            item(
                "Last",
                "test",
                "if (pm.response.headers.get('Location') === '/done') { pm.execution.setNextRequest(null); }",
            ),
            item(
                "Never",
                "test",
                "pm.test('ok', () => pm.response.to.have.status(200));"
            ),
        ]),
        json!({}),
    )["collections"][0]
        .clone();
    assert!(
        !collection.to_string().contains("requiresScript\":true"),
        "{collection}"
    );
    let run = |plan: Value, expected: i32| {
        let _ = fs::remove_file(live.cwd.join("sent"));
        let (code, out, _) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
        assert_eq!(code, Some(expected), "{out}");
        let sent = fs::read_to_string(live.cwd.join("sent")).unwrap_or_default();
        (serde_json::from_str::<Value>(&out).unwrap(), sent)
    };
    let tides = json!({"format":"csv","text":"tide\nlow\n"});
    let (report, sent) = run(json!({"collection":collection,"dataset":tides}), 0);
    assert_eq!(sent, "poll poll poll last ");
    let report = &report["data"];
    let steps: Vec<(u64, bool)> = report["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["requestIndex"].as_u64().unwrap(), s["skipped"] == true))
        .collect();
    let expected = [
        (0, true),
        (1, false),
        (1, false),
        (1, false),
        (3, false),
        (2, true),
        (4, true),
    ];
    assert_eq!(steps, expected);
    assert_eq!(report["planned"], 7);
    let (_, junit, _) = live.run(&["api", "report", "junit"], &report.to_string(), &[]);
    assert!(
        junit.contains(r#"tests="7" failures="0" errors="0" skipped="3""#),
        "{junit}"
    );

    // A target outside the run is refused before anything is sent.
    let ids = [
        &collection["requests"][0]["id"],
        &collection["requests"][1]["id"],
    ];
    let (refused, sent) = run(json!({"collection":collection,"selection":ids}), 2);
    assert!(
        refused
            .to_string()
            .contains("next request is not in this run")
            && sent.is_empty()
    );

    // A repeated step does not bring back a request its rule leaves out.
    let mut held = collection.clone();
    held["requests"][0]["runnerHooks"]["output"] = json!({"name":"dock","source":"dock"});
    held["requests"][1]["url"] = json!("http://127.0.0.1:9/poll?dock={{dock}}");
    let again = json!([{"row":1,"requestIndex":1}]);
    let plan = json!({"collection":held,"dataset":tides,"retry":again});
    let (report, sent) = run(plan, 1);
    assert!(sent.is_empty(), "{sent}");
    assert_eq!(report["data"]["steps"][0]["skipped"], true);

    // A private value decides nothing, as the report would show it.
    let once = json!([{"key":"tide","value":"low","enabled":true,"description":""}]);
    let origin = json!({"origin":"http://127.0.0.1:9"});
    let plan = json!({"collection":collection,"once":once,"connection":origin,"bail":true});
    let (report, sent) = run(plan, 1);
    assert!(sent.is_empty() && report["data"]["steps"][0]["skipped"].is_null());

    // An order that Postman would run another way is not imported.
    for (listen, script) in [
        (
            "test",
            "pm.test('ok', () => { pm.response.to.have.status(200); pm.execution.setNextRequest('B'); });",
        ),
        (
            "test",
            "pm.expect(pm.response.code).to.eql(200); pm.execution.setNextRequest('B');",
        ),
        (
            "prerequest",
            "if (pm.variables.get('done') === 'yes') { pm.execution.skipRequest(); } pm.variables.set('done', 'yes');",
        ),
        (
            "prerequest",
            "pm.variables.set('ship', pm.iterationData.get('item')); if (pm.variables.get('ship') === 'x') { pm.execution.skipRequest(); }",
        ),
    ] {
        let items = json!([item("A", listen, script)]);
        let read = import(&live, items, json!({}));
        assert!(
            read.to_string().contains("\"blocked\":\"script\""),
            "{read}"
        );
    }

    // Where a script would throw or never end, the run fails.
    let mut odd = collection.clone();
    odd["requests"][1]["url"] = json!("http://127.0.0.1:9/text");
    let (report, _) = run(json!({"collection":odd}), 1);
    assert_eq!(report["data"]["steps"][1]["error"], "condition");
    odd["requests"][1]["runnerHooks"]["jumps"] = json!([{"to":"Poll"}]);
    let (report, sent) = run(json!({"collection":odd}), 1);
    assert_eq!(sent.split_whitespace().count(), 1000);
    let last = report["data"]["steps"].as_array().unwrap().iter().rev();
    assert!(
        last.clone().any(|s| s["error"] == "limit"),
        "{:?}",
        last.take(4)
    );
}

#[test]
fn api_postman_scripts_match_patterns_schemas_and_packages() {
    let live = Live::new();
    live.tool(
        "curl",
        "cat >request; printf 'HTTP/1.1 200 OK\\r\\nContent-Type: application/json; charset=utf-8\\r\\n\\r\\n'; cat response",
    );
    fs::write(
        live.cwd.join("response"),
        r#"{"id":"SHIP-204","crew":4,"home":{"port":"Kelp Bay"},"site":"https://harbor.test/a"}"#,
    )
    .unwrap();
    let run = |listen: &str, script: &str| {
        let data = import(
            &live,
            json!([{"name":"One","request":if listen == "test" { "https://harbor.invalid/one" } else { "https://harbor.invalid/{{call}}/{{at}}" },
                "event":[{"listen":listen,"script":{"exec":script}}]}]),
            json!({}),
        );
        let plan = json!({"collection":data["collections"][0]});
        let (code, out, _) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
        (code, serde_json::from_str::<Value>(&out).unwrap())
    };
    let ship = "{type: 'object', required: ['id'], properties: {id: {type: 'string', pattern: '^SHIP-'}, crew: {type: 'integer', maximum: 9,},}}";
    for holds in [
        r"pm.expect(pm.response.json().id).to.match(/^ship-\d{3}$/i);",
        r"pm.expect(pm.response.json().site).to.match(/^https?:\/\/['a-z.]+\//); // a comment",
        r"pm.expect(pm.response.json().id).to.not.match(/^ship/);",
        "pm.expect(pm.response.headers.get('Content-Type')).to.match(/^application\\/json/);",
        "pm.expect(_.get(pm.response.json(), 'home.port')).to.eql('Kelp Bay');",
        &format!(
            "const schema = {ship}; pm.test('t', () => {{ pm.response.to.have.jsonSchema(schema); }});"
        ),
        &format!("const body = pm.response.json(); pm.expect(body).to.have.jsonSchema({ship});"),
        &format!("tests['t'] = tv4.validate(pm.response.json(), {ship});"),
        &format!(
            "const schema = {ship}; pm.test('t', () => {{ pm.expect(tv4.validate(pm.response.json(), schema)).to.be.true; }});"
        ),
    ] {
        let (code, out) = run("test", holds);
        assert_eq!(code, Some(0), "{holds}\n{out}");
        assert!(out["data"]["steps"][0]["outcomes"][0]["passed"] == true);
    }
    // Each is the twin of one above that must fail.
    for fails in [
        r"pm.expect(pm.response.json().id).to.match(/^ship-\d{3}$/);",
        r"pm.expect(pm.response.json().crew).to.not.match(/x/);",
        "pm.expect(pm.response.headers.get('Content-Type')).to.match(/json$/);",
        "pm.expect(pm.response.headers.get('X-Berth')).to.not.match(/a/);",
        "pm.expect(_.get(pm.response.json(), 'home.berth')).to.eql('Kelp Bay');",
        "pm.response.to.have.jsonSchema({type: 'object', required: ['berth']});",
        "tests['t'] = tv4.validate(pm.response.json(), {properties: {crew: {type: 'string'}}});",
    ] {
        let (code, out) = run("test", fails);
        assert_eq!(code, Some(1), "{fails}\n{out}");
    }
    for (listen, blocked) in [
        (
            "test",
            r"pm.expect(pm.response.json().id).to.match(/(?=SHIP)/);",
        ),
        (
            "test",
            r"pm.expect(pm.response.json().id).to.match(/ship/gi);",
        ),
        ("test", "pm.expect(pm.response.text()).to.match(/ship/);"),
        (
            "test",
            "pm.expect(_.get(pm.response.json(), 'home.berth')).to.not.eql(1);",
        ),
        (
            "test",
            "pm.expect(_.get(pm.response.json(), 'home.port', 'x')).to.eql('x');",
        ),
        ("test", "pm.response.to.have.jsonSchema({oneOf: []});"),
        (
            "test",
            "pm.response.to.not.have.jsonSchema({type: 'object'});",
        ),
        (
            "test",
            "const schema = {type: kind()}; pm.response.to.have.jsonSchema(schema);",
        ),
        (
            "test",
            "pm.expect(tv4.validate(pm.response.json(), {})).to.be.false;",
        ),
        ("prerequest", "pm.variables.set('call', uuid.v4());"),
        (
            "prerequest",
            "const uuid = require('uuid'); pm.variables.set('call', uuid.v1());",
        ),
        (
            "prerequest",
            "const moment = require('moment'); pm.variables.set('at', moment().add(1, 'day').unix());",
        ),
        (
            "prerequest",
            "pm.sendRequest('https://harbor.invalid/token', () => {});",
        ),
        (
            "prerequest",
            "const x = require('./local'); pm.variables.set('call', 'a');",
        ),
    ] {
        let (code, out) = run(listen, blocked);
        assert_eq!(code, Some(2), "{blocked}\n{out}");
    }
    for script in [
        "const uuid = require('uuid'); const moment = require('moment'); pm.variables.set('call', uuid.v4()); pm.variables.set('at', moment().unix());",
        "const { v4: made } = require('uuid'); pm.variables.set('call', made()); pm.variables.set('at', 1);",
    ] {
        run("prerequest", script);
        let sent = fs::read_to_string(live.cwd.join("request")).unwrap();
        let url = sent.split("harbor.invalid/").nth(1).unwrap();
        let (call, at) = url.split_once('/').unwrap();
        assert!(call.len() == 36 && call.as_bytes()[14] == b'4', "{url}");
        assert!(at.starts_with(|c: char| c.is_ascii_digit()), "{url}");
    }
}
