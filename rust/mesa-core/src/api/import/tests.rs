use super::parse;

#[test]
fn nested_postman_requests_preserve_templates_but_omit_secrets_and_scripts() {
    let preview = parse(r#"{
        "info":{"name":"Shop","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
        "event":[{"script":{"exec":["do-not-copy"]}}],
        "variable":[{"key":"password","value":"do-not-copy"}],
        "item":[{"name":"Shop","item":[{"name":"Cart","item":[
            {"name":"Add","request":{"method":"POST","url":{"raw":"{{host}}/cart?api_key=do-not-copy"},
            "header":[{"key":"Authorization","value":"Bearer {{token}}"},{"key":"Cookie","value":"do-not-copy"}],
            "body":{"mode":"raw","raw":"{}"}}},
            {"name":"Read","request":"{{host}}/cart"},
            {"name":"Login","request":{"url":"{{host}}/login","body":{"mode":"raw","raw":"{\"password\":\"do-not-copy\"}"}}}
        ]}]}]
    }"#).unwrap();
    let requests = &preview.collections[0].requests;
    assert_eq!(requests[0].folder, "Shop/Cart");
    assert_eq!(requests[0].url, "{{host}}/cart");
    assert_eq!(requests[0].headers[0].value, "Bearer {{token}}");
    assert_eq!(requests[0].body, "{}");
    assert_ne!(requests[0].id, requests[1].id);
    assert!(requests[2].body.is_empty());
    assert!(!preview.warnings.is_empty());
    assert!(!format!("{preview:?}").contains("do-not-copy"));
}

#[test]
fn environment_honors_disabled_and_secret_rows() {
    let preview = parse(
        r#"{"name":"Local","_postman_variable_scope":"environment","values":[
        {"key":"host","value":"https://example.test","enabled":false},
        {"key":"custom","value":"private","type":"secret"}]}"#,
    )
    .unwrap();
    let vars = &preview.environments[0].variables;
    assert!(!vars[0].enabled);
    assert_eq!(vars[0].value, "https://example.test");
    assert!(vars[1].value.is_empty());
    assert!(parse(r#"{"swagger":"1.2","paths":{}}"#).is_err());
}

#[test]
fn openapi_uses_templates_and_never_follows_references() {
    let yaml = r#"
openapi: 3.0.3
info:
  title: Shop
servers:
  - url: https://example.test/v1/
paths:
  /items/{id}:
    get:
      summary: Item
      tags: [Shop]
  /other:
    $ref: https://example.test/do-not-copy
"#;
    let preview = parse(yaml).unwrap();
    let requests = &preview.collections[0].requests;
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].url, "https://example.test/v1/items/{{id}}");
    assert_eq!(requests[0].folder, "Shop");
    assert!(!preview.warnings.is_empty());
    assert!(!format!("{preview:?}").contains("do-not-copy"));
    let json = parse(r#"{"openapi":"3.1.0","paths":{"/items":{"post":{}}}}"#).unwrap();
    assert_eq!(json.collections[0].requests[0].url, "{{baseUrl}}/items");
}

#[test]
fn swagger_and_local_references_become_ready_requests() {
    let doc = serde_json::json!({
        "swagger":"2.0", "host":"harbor.invalid", "basePath":"/v1", "schemes":["http","https"],
        "securityDefinitions":{"login":{"type":"basic"}}, "security":[{"login":[]}],
        "parameters":{"port":{"in":"query","name":"port","required":true,"type":"string"}},
        "definitions":{
            "Ship":{"properties":{"name":{"type":"string"},"size":{"enum":["small"]},
                "crew":{"type":"array","items":{"$ref":"#/definitions/Crew"}}}},
            "Crew":{"properties":{"age":{"type":"integer"},"password":{"type":"string"}}},
            "Loop":{"properties":{"next":{"$ref":"#/definitions/Loop"}}}
        },
        "paths":{
            "/ships/{id}":{"put":{"description":"Rename a ship.","parameters":[
                {"$ref":"#/parameters/port"},
                {"in":"body","name":"ship","schema":{"$ref":"#/definitions/Ship"}}],
                "responses":{"200":{}}}},
            "/loop":{"post":{"parameters":[{"in":"body","name":"b","schema":{"$ref":"#/definitions/Loop"}}]}}
        }
    });
    let preview = parse(&doc.to_string()).unwrap();
    let find = |method: &str| {
        let mut all = preview.collections[0].requests.iter();
        all.find(|r| r.method == method).unwrap()
    };
    let put = find("PUT");
    assert_eq!(
        put.url,
        "https://harbor.invalid/v1/ships/{{id}}?port={{port}}"
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&put.body).unwrap(),
        serde_json::json!({"name":"example","size":"small","crew":[{"age":1}]})
    );
    assert!(put.description.starts_with("Rename a ship."));
    assert_eq!(serde_json::json!(put.auth), "basic");
    assert_eq!(put.checks.len(), 1);
    // A schema that contains itself ends, and leaves the body to the reader.
    assert!(find("POST").body.is_empty());
    assert!(preview.warnings.iter().any(|w| w.contains("references")));
}

#[test]
fn openapi_reads_mixed_schemas_and_skips_what_it_never_uses() {
    let big = "x".repeat(1 << 20);
    let paths: serde_json::Map<String, serde_json::Value> = (0..20)
        .map(|i| {
            let answer = serde_json::json!({"$ref":"#/components/responses/Big"});
            (
                format!("/{i}"),
                serde_json::json!({"get":{"responses":{"200":answer}}}),
            )
        })
        .collect();
    let mut doc = serde_json::json!({"openapi":"3.0.0","paths":paths,"components":{
        "responses":{"Big":{"description":big}},
        "schemas":{"Base":{"properties":{"id":{"type":"integer"}}}}}});
    doc["paths"]["/ships"] = serde_json::json!({"post":{"requestBody":{"content":{"application/json":{"schema":{
        "allOf":[{"$ref":"#/components/schemas/Base"},{"$ref":"other.yaml"}],
        "properties":{"name":{"type":"string"}}}}}}}});
    let preview = parse(&doc.to_string()).unwrap();
    let requests = &preview.collections[0].requests;
    assert_eq!(requests.len(), 21);
    let ships = requests.iter().find(|r| r.method == "POST").unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&ships.body).unwrap(),
        serde_json::json!({"id":1,"name":"example"})
    );
}

#[test]
fn import_guard_limits_shared_paths_before_copying_them() {
    let long = "a".repeat(1 << 18);
    let mut paths = serde_json::Map::new();
    for i in 0..34 {
        paths.insert(format!("/{i}"), serde_json::json!({"get":{}}));
    }
    let openapi = serde_json::json!({"openapi":"3.1.0","servers":[{"url":long}],"paths":paths});
    let postman = serde_json::json!({"info":{},"item":[{"name":long,
        "item":vec![serde_json::json!({"request":"{{host}}/item"});34]}]});
    for doc in [openapi, postman] {
        let error = parse(&doc.to_string()).unwrap_err();
        assert!(error.contains("expands beyond"));
    }
    let secured = serde_json::json!({
        "openapi":"3.1.0", "paths":paths, "security":[{"access":[]}],
        "components":{"securitySchemes":{"access":{"type":"apiKey","in":"header","name":long}}}
    });
    let error = super::openapi::collection(&secured, &mut vec![], Some("checkout")).unwrap_err();
    assert!(error.contains("expands beyond"));

    let mut budget = super::Budget {
        requests: super::REQUEST_LIMIT,
        bytes: 0,
    };
    assert!(budget.request(0).is_err());
}

#[test]
fn openapi_3_2_query_imports_and_custom_methods_are_reported() {
    let read = parse(
        r#"{"openapi":"3.2.0","paths":{"/ships":{"query":{},"additionalOperations":{"LINK":{}}}}}"#,
    )
    .unwrap();
    assert_eq!(read.collections[0].requests[0].method, "QUERY");
    assert!(read.warnings.iter().any(|w| w.contains("custom methods")));
}
