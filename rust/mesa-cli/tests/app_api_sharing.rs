//! One local export, two independent edits, and recovery from the earlier handoff.
use crate::common::Live;
use serde_json::{Value, json};

#[test]
fn api_workspace_sharing() {
    let live = Live::new();
    let private = "fixture-only-value";
    let pair = json!({"key":"region","value":private,"enabled":true,"description":private});
    let mut library = json!({"revision":0,"workspaces":[{
        "id":"west","name":"Harbor","environments":[{"id":"dev","name":private,"variables":[pair]}],
        "collections":[{"id":"fleet","name":"Fleet","variables":[pair],"description":private,
            "source":{"project":private,"session":private,"file":"local.json"},
            "requests":[{"id":"list","name":"List ships","folder":private,"method":"GET",
                "url":format!("{{{{host}}}}/ships?region={private}"),"description":private,"body":private,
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
    assert_eq!(request["body"], "{{body}}");
    assert_eq!(
        export(1, true)["data"]["collections"][0]["requests"][0]["url"],
        "{{host}}/ships"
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
    let restored = &recovery["data"]["collections"][0];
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
