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
