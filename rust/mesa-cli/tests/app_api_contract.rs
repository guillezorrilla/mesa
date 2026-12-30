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
        "get":{"description":"private-canary","parameters":[{"in":"query","name":"private-canary","required":true}],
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
    assert!(data["sdk"].as_str().unwrap().contains("GET /ships"));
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
    assert!(!live.home.join(".mesa/default/api.json").exists());
}
