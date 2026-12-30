//! One local export, two independent edits, and recovery from the earlier handoff.
use crate::common::Live;
use serde_json::{Value, json};
use std::fs;

#[test]
fn api_workspace_sharing() {
    let live = Live::new();
    let private = "fixture-only-value";
    let pair = json!({"key":"region","value":private,"enabled":true,"description":private});
    let mut library = json!({"revision":0,"workspaces":[{
        "id":"west","name":"Harbor","environments":[{"id":"dev","name":private,"variables":[pair]}],
        "presets":[{"kind":"headers","name":private,"rows":[pair]}],
        "collections":[{"id":"fleet","name":"Fleet","variables":[pair],"description":private,
            "source":{"project":private,"session":private,"file":"local.json"},
            "requests":[{"id":"list","name":"GET /ships","folder":private,"method":"GET",
                "url":format!("{{{{host}}}}/ships?region={private}"),"description":private,"body":private,
                "params":[{"part":format!("region={private}"),"description":private,"enabled":true}],
                "bodyDraft":{"mode":"raw","format":"Text","raw":private},
                "headers":[pair,{"key":"Authorization","value":"Bearer {{token}}","enabled":true,"description":private}],
                "settings":{"timeoutMs":30000,"followRedirects":false,"maxRedirects":10,
                    "verifyTls":true,"httpVersion":"Auto"}
            }]
        }]
    }]});
    assert_eq!(
        live.said(&["api", "save", "--json"], &library.to_string(), &[])["ok"],
        true
    );
    let export = |revision: u64, paths: bool| {
        let input =
            json!({"workspace":"west","revision":revision,"author":"Bea","includePaths":paths});
        let result = live.said(&["api", "share", "--json"], &input.to_string(), &[]);
        assert!(!result.to_string().contains(private));
        result
    };
    let import = |data: &Value| live.said(&["api", "import", "--json"], &data.to_string(), &[]);
    let original = export(1, false);
    assert_eq!(original["ok"], true, "{}", original["error"]);
    let request = &original["data"]["collections"][0]["requests"][0];
    assert_eq!(request["headers"][1]["reference"], "Bearer {{token}}");
    assert_eq!(request["url"], "{{host}}/{{path1}}");
    assert!(!original.to_string().contains("/ships"));
    assert_eq!(request["body"], "{{body}}");
    assert_eq!(
        export(1, true)["data"]["collections"][0]["requests"][0]["url"],
        "{{host}}/ships"
    );
    let west = live.cwd.join("west");
    let east = live.cwd.join("east");
    let name = "fleet.mesa-api.json";
    for folder in [&west, &east] {
        fs::create_dir(folder).unwrap();
        live.git(folder, &["init", "-q", "-b", "main"]);
    }
    let mut options = json!({"workspace":"west","revision":1,"author":"Bea","collections":["fleet"],
        "destination":{"repository":west,"file":name}});
    let write = |options: &Value| live.said(&["api", "share", "--json"], &options.to_string(), &[]);
    assert_eq!(write(&options)["error"]["code"], "conflict");
    assert!(!west.join(name).exists());
    options["reviewed"] = original["data"].clone();
    assert_eq!(write(&options), original);
    let bytes = fs::read_to_string(west.join(name)).unwrap();
    assert!(!bytes.contains(private));
    fs::copy(west.join(name), east.join(name)).unwrap();
    live.git(&east, &["add", name]);
    live.git(&east, &["commit", "-qm", "Reviewed handoff"]);
    let read = |input: &Value| {
        let result = live.said(&["api", "handoff", "--json"], &input.to_string(), &[]);
        assert!(!result.to_string().contains(private));
        result
    };
    let mut source = json!({"repository":east,"file":name});
    let before = read(&source);
    assert_eq!(
        before["data"]["draft"]["handoff"]["revision"], 1,
        "{before}"
    );
    source["snapshot"] = before["data"]["snapshot"].clone();
    let mut edited = original["data"].clone();
    edited["collections"][0]["requests"][0]["method"] = json!("PATCH");
    fs::write(east.join(name), edited.to_string()).unwrap();
    assert_eq!(read(&source)["error"]["code"], "conflict");
    source["snapshot"] = Value::Null;
    assert_eq!(
        read(&source)["data"]["draft"]["collections"][0]["requests"][0]["method"],
        "PATCH"
    );
    source["target"] = json!("main");
    let prior = read(&source);
    assert_eq!(prior["data"]["target"].as_str().unwrap().len(), 40);
    assert_eq!(
        prior["data"]["draft"]["collections"][0]["requests"][0]["method"],
        "GET"
    );
    assert_eq!(
        fs::read_to_string(east.join(name)).unwrap(),
        edited.to_string()
    );
    fs::remove_file(east.join(name)).unwrap();
    options["destination"]["repository"] = json!(east);
    assert_eq!(write(&options)["error"]["code"], "conflict");
    assert!(!east.join(name).exists());
    options["destination"]["repository"] = json!(west);
    fs::write(west.join(name), "unknown extension").unwrap();
    assert_eq!(write(&options)["error"]["code"], "conflict");
    assert_eq!(
        fs::read_to_string(west.join(name)).unwrap(),
        "unknown extension"
    );
    let draft = import(&original["data"]);
    assert_eq!(draft["data"]["handoff"]["author"], "Bea");
    assert_eq!(draft["data"]["handoff"]["revision"], 1);
    assert_eq!(draft["data"]["environments"], json!([]));
    let collection = &draft["data"]["collections"][0];
    assert_eq!(collection["variables"][0]["value"], "");
    assert_eq!(collection["requests"][0]["headers"][1]["enabled"], false);
    assert!(collection.get("source").is_none());
    let mut unsafe_file = original["data"].clone();
    unsafe_file["collections"][0]["requests"][0]["headers"][1]["reference"] = json!(private);
    let refused = import(&unsafe_file);
    assert_eq!(refused["error"]["code"], "usage");
    assert!(!refused.to_string().contains(private));
    unsafe_file["mesaWorkspace"] = json!(99);
    assert_eq!(import(&unsafe_file)["ok"], false);
    library["revision"] = json!(1);
    let mut other = library.clone();
    other["workspaces"][0]["collections"] = json!([]);
    let save = |data: &Value| live.said(&["api", "save", "--json"], &data.to_string(), &[]);
    assert_eq!(save(&other)["data"]["revision"], 2);
    assert_eq!(save(&library)["error"]["code"], "conflict");
    assert_eq!(
        export(1, false)["error"]["details"],
        json!({"expected":1,"actual":2})
    );
    let recovery = import(&original);
    assert_eq!(recovery["ok"], true);
    let restored = &prior["data"]["draft"]["collections"][0];
    assert_ne!(restored["id"], collection["id"]);
    assert_ne!(
        restored["requests"][0]["id"],
        collection["requests"][0]["id"]
    );
    let mut latest = live.said(&["api", "list", "--json"], "", &[])["data"].clone();
    assert_eq!(latest["workspaces"][0]["collections"], json!([]));
    latest["workspaces"][0]["collections"] = json!([restored]);
    let saved = save(&latest);
    assert_eq!(saved["data"]["revision"], 3);
    assert_eq!(
        saved["data"]["workspaces"][0]["collections"][0]["name"],
        "Fleet"
    );
    assert_eq!(
        saved["data"]["workspaces"][0]["environments"][0]["variables"][0]["value"],
        private
    );
}
