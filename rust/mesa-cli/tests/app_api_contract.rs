use crate::common::Live;
use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

#[test]
fn api_contract_drift() {
    let live = Live::new();
    let git = |args: &[&str]| live.git(&live.cwd, args);
    git(&["init", "-q", "-b", "main"]);
    let root = live.cwd.join("api.yaml");
    let routes = live.cwd.join("routes.json");
    let spec = r#"openapi: 3.0.3
info:
  title: private-canary
  version: '1'
servers:
  - url: https://private-canary.invalid
paths:
  /ships:
    $ref: './routes.json#/fleet'
x-unknown: private-canary
"#;
    let old = json!({"fleet":{
        "delete":{"responses":{"204":{}}},
        "get":{"responses":{"200":{},"404":{}}}
    }});
    let new = json!({"fleet":{
        "get":{"description":"private-canary","parameters":[{"in":"query","name":"tide","required":true,"example":"private-canary"}],
            "responses":{"200":{"example":"private-canary"}}},
        "post":{"responses":{"201":{}}}
    },"x-other":{"unknown":"private-canary"}}).to_string();
    fs::write(&root, spec).unwrap();
    fs::write(&routes, old.to_string()).unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "Initial contract"]);
    git(&["checkout", "-qb", "change"]);
    fs::write(&routes, &new).unwrap();
    git(&["commit", "-qam", "Remove delete"]);
    let call = |params: &Value| {
        let result = live.said(&["api", "contract", "--json"], &params.to_string(), &[]);
        assert!(!result.to_string().contains("private-canary"));
        result
    };
    let mut params = json!({"repository":live.cwd,"base":"main","spec":"api.yaml","collection":[
        {"method":"GET","url":"https://private-canary.invalid/ships?key=private-canary"},
        {"method":"DELETE","url":"{{baseUrl}}/ships"}
    ]});
    let review = call(&params);
    let data = &review["data"];
    assert_eq!(data["files"], 2, "{review}");
    assert_eq!(data["base"].as_str().unwrap().len(), 40);
    assert_eq!(
        data["breaking"],
        json!([
            "Removed DELETE /ships",
            "GET /ships now requires additional parameters",
            "GET /ships removed response 404"
        ])
    );
    assert_eq!(data["added"], json!(["POST /ships"]));
    assert_eq!(
        data["comparison"],
        json!({"missing":["POST /ships"],"unmatched":1})
    );
    assert_eq!(data["lint"].as_array().unwrap().len(), 2);
    assert!(data["draft"].is_null());
    let sdk = data["sdk"].as_str().unwrap();
    assert!(
        sdk.contains("GET /ships")
            && sdk
                .contains(r#"getShips: {"method":"GET","url":"/ships","required":["query.tide"]"#)
    );
    let docs = data["docs"].as_str().unwrap();
    assert!(docs.contains("Mesa API Studio"));
    assert!(docs.contains("curl") && docs.contains("POST /ships") && !docs.contains("DELETE"));
    params["snapshot"] = data["snapshot"].clone();
    params["action"] = json!("append");
    let mut selection = params.clone();
    selection["selected"] = json!(["GET /ships"]);
    assert_eq!(call(&selection)["error"]["code"], "usage");
    selection["selected"] = json!(["POST /ships"]);
    let missing = call(&selection);
    let requests = missing["data"]["draft"]["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["method"], "POST");
    let mut stale = params.clone();
    stale["collection"][1]["url"] = json!("{{baseUrl}}/another");
    assert_eq!(call(&stale)["error"]["code"], "conflict");
    stale["collection"][1]["method"] = json!("POST");
    assert_eq!(call(&stale)["error"]["code"], "conflict");
    params["action"] = json!("draft");
    assert_eq!(
        call(&params)["data"]["draft"]["requests"][0]["url"],
        "{{baseUrl}}/ships"
    );
    params["action"] = json!("export");
    let exported = call(&params);
    let file = Path::new(exported["data"]["exported"].as_str().unwrap());
    assert!(file.starts_with(live.home.join(".mesa/default")));
    assert_eq!(
        fs::metadata(file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read_to_string(file).unwrap(), docs);
    assert_eq!(call(&params), exported);
    fs::write(file, "locally edited").unwrap();
    assert_eq!(call(&params)["error"]["code"], "conflict");
    assert_eq!(fs::read_to_string(file).unwrap(), "locally edited");
    assert_eq!(fs::read_to_string(&root).unwrap(), spec);
    assert_eq!(fs::read_to_string(&routes).unwrap(), new);
    fs::write(&routes, old.to_string()).unwrap();
    assert_eq!(call(&params)["error"]["code"], "conflict");
    params["action"] = json!("review");
    params["target"] = json!("change");
    assert_eq!(call(&params)["data"]["docs"], docs);
    params["target"] = Value::Null;
    let mut composed = old.clone();
    let get = &mut composed["fleet"]["get"];
    get["responses"]["default"] = json!({"$ref":"response.json"});
    get["requestBody"] = json!({"content":{"application/json":{"schema":{
        "allOf":[{"$ref":"shape.json"}], "default":{"$ref":"ignored-example.json"}
    }}}});
    fs::write(&routes, composed.to_string()).unwrap();
    let shape = live.cwd.join("shape.json");
    fs::write(&shape, r#"{"required":["region"]}"#).unwrap();
    assert_eq!(call(&params)["error"]["code"], "usage");
    fs::write(
        live.cwd.join("response.json"),
        r#"{"description":"fallback"}"#,
    )
    .unwrap();
    let updated = call(&params);
    assert_eq!(updated["data"]["files"], 4, "{updated}");
    assert_eq!(
        updated["data"]["breaking"],
        json!(["GET /ships now requires additional JSON fields"])
    );
    fs::write(&shape, r#"{"allOf":[{"$ref":"shape.json"}]}"#).unwrap();
    assert_eq!(call(&params)["error"]["code"], "usage");
    std::os::unix::fs::symlink(&routes, live.cwd.join("alias.json")).unwrap();
    for reference in [
        "alias.json#/fleet",
        "https://private-canary.invalid/a.json",
        "../outside.json",
        "api.yaml#/paths/~1ships",
    ] {
        fs::write(&root, spec.replace("./routes.json#/fleet", reference)).unwrap();
        assert_eq!(call(&params)["error"]["code"], "usage");
    }
    fs::write(&root, spec).unwrap();
    fs::write(&routes, &new).unwrap();
    let folder = live.cwd.join("Fleet");
    fs::create_dir_all(folder.join(".resources")).unwrap();
    fs::create_dir_all(folder.join("nested/.resources")).unwrap();
    let nested = folder.join("nested/.resources/definition.yaml");
    let folder_meta = "$kind: folder\nx-owner: private-canary\n";
    fs::write(&nested, folder_meta).unwrap();
    let definition = folder.join(".resources/definition.yaml");
    let metadata = "$kind: collection\nx-owner: private-canary\n";
    fs::write(&definition, metadata).unwrap();
    let request = folder.join("nested/list.request.yaml");
    let existing =
        "$kind: http-request\nmethod: GET\nurl: '{{baseUrl}}/ships'\nx-extra: private-canary\n";
    fs::write(&request, existing).unwrap();
    git(&["add", "Fleet"]);
    git(&["commit", "-qm", "Version collection"]);
    let source = json!({"repository":live.cwd,"base":"main","spec":"api.yaml","native":"Fleet"});
    let reviewed = call(&source);
    assert_eq!(
        reviewed["data"]["comparison"]["missing"],
        json!(["POST /ships"]),
        "{reviewed}"
    );
    let mut write = source.clone();
    write["action"] = json!("createRequest");
    write["operation"] = json!("POST /ships");
    write["snapshot"] = reviewed["data"]["snapshot"].clone();
    git(&["checkout", "-qb", "fork"]);
    assert_eq!(call(&write)["error"]["code"], "conflict");
    git(&["checkout", "-q", "change"]);
    fs::write(&definition, format!("{metadata}# edited\n")).unwrap();
    assert_eq!(call(&write)["error"]["code"], "conflict");
    fs::write(&definition, metadata).unwrap();
    fs::write(&nested, format!("{folder_meta}# edited\n")).unwrap();
    assert_eq!(call(&write)["error"]["code"], "conflict");
    fs::write(&nested, folder_meta).unwrap();
    fs::remove_file(&request).unwrap();
    assert_eq!(
        call(&source)["data"]["comparison"]["missing"],
        json!(["GET /ships", "POST /ships"])
    );
    assert_eq!(call(&write)["error"]["code"], "conflict");
    fs::write(&request, existing).unwrap();
    let created = call(&write);
    let generated =
        fs::read_to_string(live.cwd.join(created["data"]["written"].as_str().unwrap())).unwrap();
    assert!(generated.contains("$kind: http-request") && generated.contains("{{baseUrl}}/ships"));
    assert!(!generated.contains("private-canary"));
    assert_eq!(call(&write)["error"]["code"], "conflict");
    let next = call(&source);
    assert_eq!(next["data"]["comparison"]["missing"], json!([]));
    assert_eq!(fs::read_to_string(request).unwrap(), existing);
    assert_eq!(fs::read_to_string(definition).unwrap(), metadata);
    write["action"] = json!("changeMethod");
    write["snapshot"] = next["data"]["snapshot"].clone();
    write["method"] = json!("GET");
    assert_eq!(call(&write)["error"]["code"], "usage");
    assert_eq!(fs::read_to_string(&routes).unwrap(), new);
    write["method"] = json!("PATCH");
    assert_eq!(call(&write)["data"]["written"], "routes.json");
    assert_eq!(fs::read_to_string(&root).unwrap(), spec);
    assert_eq!(
        fs::read_to_string(&routes).unwrap(),
        new.replace("\"post\":", "\"patch\":")
    );
    let refreshed = call(&source);
    for (action, field) in [
        ("exportSdk", "sdk"),
        ("exportCli", "cli"),
        ("export", "docs"),
    ] {
        let mut save = source.clone();
        save["snapshot"] = refreshed["data"]["snapshot"].clone();
        save["action"] = json!(action);
        let result = call(&save);
        assert_eq!(result, call(&save));
        let text = fs::read_to_string(result["data"]["exported"].as_str().unwrap()).unwrap();
        assert_eq!(text, refreshed["data"][field].as_str().unwrap());
        assert!(
            text.contains("PATCH /ships")
                && !text.contains("POST /ships")
                && !text.contains("private-canary")
        );
    }
    let mut pinned = source.clone();
    pinned["target"] = json!("fork");
    let from_fork = call(&pinned);
    assert_eq!(
        from_fork["data"]["comparison"]["missing"],
        json!(["POST /ships"])
    );
    pinned["action"] = json!("changeMethod");
    pinned["snapshot"] = from_fork["data"]["snapshot"].clone();
    pinned["operation"] = json!("POST /ships");
    pinned["method"] = json!("PATCH");
    assert_eq!(call(&pinned)["error"]["code"], "usage");
    let inline = spec.replace(
        "$ref: './routes.json#/fleet'",
        "get: # keep this comment\n      responses: {}",
    );
    let linked = inline.replace(
        "responses: {}",
        "responses:
        '200':
          links:
            self:
              operationRef: '#/paths/~1ships/get'",
    );
    fs::write(&root, &linked).unwrap();
    write["operation"] = json!("GET /ships");
    let link_review = call(&source);
    assert_eq!(
        link_review["data"]["operations"],
        json!(["GET /ships"]),
        "{link_review}"
    );
    write["snapshot"] = link_review["data"]["snapshot"].clone();
    assert_eq!(call(&write)["error"]["code"], "usage");
    assert_eq!(fs::read_to_string(&root).unwrap(), linked);
    fs::write(&root, &inline).unwrap();
    write["snapshot"] = call(&source)["data"]["snapshot"].clone();
    assert_eq!(call(&write)["data"]["written"], "api.yaml");
    assert_eq!(
        fs::read_to_string(&root).unwrap(),
        inline.replace("get:", "patch:")
    );
    assert!(!live.home.join(".mesa/default/api.json").exists());
}

#[test]
fn api_contract_drift_response_types() {
    let live = Live::new();
    let git = |args: &[&str]| live.git(&live.cwd, args);
    let field = |schema: Value| json!({"type":"object","properties":{"private-canary":schema}});
    let text = || json!({"type":"string"});
    let int = || json!({"type":"integer"});
    let tree = json!({"$ref":"#/components/schemas/Tree"});
    // Each case is a route: its schema before and after, and whether that breaks a caller.
    let cases = [
        (field(text()), field(int()), true),
        (text(), json!({"type":"array","items":text()}), true),
        (
            json!({"type":"array","items":field(text())}),
            json!({"type":"array","items":field(int())}),
            true,
        ),
        (
            json!({"additionalProperties":text(),"type":"object"}),
            json!({"additionalProperties":int(),"type":"object"}),
            true,
        ),
        (
            json!({"allOf":[field(text())]}),
            json!({"allOf":[field(int())]}),
            true,
        ),
        (text(), json!({"type":"string","nullable":true}), true),
        (int(), json!({"type":"number"}), true),
        (json!({"type":"number"}), int(), false),
        (json!({"type":["string","null"]}), text(), false),
        (field(json!({})), field(text()), false),
        (json!({"properties":{"count":int()}}), text(), false),
        (
            json!({"properties":{"count":int()}}),
            json!({"properties":{"count":text()}}),
            true,
        ),
        (
            field(text()),
            json!({"type":"object","properties":{"private-canary":text(),"more":int()}}),
            false,
        ),
        (
            field(json!({"type":"string","writeOnly":true})),
            field(json!({"type":"integer","writeOnly":true})),
            false,
        ),
        (tree.clone(), tree.clone(), true),
    ];
    let spec = |after: bool| {
        let mut paths = serde_json::Map::new();
        let mime = if after {
            "application/json"
        } else {
            "Application/JSON; charset=utf-8"
        };
        for (at, (old, new, _)) in cases.iter().enumerate() {
            let schema = if after { new } else { old };
            paths.insert(
                format!("/case{at:02}"),
                json!({"get":{"operationId":format!("case{at}"),"responses":{"200":{"content":{
                    (mime):{"schema":schema}
                }}}}}),
            );
        }
        let leaf = if after { int() } else { text() };
        json!({"openapi":"3.0.3","paths":paths,"components":{"schemas":{"Tree":{
            "type":"object","properties":{"leaf":leaf,"next":tree}
        }}}})
        .to_string()
    };
    let api = live.cwd.join("api.json");
    git(&["init", "-q", "-b", "main"]);
    fs::write(&api, spec(false)).unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "Initial contract"]);
    fs::write(&api, spec(true)).unwrap();
    let params = json!({"repository":live.cwd,"base":"main","spec":"api.json"});
    let call = || live.said(&["api", "contract", "--json"], &params.to_string(), &[]);
    let review = call();
    let broken = cases
        .iter()
        .enumerate()
        .filter(|(_, case)| case.2)
        .map(|(at, _)| format!("GET /case{at:02} response 200 changed JSON types"))
        .collect::<Vec<_>>();
    assert_eq!(review["data"]["breaking"], json!(broken), "{review}");
    assert_eq!(review["data"]["lint"], json!([]));
    assert!(!review.to_string().contains("private-canary"));

    // A schema this review cannot follow is named, never a reason to refuse the rest.
    let beside = json!({"openapi":"3.0.3","paths":{"/ships":{"get":{"operationId":"ships","responses":{
        "200":{"content":{"application/json":{"schema":{"$ref":"#/components/schemas/Ship","nullable":true}}}}
    }}}},"components":{"schemas":{"Ship":{"type":"object"}}}});
    fs::write(&api, beside.to_string()).unwrap();
    assert_eq!(
        call()["data"]["lint"],
        json!(["GET /ships has response types checked only in part."])
    );

    // Two representations of the same media type are alternatives, not an allOf.
    let variants = |content: Value| {
        json!({"openapi":"3.0.3","paths":{"/ships":{"get":{
            "operationId":"ships","responses":{"200":{"content":content}}
        }}}})
        .to_string()
    };
    let many = variants(json!({
        "application/json":{"schema":text()},
        "application/json; charset=utf-8":{"schema":int()}
    }));
    fs::write(&api, many).unwrap();
    git(&["commit", "-qam", "Two representations"]);
    fs::write(&api, variants(json!({"application/json":{"schema":int()}}))).unwrap();
    assert_eq!(call()["data"]["breaking"], json!([]));

    // Only the base is wide. Repeated references must share a single operation budget.
    let wide = (0..1100)
        .map(|i| (format!("p{i}"), text()))
        .collect::<serde_json::Map<_, _>>();
    let references = (0..200)
        .map(|i| (format!("r{i}"), json!({"$ref":"#/components/schemas/Wide"})))
        .collect::<serde_json::Map<_, _>>();
    let mut base: Value = serde_json::from_str(&variants(
        json!({"application/json":{"schema":{"properties":references}}}),
    ))
    .unwrap();
    base["components"] = json!({"schemas":{"Wide":{"properties":wide}}});
    fs::write(&api, base.to_string()).unwrap();
    git(&["commit", "-qam", "Wide base"]);
    fs::write(
        &api,
        variants(json!({"application/json":{"schema":text()}})),
    )
    .unwrap();
    assert_eq!(
        call()["data"]["lint"],
        json!(["GET /ships has response types checked only in part."])
    );
}

#[test]
fn api_contract_drift_matches_postman_path_variables() {
    let live = Live::new();
    let git = |args: &[&str]| live.git(&live.cwd, args);
    git(&["init", "-q", "-b", "main"]);
    let answers = json!({"responses":{"200":{}}});
    let spec = json!({"openapi":"3.0.3","servers":[{"url":"/v2"}],"paths":{
        "/ships/{shipId}":{"get":answers,"delete":answers},
        "/ships/{shipId}/crew/{crewId}":{"get":answers}
    }});
    fs::write(live.cwd.join("api.json"), spec.to_string()).unwrap();
    let folder = live.cwd.join("Fleet");
    fs::create_dir(&folder).unwrap();
    for (file, url) in [
        ("one", "{{baseUrl}}/v2/ships/:shipId?full=:shipId"),
        (
            "crew",
            "https://example.invalid:8443/v2/ships/:shipId/crew/{{crewId}}",
        ),
        ("other", "{{baseUrl}}/v2/ships/shipId"),
    ] {
        fs::write(
            folder.join(format!("{file}.request.yaml")),
            format!("$kind: http-request\nmethod: GET\nurl: '{url}'\n"),
        )
        .unwrap();
    }
    git(&["add", "."]);
    git(&["commit", "-qm", "Fleet"]);
    let mut params =
        json!({"repository":live.cwd,"base":"main","spec":"api.json","native":"Fleet"});
    let call = |params: &Value| live.said(&["api", "contract", "--json"], &params.to_string(), &[]);
    let review = call(&params);
    assert_eq!(
        review["data"]["comparison"],
        json!({"missing":["DELETE /v2/ships/{shipId}"],"unmatched":1}),
        "{review}"
    );
    // The matched route cannot be added a second time.
    params["action"] = json!("createRequest");
    params["operation"] = json!("GET /v2/ships/{shipId}");
    params["snapshot"] = review["data"]["snapshot"].clone();
    assert_eq!(call(&params)["error"]["code"], "usage");
}

#[test]
fn api_contract_drift_exports_branded_offline_examples_from_the_reviewed_revision() {
    let live = Live::new();
    let git = |args: &[&str]| live.git(&live.cwd, args);
    git(&["init", "-q", "-b", "main"]);
    let spec = live.cwd.join("api.json");
    let body = live.cwd.join("body.json");
    let routes = json!({
        "openapi":"3.0.3",
        "info":{"title":"private-canary","x-mesa-brand":"Harbor"},
        "paths":{"/ships":{"post":{"requestBody":{"$ref":"body.json"},"responses":{"201":{}}}}}
    });
    let schema = json!({"content":{"application/json":{
        "example":{"name":"private-canary"},
        "schema":{"type":"object","allOf":[
            {"required":["name","size","password","<script>","hidden","internal"]},
            {"properties":{"name":{"type":"string","default":"private-canary"},
                "size":{"type":"integer","example":42},"password":{"type":"string"},
                "hidden":{"format":"password"},"internal":{"readOnly":true}}}
        ]}
    }}});
    fs::write(&spec, routes.to_string()).unwrap();
    fs::write(&body, schema.to_string()).unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "Public examples"]);
    fs::write(&spec, r#"{"openapi":"3.0.3","info":{"x-mesa-brand":"<script>private-canary"},"paths":{"/local":{"get":{}}}}"#).unwrap();
    fs::write(&body, "{}").unwrap();
    let call = |params: &Value| {
        let reply = live.said(&["api", "contract", "--json"], &params.to_string(), &[]);
        assert!(!reply.to_string().contains("private-canary"));
        reply
    };
    let mut params = json!({"repository":live.cwd,"base":"main","spec":"api.json"});
    let working = call(&params);
    assert!(
        working["data"]["html"]
            .as_str()
            .unwrap()
            .contains("<h1>API reference</h1>")
    );
    params["target"] = json!("main");
    let review = call(&params);
    let data = &review["data"];
    for field in ["docs", "html", "cli"] {
        let output = data[field].as_str().unwrap();
        assert!(field == "cli" || output.contains("Content-Type: application/json"));
        assert!(output.contains(r#""name":"example""#) && output.contains(r#""size":1"#));
        assert!(!output.contains("password") && !output.contains("<script>"));
        assert!(!output.contains("hidden") && !output.contains("internal"));
        assert!(!output.contains("/local") && output.contains("POST /ships"));
    }
    let sdk = data["sdk"].as_str().unwrap();
    assert!(
        sdk.contains(r#"postShips: {"method":"POST","url":"/ships","required":[],"path":[]"#),
        "{}",
        &sdk[..600]
    );
    let command = data["cli"].as_str().unwrap();
    assert!(
        command.starts_with("#!/usr/bin/env node\n") && command.contains(&sdk[..sdk.len() / 2])
    );
    assert!(
        data["docs"]
            .as_str()
            .unwrap()
            .contains("# Harbor API reference")
    );
    let html = data["html"].as_str().unwrap();
    assert!(html.contains("<h1>Harbor API reference</h1>") && html.contains("default-src 'none'"));
    params["action"] = json!("exportHtml");
    params["snapshot"] = data["snapshot"].clone();
    let exported = call(&params);
    let path = Path::new(exported["data"]["exported"].as_str().unwrap());
    assert_eq!(path.extension().unwrap(), "html");
    assert_eq!(fs::read_to_string(path).unwrap(), html);
    assert_eq!(call(&params), exported);
    fs::write(path, "local edits").unwrap();
    assert_eq!(call(&params)["error"]["code"], "conflict");
    assert_eq!(fs::read_to_string(path).unwrap(), "local edits");
}
