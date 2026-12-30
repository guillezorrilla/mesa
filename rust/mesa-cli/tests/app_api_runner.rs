//! Drive the shipped CLI and transport with an invented curl. No sockets.
use crate::common::{Live, until};
use serde_json::{Value, json};
use std::fs;

#[test]
fn api_collection_run() {
    let live = Live::new();
    live.tool("curl", r#"
config=$(cat)
echo called >> calls
case "$config" in
  *'/start/one'*) echo start1 >> order ;;
  *'/start/two'*) echo start2 >> order ;;
  *'/finish/private-id/one'*) echo finish1 >> order ;;
  *'/finish/private-id/two'*) echo finish2 >> order; code=422 ;;
  *'/start/wait'*) touch waiting; exec /bin/sleep 20 ;;
  *) exit 97 ;;
esac
printf 'HTTP/1.1 %s Test\r\nX-Private: private-header\r\n\r\n{"private-path":"private-id","large":18446744073709551617}' "${code:-200}"
"#);
    let collection = |items: Value| json!({"info":{"name":"private-name"},"item":items});
    let import = |items| {
        live.said(
            &["api", "import", "--json"],
            &collection(items).to_string(),
            &[],
        )["data"]["collections"][0]
            .clone()
    };
    let mut source = import(json!([
        {"name":"Fleet","item":[
            {"name":"Finish","request":"https://private-host.invalid/finish/{{previous}}/{{ship}}"},
            {"name":"Start","request":"https://private-host.invalid/start/{{ship}}"}
        ]},
        {"name":"Fleet2","item":[{"name":"Skip","request":"https://example.invalid/never"}]}
    ]));
    let requests = &mut source["requests"];
    requests[0]["checks"] = json!([
        {"kind":"status","value":200},
        {"kind":"jsonPointer","value":"/private-path"},
        {"kind":"header","value":{"name":"X-Private","equals":"private-header"}},
        {"kind":"jsonType","value":{"pointer":"/private-path","type":"string"}},
        {"kind":"jsonEquals","value":{"pointer":"/private-path","equals":r#""private-id""#}}
    ]);
    let start = requests[1]["id"].as_str().unwrap().to_owned();
    let mut plan = json!({
        "folder":"Fleet", "runId":"fixture-1", "order":[start,requests[0]["id"]],
        "captures":{(start):"/private-path"}, "collection":source,
        "dataset":{"format":"csv","text":"ship,note\r\none,\"private-a,b\"\r\ntwo,private-b\r\n"}
    });
    let run = |plan: &Value, expected| {
        let (code, out, err) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
        assert!(!out.contains("private-") && err.is_empty());
        assert_eq!(code, Some(expected), "{out}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let mut blocked = plan.clone();
    // Finish is scheduled second. A protocol client must stop the entire run before Start.
    blocked["collection"]["requests"][0]["client"] =
        json!({"kind":"WebSocket","expected":"private-event"});
    assert!(
        run(&blocked, 2)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("HTTP requests only")
    );
    let mut protocol = blocked["collection"]["requests"][0].clone();
    let send = |command, request: &Value| {
        live.said(
            &["api", command, "--json"],
            &json!({"request":request,"variables":[]}).to_string(),
            &[],
        )
    };
    assert!(
        send("send", &protocol)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("api protocol")
    );
    protocol["requiresScript"] = json!(true);
    assert!(
        send("protocol", &protocol)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Unsupported scripts")
    );
    let mut blocked = plan.clone();
    blocked["collection"]["requests"][0]["event"] = json!([{"script":"private-hook"}]);
    assert_eq!(
        run(&blocked, 2)["error"]["details"]["path"],
        "/collection/requests/0"
    );
    let scripted = import(
        json!([{"name":"Allowed","request":"https://example.invalid/never"},
        {"name":"Folder","event":[{"script":{"exec":["private-hook"]}}],"item":[
            {"name":"Blocked","request":"https://example.invalid/never"}]}]),
    );
    assert!(!scripted.to_string().contains("private-hook"));
    let refused = live.said(
        &["api", "send", "--json"],
        &json!({"request":scripted["requests"][1],"variables":[]}).to_string(),
        &[],
    );
    assert_eq!(refused["ok"], false);
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Unsupported scripts")
    );
    assert_eq!(
        run(&json!({"collection":scripted}), 2)["error"]["details"]["path"],
        "/collection/requests/1"
    );
    let mut invalid = plan.clone();
    invalid["dataset"]["text"] = json!("ship,ship\none,two");
    run(&invalid, 2);
    let mut invalid = plan.clone();
    invalid["order"][0] = invalid["order"][1].clone();
    run(&invalid, 2);
    let mut invalid = plan.clone();
    invalid["dataset"] =
        json!({"format":"json","text":r#"[{"ship":"one"},{"ship":["private-invalid"]}]"#});
    run(&invalid, 2);
    invalid["dataset"]["text"] = json!(r#"[{"ship":"one"},{"ship":18446744073709551617}]"#);
    run(&invalid, 2);
    let mut mapped = plan.clone();
    mapped["dataset"]["text"] = json!("ship,column\none,X-Ship\ntwo,Authorization");
    mapped["collection"]["requests"][0]["runnerHooks"] =
        json!({"input":{"source":"column","name":"headerName"}});
    mapped["collection"]["requests"][0]["headers"] =
        json!([{"key":"{{headerName}}","value":"private-value","enabled":true,"description":""}]);
    assert!(
        run(&mapped, 2)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("row 2")
    );
    let mut graphql = plan.clone();
    graphql["collection"]["requests"][0]["bodyDraft"] =
        json!({"mode":"GraphQL","format":"JSON","variables":"[]"});
    assert!(
        run(&graphql, 2)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("GraphQL")
    );
    let mut oversized = plan.clone();
    oversized["dataset"]["text"] = json!(format!("ship\n{}", "one\n".repeat(501)));
    run(&oversized, 2);
    let mut private = plan.clone();
    private["collection"]["requests"][0]["auth"] = json!("inherit");
    assert!(
        run(&private, 2)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("/collection/requests/0")
    );
    let mut file = plan.clone();
    file["collection"]["requests"][0]["bodyDraft"] = json!({"mode":"binary","format":"Text"});
    assert!(
        run(&file, 2)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("individual send")
    );
    let start = &plan["order"][0];
    let mut subset = plan.clone();
    subset["selection"] = subset["order"].clone();
    run(&subset, 2);
    subset.as_object_mut().unwrap().remove("order");
    let mut skip = subset["collection"]["requests"][2].clone();
    skip["folder"] = json!("Fleet");
    skip["requiresScript"] = json!(true);
    let items = subset["collection"]["requests"].as_array_mut().unwrap();
    items.truncate(2);
    items.insert(0, skip);
    for item in &mut items[1..] {
        item["checks"] = json!([{"kind":"status","value":200}]);
    }
    for selection in [
        Value::Null,
        json!([]),
        json!([start, start]),
        json!([start, "missing"]),
    ] {
        let mut bad = subset.clone();
        bad["selection"] = selection;
        run(&bad, 2);
    }
    let mut outside = subset.clone();
    outside["collection"]["requests"][1]["folder"] = json!("Fleet2");
    run(&outside, 2);
    let mut blocked = subset.clone();
    blocked["selection"][1] = blocked["collection"]["requests"][0]["id"].clone();
    assert_eq!(
        run(&blocked, 2)["error"]["details"]["path"],
        "/collection/requests/0"
    );
    let calls = live.cwd.join("calls");
    assert!(!calls.exists());

    let result = run(&plan, 1);
    let report = &result["data"];
    assert_eq!(report["state"], "failed");
    assert_eq!(report["failed"], 1);
    assert_eq!(report["steps"][3]["row"], 2);
    assert_eq!(report["steps"][3]["requestIndex"], 0);
    assert_eq!(report["steps"][3]["status"], 422);
    assert_eq!(
        report["steps"][3]["outcomes"],
        json!([
            {"label":"Status equals 200","passed":false},
            {"label":"JSON contains path","passed":true},
            {"label":"Header check","passed":true},
            {"label":"JSON type","passed":true},
            {"label":"JSON value","passed":true}
        ])
    );
    assert_eq!(
        fs::read_to_string(live.cwd.join("order")).unwrap(),
        "start1\nfinish1\nstart2\nfinish2\n"
    );
    plan["bail"] = json!(true);
    plan["dataset"] = json!({"format":"json","text":r#"[{"ship":"two"},{"ship":"one"}]"#});
    let bailed = run(&plan, 1);
    assert_eq!(bailed["data"]["state"], "bailed");
    assert_eq!(bailed["data"]["steps"].as_array().unwrap().len(), 2);
    plan["dataset"]["text"] = json!(r#"[{"ship":"one"}]"#);
    assert_eq!(run(&plan, 0)["data"]["state"], "passed");

    plan["dataset"]["text"] = json!(r#"[{"ship":"wait"}]"#);
    std::thread::scope(|scope| {
        let child = scope.spawn(|| run(&plan, 130));
        until("fake curl waiting", || live.cwd.join("waiting").exists());
        let cancel = live.said(
            &["api", "cancel", "--json"],
            r#"{"runId":"fixture-1"}"#,
            &[],
        );
        assert_eq!(cancel["data"]["cancelled"], true);
        assert_eq!(child.join().unwrap()["data"]["state"], "cancelled");
    });
    assert_eq!(fs::read_to_string(calls).unwrap().lines().count(), 9);
    assert!(
        !live
            .home
            .join(".mesa/default/asks/fixture-1.api-run")
            .exists()
    );
    let mut unsafe_origin = plan.clone();
    unsafe_origin["collection"]["requests"][0]["url"] = json!("https://{{previous}}.invalid/");
    unsafe_origin["dataset"]["text"] = json!(r#"[{"ship":"one"}]"#);
    let result = run(&unsafe_origin, 1);
    assert_eq!(result["data"]["steps"][1]["error"], "request");
    assert_eq!(
        fs::read_to_string(live.cwd.join("calls"))
            .unwrap()
            .lines()
            .count(),
        10
    );
    let mut imprecise = plan.clone();
    imprecise["dataset"]["text"] = json!(r#"[{"ship":"one"}]"#);
    let id = imprecise["order"][0].as_str().unwrap().to_owned();
    imprecise["captures"][id] = json!("/large");
    let result = run(&imprecise, 1);
    assert_eq!(result["data"]["steps"][0]["error"], "capture");
    assert_eq!(result["data"]["steps"].as_array().unwrap().len(), 1);
    plan["timeoutMs"] = json!(50);
    assert_eq!(run(&plan, 9)["data"]["state"], "timeout");

    subset["dataset"] = json!({"format":"json","text":r#"[{"ship":"one"},{"ship":"two"}]"#});
    let selected = run(&subset, 1);
    let mut expected: Value = serde_json::from_str(include_str!(
        "../../../apps/desktop/src/features/api/runner/selectedRun.json"
    ))
    .unwrap();
    for (i, step) in expected["steps"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        step["elapsedMs"] = json!(selected["data"]["steps"][i]["elapsedMs"].as_u64().unwrap());
    }
    assert_eq!(selected["data"], expected);
}

#[test]
fn api_collection_run_hooks() {
    let live = Live::new();
    live.tool(
        "curl",
        r#"
input=$(cat)
echo called >> calls
case "$input" in
  *'/start/one'*) code=200 ;;
  *'/finish/private-id/one'*) code=200 ;;
  *'/start/two'*) code=422 ;;
  *'/start/wait'*) touch ready; code=200 ;;
  *) exit 97 ;;
esac
printf 'HTTP/1.1 %s Test\r\n\r\n{"data":{"id":"private-id"}}' "$code"
"#,
    );
    let import = |source: &str| {
        let doc = json!({"info":{"name":"Demo"},
            "event":[{"listen":"prerequest","script":{"exec":[
                "pm.variables.set('ship', pm.iterationData.get('item'));"
            ]}}, {"listen":"test","script":{"disabled":true,"exec":["unknown();"]}}],
            "item":[{"name":"Fleet","event":[{"listen":"test","script":{"exec":[
                "pm.test('private-label', function(done) { pm.response.to.have.status(200); setTimeout(done, 5); });",
                "pm.visualizer.set('{{status}}', {status: pm.response.code});"
            ]}}],"item":[
                {"name":"Start","request":"https://example.invalid/start/{{ship}}",
                    "event":[{"listen":"test","script":{"exec":source}}]},
                {"name":"Finish","request":"https://example.invalid/finish/{{orderId}}/{{ship}}"}
            ]}]
        });
        let preview = live.said(&["api", "import", "--json"], &doc.to_string(), &[]);
        let text = preview.to_string();
        assert!(!text.contains("private-") && !text.contains("pm.") && !text.contains(source));
        json!({"collection":preview["data"]["collections"][0], "runId":"mapped", "bail":true,
            "dataset":{"format":"csv","text":"item\none\ntwo\n"}})
    };
    let run = |plan: &Value, expected| {
        let (code, out, err) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
        assert_eq!(code, Some(expected), "{out}");
        assert!(!out.contains("private-") && err.is_empty());
        serde_json::from_str::<Value>(&out).unwrap()
    };
    for (source, reason) in [
        ("const _ = require('private-package');", "package"),
        ("const_ = require('lodash');", "package"),
        (
            "pm.variables.set('id', pm.response.json().data.0);",
            "script",
        ),
        (
            "pm.test('bad', () => { pm.response.to.have.status(200); pm.expect(pm.response.responseTime).to.be.below(1); });",
            "script",
        ),
        (
            "pm.test('bad', (done) => { pm.response.to.have.status(200); });",
            "completion",
        ),
        (
            "pm.test('private-label', () => { pm.response.to.have.status(0200); });",
            "script",
        ),
        (
            "pm.visualizer.set('<b>private-template</b>');",
            "visualizer",
        ),
        (
            "pm.test('private-label', function(done) { pm.response.to.have.status(200); setTimeout(done, 9999); });",
            "completion",
        ),
        (
            "pm.test('private-label', () => { pm.response.to.have.status(200); }); unknown();",
            "script",
        ),
    ] {
        let refused = run(&import(source), 2);
        assert_eq!(
            refused["error"]["details"]["operation"], reason,
            "{refused}"
        );
        assert_eq!(
            refused["error"]["details"]["path"],
            "/collection/requests/0"
        );
    }
    for newline in ["\n", "\r\n", "\r", "\u{2028}", "\u{2029}"] {
        let test = "pm.test('limit', () => { pm.response.to.have.status(200); });";
        let allowed = import(&format!("{}{test}", newline.repeat(127)));
        assert_eq!(
            allowed["collection"]["requests"][0]["checks"][1]["value"], 200,
            "{newline:?}"
        );
        let blocked = import(&format!("{}{test}", newline.repeat(128)));
        assert_eq!(
            blocked["collection"]["requests"][0]["runnerHooks"]["blocked"], "script",
            "{newline:?}"
        );
    }
    let overflow = format!(
        "pm.test('many', () => {{ {} }});",
        "pm.response.to.have.status(200);".repeat(32)
    );
    assert_eq!(
        run(&import(&overflow), 2)["error"]["details"]["operation"],
        "script"
    );
    let mut plan = import(
        "pm.test('private-timing', () => { pm.expect(pm.response.responseTime).to.be.below(60001); pm.expect(pm.response.responseTime).to.be.at.most(60000); }); const _ = require('lodash'); pm.collectionVariables.set('orderId', _.get(pm.response.json(), 'data.id'));",
    );
    let mut malformed = plan.clone();
    malformed["collection"]["requests"][1]["runnerHooks"]["exec"] = json!("private-hook");
    assert_eq!(
        run(&malformed, 2)["error"]["details"]["path"],
        "/collection/requests/1"
    );
    let mut conflict = plan.clone();
    conflict["collection"]["requests"][0]["runnerHooks"]["output"]["name"] = json!("previous");
    let id = conflict["collection"]["requests"][1]["id"]
        .as_str()
        .unwrap();
    conflict["captures"] = json!({(id):"/data/id"});
    assert!(
        run(&conflict, 2)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("reserved")
    );
    let mut missing = plan.clone();
    missing["dataset"]["text"] = json!("other\none");
    run(&missing, 2);
    let calls = live.cwd.join("calls");
    assert!(!calls.exists());

    let result = run(&plan, 1);
    let steps = result["data"]["steps"].as_array().unwrap();
    assert_eq!(result["data"]["state"], "bailed");
    assert_eq!(steps.len(), 3);
    assert_eq!(steps[0]["waitMs"], 5);
    assert_eq!(
        steps[0]["outcomes"],
        json!([
            {"label":"Status equals 200","passed":true},
            {"label":"Response within 60000 ms","passed":true},
            {"label":"Response within 60000 ms","passed":true}
        ])
    );
    assert_eq!(steps[1]["passed"], true);
    assert_eq!(steps[2]["statusView"], true);
    assert_eq!(steps[2]["row"], 2);
    assert_eq!(steps[2]["status"], 422);

    plan["collection"]["requests"][0]["runnerHooks"]["waitMs"] = json!(1000);
    plan["dataset"]["text"] = json!("item\nwait\none");
    std::thread::scope(|scope| {
        let child = scope.spawn(|| run(&plan, 130));
        until("waiting for hook completion", || {
            live.cwd.join("ready").exists()
        });
        let cancelled = live.said(&["api", "cancel", "--json"], r#"{"runId":"mapped"}"#, &[]);
        assert_eq!(cancelled["data"]["cancelled"], true);
        let stopped = child.join().unwrap();
        assert_eq!(stopped["data"]["state"], "cancelled");
        assert_eq!(stopped["data"]["planned"], 4);
        assert_eq!(stopped["data"]["steps"].as_array().unwrap().len(), 1);
        assert_eq!(stopped["data"]["steps"][0]["error"], "cancelled");
    });
    assert!(!live.home.join(".mesa/default/asks/mapped.api-run").exists());
    assert_eq!(fs::read_to_string(&calls).unwrap().lines().count(), 4);
    plan["timeoutMs"] = json!(750);
    let timed = run(&plan, 9);
    let mut expected: Value = serde_json::from_str(include_str!(
        "../../../apps/desktop/src/features/api/runner/hookTimeout.json"
    ))
    .unwrap();
    // Only the exchange clock varies between the CLI and the desktop fixture.
    let elapsed = timed["data"]["steps"][0]["elapsedMs"].as_u64().unwrap();
    expected["steps"][0]["elapsedMs"] = json!(elapsed);
    assert_eq!(timed["data"], expected);
    assert!(!live.home.join(".mesa/default/asks/mapped.api-run").exists());
    assert_eq!(fs::read_to_string(calls).unwrap().lines().count(), 5);
}

#[test]
fn api_collection_run_feature_flags() {
    let live = Live::new();
    live.tool(
        "curl",
        r#"
cat >/dev/null
echo called >> calls
printf 'HTTP/1.1 201 Created\r\n\r\n'
cat response
"#,
    );
    let run = |expr: &str, expected| {
        let source =
            format!("pm.test('private-label', () => {{ pm.expect(pm.response.json().{expr}); }});");
        let doc = json!({"info":{"name":"Shop"},
            "event":[{"listen":"test","script":{"exec":"pm.test('created', () => { pm.response.to.have.status(201); });"}}],
            "item":[{"name":"Feature","request":{"method":"POST","url":"https://example.invalid/features","body":{"mode":"raw","raw":"{\"enabled\":true}"}},
            "event":[{"listen":"test","script":{"exec":source}}]}]});
        let preview = live.said(&["api", "import", "--json"], &doc.to_string(), &[]);
        assert!(
            !preview.to_string().contains("private-label") && !preview.to_string().contains("pm.")
        );
        let plan = json!({"collection":preview["data"]["collections"][0],"runId":"feature"});
        let (code, out, err) = live.run(&["api", "run", "--json"], &plan.to_string(), &[]);
        assert_eq!(code, Some(expected), "{out} {err}");
        serde_json::from_str::<Value>(&out).unwrap()
    };
    for invalid in [
        "token).to.eql(true",
        "data..flag).to.eql(false",
        "id * 2).to.eql(246",
        "flag).to.equal(true || false",
        "flag).to.eql(true); unknown(",
    ] {
        assert_eq!(run(invalid, 2)["error"]["details"]["operation"], "script");
    }
    assert!(!live.cwd.join("calls").exists());
    let checks = "enabled).to.eql(true); pm.expect(pm.response.json().flags.deleted).to.equal(false); pm.expect(pm.response.json().error).to.eql(null";
    for (body, code) in [
        (
            json!({"enabled":true,"flags":{"deleted":false},"error":null}),
            0,
        ),
        (json!({"enabled":"true","flags":{"deleted":true}}), 1),
    ] {
        fs::write(live.cwd.join("response"), body.to_string()).unwrap();
        let report = run(checks, code);
        let outcomes = report["data"]["steps"][0]["outcomes"].as_array().unwrap();
        assert_eq!(outcomes.len(), 4);
        assert_eq!(outcomes[0]["label"], "Status equals 201");
        assert!(
            outcomes[1..]
                .iter()
                .all(|check| check["passed"] == (code == 0))
        );
    }
}
