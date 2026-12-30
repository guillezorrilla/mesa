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
            "requests":[{"id":"list","name":"POST /ships","folder":private,"method":"GET",
                "url":format!("{{{{host}}}}/ships?page={private}&limit=10"),"description":private,"body":private,
                "params":[{"part":format!("page={private}"),"description":private,"enabled":true},
                    {"part":"limit=10","description":"","enabled":true}],
                "bodyDraft":{"mode":"raw","format":"Text","raw":private},
                "headers":[pair,{"key":"Authorization","value":"Bearer {{token}}","enabled":true,"description":private}],
                "settings":{"timeoutMs":30000,"followRedirects":false,"maxRedirects":10,
                    "verifyTls":true,"httpVersion":"Auto"}
            }]
        }]
    }]});
    // The parameter editor may hold active query rows before the URL is recomposed.
    let requests = library["workspaces"][0]["collections"][0]["requests"]
        .as_array_mut()
        .unwrap();
    let mut by_query = requests[0].clone();
    by_query["id"] = json!("by-query");
    by_query["name"] = json!("Find");
    by_query["url"] = json!(format!("//{private}.invalid/ships#{private}"));
    by_query["params"] =
        json!([{"part":"access%5Ftoken={{access}}","enabled":true,"description":private}]);
    by_query["headers"] = json!([]);
    requests.push(by_query);
    for (index, scheme) in ["https:/", "HTTP:////"].iter().enumerate() {
        let mut unusual = requests[0].clone();
        unusual["id"] = json!(format!("unusual-{index}"));
        unusual["url"] = json!(format!("{scheme}{private}.invalid/ships"));
        unusual["name"] = unusual["url"].clone();
        unusual["params"] = json!([]);
        requests.push(unusual);
    }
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
    assert_eq!(request["needs_auth"], true);
    assert_eq!(request["headers"][1]["reference"], "Bearer {{token}}");
    let filters = "{{queryName1}}={{queryValue1}}&{{queryName2}}={{queryValue2}}";
    assert_eq!(
        request["url"],
        format!("{{{{host}}}}/{{{{path1}}}}?{filters}")
    );
    assert!(!original.to_string().contains("limit=10"));
    assert!(!original.to_string().contains("/ships"));
    assert_eq!(request["body"], "{{body}}");
    let by_query = &original["data"]["collections"][0]["requests"][1];
    assert_eq!(
        by_query["url"],
        "{{baseUrl}}/{{path1}}?{{queryName1}}={{queryValue1}}"
    );
    assert_eq!(by_query["needs_auth"], true);
    assert!(!original.to_string().contains("{{access}}"));
    let literal = export(1, true);
    let routes = &literal["data"]["collections"][0]["requests"];
    assert_eq!(routes[0]["url"], format!("{{{{host}}}}/ships?{filters}"));
    for index in 1..=3 {
        assert_eq!(
            routes[index]["url"].as_str().unwrap().split('?').next(),
            Some("{{baseUrl}}/ships")
        );
    }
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
    for (index, expected) in original["data"]["collections"][0]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let restored = &collection["requests"][index];
        assert_eq!(restored["auth"], "blocked");
        assert_eq!(restored["url"], expected["url"]);
        assert_eq!(restored["body"], expected["body"]);
    }
    assert!(!draft.to_string().contains(private));
    let mut legacy = original["data"].clone();
    legacy["collections"][0]["requests"][0]
        .as_object_mut()
        .unwrap()
        .remove("needs_auth");
    legacy["collections"][0]["requests"][0]["url"] = json!("{{host}}/ships?{{query}}");
    let old = import(&legacy);
    let restored = &old["data"]["collections"][0]["requests"][0];
    assert_eq!(restored["auth"], "blocked");
    assert_eq!(
        restored["url"],
        "{{host}}/ships?{{queryName1}}={{queryValue1}}"
    );
    legacy["collections"][0]["requests"][0]["url"] = json!("{{host}}/ships?page=2&limit=10");
    assert_eq!(import(&legacy)["error"]["code"], "usage");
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

    // A selected protocol client must not become an ordinary HTTP template, even when
    // other requests in the same collection are HTTP. Unselected clients do not interfere.
    let mut mixed = saved["data"].clone();
    let mut socket = restored["requests"][0].clone();
    socket["id"] = json!("stream");
    socket["client"] = json!({"kind":"WebSocket","expected":private});
    socket["url"] = json!("wss://example.invalid/stream");
    let mut http = restored["requests"][0].clone();
    http["id"] = json!("http");
    mixed["workspaces"][0]["collections"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "id":"mixed","name":"Mixed","description":"","variables":[],"requests":[http,socket]
        }));
    assert_eq!(save(&mixed)["data"]["revision"], 4);
    let rejected = export(4, false);
    assert_eq!(rejected["error"]["code"], "usage");
    assert!(
        rejected["error"]["message"]
            .as_str()
            .unwrap()
            .contains("HTTP requests only")
    );
    let mut selection =
        json!({"workspace":"west","revision":4,"author":"Bea","collections":[restored["id"]]});
    let preview = write(&selection);
    assert_eq!(preview["ok"], true);
    assert!(!preview.to_string().contains(private));
    assert_eq!(preview["data"]["collections"].as_array().unwrap().len(), 1);
    for index in 0..2 {
        let again = &preview["data"]["collections"][0]["requests"][index];
        assert_eq!(again["needs_auth"], true);
        assert_eq!(again["url"], restored["requests"][index]["url"]);
    }
    let blocked = "mixed.mesa-api.json";
    selection["collections"] = json!(["mixed"]);
    selection["reviewed"] = preview["data"].clone();
    selection["destination"] = json!({"repository":west,"file":blocked});
    assert_eq!(write(&selection)["error"]["code"], "usage");
    assert!(!west.join(blocked).exists());

    // A handoff cannot drop an imported hook and turn a guarded request into a plain send.
    mixed["revision"] = json!(4);
    let requests = &mut mixed["workspaces"][0]["collections"][1]["requests"];
    requests.as_array_mut().unwrap().truncate(1);
    requests[0]["runnerHooks"] = json!({"waitMs":100});
    assert_eq!(save(&mixed)["data"]["revision"], 5);
    assert!(
        export(5, false)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("runner hooks")
    );

    // Only an explicitly selected, source-free capture may cross the boundary.
    mixed["revision"] = json!(5);
    let output = json!({"source":"data.id","name":"shipId"});
    mixed["workspaces"][0]["collections"][1]["requests"][0]["runnerHooks"] =
        json!({"output":output});
    assert_eq!(save(&mixed)["data"]["revision"], 6);
    assert_eq!(export(6, false)["error"]["code"], "usage");
    let approved = json!({"workspace":"west","revision":6,"author":"Bea","collections":["mixed"]});
    let mut package = write(&approved)["data"].clone();
    assert_eq!(
        package["collections"][0]["requests"][0]["lodashGet"],
        output
    );
    assert!(!package.to_string().contains(private));
    let copy = import(&package);
    assert_eq!(
        copy["data"]["collections"][0]["requests"][0]["runnerHooks"]["output"],
        output
    );
    package["collections"][0]["requests"][0]["lodashGet"]["source"] = json!("data.password");
    assert_eq!(import(&package)["error"]["code"], "usage");
    package["collections"][0]["requests"][0]["lodashGet"] =
        json!({"source":"data.id","name":"shipId","code":private});
    let rejected = import(&package);
    assert_eq!(rejected["error"]["code"], "usage");
    assert!(!rejected.to_string().contains(private));

    // Restoring without the status gate would allow captures from failed responses.
    mixed["revision"] = json!(6);
    mixed["workspaces"][0]["collections"][1]["requests"][0]["checks"] =
        json!([{"kind":"status","value":200}]);
    assert_eq!(save(&mixed)["data"]["revision"], 7);
    let mut gated = approved;
    gated["revision"] = json!(7);
    let rejected = write(&gated);
    assert_eq!(rejected["error"]["code"], "usage");
    assert!(
        rejected["error"]["message"]
            .as_str()
            .unwrap()
            .contains("checks")
    );
}

/// Two profiles edit the same handoff. The west copy accepts one side at a time, then rolls back.
#[test]
fn api_workspace_sharing_reconciles_two_checkouts() {
    let (west, east) = (Live::new(), Live::new());
    let private = "fixture-only-value";
    let request = |id: &str, name: &str, method: &str, url: String| {
        json!({"id":id,"name":name,"folder":"","description":"","method":method,"url":url,
            "headers":[],"body":"","settings":{"timeoutMs":30000,"followRedirects":false,
                "maxRedirects":10,"verifyTls":true,"httpVersion":"Auto"}})
    };
    let save = |live: &Live, data: &Value| {
        let saved = live.said(&["api", "save", "--json"], &data.to_string(), &[]);
        assert_eq!(saved["ok"], true, "{saved}");
        saved["data"].clone()
    };
    let host = format!("https://{private}.invalid");
    let mut list = request("list", "List", "GET", format!("{host}/ships/42?page=7"));
    list["headers"] = json!([
        {"key":"Authorization","value":"Bearer {{token}}","enabled":true,"description":""},
        {"key":"X-Region","value":"{{region}}","enabled":true,"description":""}
    ]);
    let collection = |id: &str, requests: Value| {
        json!({"id":id,"name":"Fleet","description":"","requests":requests,
            "variables":[{"key":"region","value":private,"enabled":true,"description":""}]})
    };
    let library = |id: &str, collection: Value| {
        json!({"revision":0,"workspaces":[{"id":id,"name":"Harbor","environments":[],
            "collections":[collection]}]})
    };
    let start = json!([
        list,
        request("find", "Find", "GET", format!("{host}/ships")),
        request("drop", "Drop", "DELETE", format!("{host}/ships")),
    ]);
    let mut ours = save(&west, &library("west", collection("fleet", start)));

    // Commit the starting point, then let the east checkout edit its own copy.
    let checkout = east.cwd.join("east");
    fs::create_dir(&checkout).unwrap();
    east.git(&checkout, &["init", "-q", "-b", "main"]);
    let file = "fleet.mesa-api.json";
    let share = json!({"workspace":"west","revision":1,"author":"Bea","includePaths":true,
        "collections":["fleet"]});
    let base = west.said(&["api", "share", "--json"], &share.to_string(), &[])["data"].clone();
    fs::write(checkout.join(file), base.to_string()).unwrap();
    east.git(&checkout, &["add", file]);
    east.git(&checkout, &["commit", "-qm", "Start"]);
    let draft = east.said(&["api", "import", "--json"], &base.to_string(), &[]);
    let mut copy = draft["data"]["collections"][0].clone();
    copy["requests"][0]["method"] = json!("POST");
    // A disabled header is never shared. Turn the restored ones on before sending the copy back.
    for header in copy["requests"][0]["headers"].as_array_mut().unwrap() {
        header["enabled"] = json!(true);
    }
    copy["requests"][1]["method"] = json!("PUT");
    copy["requests"].as_array_mut().unwrap().remove(2);
    let added = request("new", "Dock", "POST", "{{baseUrl}}/docks".into());
    copy["requests"].as_array_mut().unwrap().push(added);
    let id = copy["id"].clone();
    save(&east, &library("east", copy));
    let share = json!({"workspace":"east","revision":1,"author":"Ola","includePaths":true,
        "collections":[id]});
    let next = east.said(&["api", "share", "--json"], &share.to_string(), &[])["data"].clone();
    fs::write(checkout.join(file), next.to_string()).unwrap();

    // Meanwhile the west copy changes one of the same requests and adds its own.
    let requests = &mut ours["workspaces"][0]["collections"][0]["requests"];
    requests[1]["method"] = json!("PATCH");
    let own = request("own", "Local only", "GET", format!("{host}/own"));
    requests.as_array_mut().unwrap().push(own);
    let ours = save(&west, &ours);
    let local = &ours["workspaces"][0]["collections"][0];

    let handoff = |input: Value| west.said(&["api", "handoff", "--json"], &input.to_string(), &[]);
    let source = json!({"repository":checkout,"file":file,"base":"HEAD"});
    let review = handoff(source.clone());
    assert!(!review.to_string().contains(private));
    let review = &review["data"];
    assert_eq!(review["base"]["target"].as_str().unwrap().len(), 40);
    let incoming = &review["draft"]["collections"][0];
    let reconcile = |local: &Value, accept: Value| {
        handoff(json!({"reconcile":{"local":local,"incoming":incoming,
            "base":review["base"]["collections"],"accept":accept}}))
    };
    let result = reconcile(local, json!([]));
    assert_eq!(result["data"]["collection"], *local, "{result}");
    let changes = result["data"]["changes"].as_array().unwrap();
    assert!(!json!(changes).to_string().contains(private));
    let found: Vec<_> = changes
        .iter()
        .map(|c| json!([c["name"], c["kind"], c["side"], c["acceptable"]]))
        .collect();
    assert_eq!(
        json!(found),
        json!([
            ["List", "edited", "incoming", true],
            ["Find", "edited", "both", true],
            ["Dock", "added", "incoming", true],
            ["Drop", "removed", "incoming", true],
            ["Local only", "removed", "local", false]
        ])
    );
    assert_eq!(changes[0]["fields"], json!(["method"]));
    let ids: Vec<_> = changes.iter().map(|c| c["id"].clone()).collect();
    let refused = reconcile(local, json!([ids[4]]));
    assert_eq!(refused["error"]["code"], "conflict");

    // Accept everything except the conflict. Private values and local work stay in place.
    let accepted = reconcile(local, json!([ids[0], ids[2], ids[3]]));
    let merged = &accepted["data"]["collection"];
    let mut expected = local.clone();
    let requests = expected["requests"].as_array_mut().unwrap();
    requests[0]["method"] = json!("POST");
    requests.remove(2);
    requests.push(incoming["requests"][2].clone());
    assert_eq!(merged, &expected);

    // A path edit keeps the private host, and each segment the handoff leaves in place.
    let mut moved = incoming.clone();
    moved["requests"][0]["url"] =
        json!("{{baseUrl}}/fleet/{{path2}}?{{queryName1}}={{queryValue1}}");
    let input = json!({"local":local,"incoming":moved,"accept":[ids[0]]});
    let result = handoff(json!({"reconcile":input}));
    let changed = &result["data"]["collection"]["requests"][0];
    assert_eq!(changed["url"], format!("{host}/fleet/42?page=7"));
    assert_eq!(changed["headers"], local["requests"][0]["headers"]);

    // A supplied base must identify one collection. Only omitting it permits a two-way merge.
    for base in [json!([]), json!([incoming, incoming])] {
        let rejected =
            handoff(json!({"reconcile":{"local":local,"incoming":incoming,"base":base}}));
        assert_eq!(rejected["error"]["code"], "conflict", "{rejected}");
    }
    // Accept all excludes requests and variables deleted only on this checkout.
    let mut deleted = local.clone();
    deleted["requests"].as_array_mut().unwrap().remove(0);
    deleted["variables"] = json!([]);
    let unchanged = |accept: Value| {
        handoff(json!({"reconcile":{
            "local":deleted,"incoming":incoming,"base":[incoming],"accept":accept
        }}))
    };
    let result = unchanged(json!([]));
    let changes = result["data"]["changes"].as_array().unwrap();
    for name in ["region", "List"] {
        let kept = changes.iter().find(|c| c["name"] == name).unwrap();
        assert_eq!(kept["side"], "local");
        assert_eq!(kept["acceptable"], false);
        assert_eq!(unchanged(json!([kept["id"]]))["error"]["code"], "conflict");
    }

    // Save the merge, refuse a stale library, then restore the previous revision.
    let mut latest = ours.clone();
    latest["workspaces"][0]["collections"][0] = merged.clone();
    let mut latest = save(&west, &latest);
    let stale = west.said(&["api", "save", "--json"], &ours.to_string(), &[]);
    assert_eq!(stale["error"]["code"], "conflict");
    latest["workspaces"][0]["collections"][0] = local.clone();
    let restored = save(&west, &latest);
    assert_eq!(restored["workspaces"], ours["workspaces"]);

    // A new edit in the source checkout invalidates the review.
    let mut source = source;
    source["snapshot"] = review["snapshot"].clone();
    assert_eq!(handoff(source.clone())["ok"], true);
    fs::write(checkout.join(file), base.to_string()).unwrap();
    assert_eq!(handoff(source)["error"]["code"], "conflict");
}

#[test]
fn api_workspace_sharing_keeps_local_credentials_and_separates_change_ids() {
    let live = Live::new();
    let row = json!({"id":"variable:region","name":"List","folder":"","description":"","method":"GET",
        "url":"{{production}}/ships","headers":[],"body":"","settings":{
            "timeoutMs":30000,"followRedirects":false,"maxRedirects":10,"verifyTls":true,"httpVersion":"Auto"}});
    let mut local = json!({"id":"fleet","name":"Fleet","description":"","requests":[row],
        "variables":[{"key":"region","value":"west","enabled":true,"description":""}]});
    let mut incoming = local.clone();
    incoming["variables"] = json!([]);
    incoming["requests"][0]["url"] = json!("{{staging}}/ships");
    let merge = |local: &Value, incoming: &Value, accept: Value| {
        let input = json!({"reconcile":{"local":local,"incoming":incoming,"accept":accept}});
        let result = live.said(&["api", "handoff", "--json"], &input.to_string(), &[]);
        assert_eq!(result["ok"], true, "{result}");
        result["data"].clone()
    };
    // Origin alone is not a path edit. Accepting a variable never removes its namesake request.
    let result = merge(&local, &incoming, json!(["variable:region"]));
    assert_eq!(result["changes"].as_array().unwrap().len(), 1);
    assert_eq!(result["collection"]["variables"], json!([]));
    assert_eq!(result["collection"]["requests"], json!([row]));

    incoming["requests"][0]["url"] = json!(
        "{{staging}}/fleet/ships?{{queryName1}}={{queryValue1}}&{{queryName2}}={{queryValue2}}"
    );
    for in_editor in [false, true] {
        if in_editor {
            local["requests"][0]["url"] = json!("{{production}}/ships");
            local["requests"][0]["params"] =
                json!([{"part":"api_key={{token}}","enabled":true,"description":""}]);
        } else {
            local["requests"][0]["url"] = json!("{{production}}/ships?api_key={{token}}");
        }
        let preview = merge(&local, &incoming, json!([]));
        let edit = &preview["changes"][0];
        assert_eq!(edit["fields"], json!(["path"]));
        let merged = merge(&local, &incoming, json!([edit["id"]]));
        let mut expected = local.clone();
        expected["requests"][0]["url"] = json!(
            local["requests"][0]["url"]
                .as_str()
                .unwrap()
                .replace("/ships", "/fleet/ships")
        );
        assert_eq!(merged["collection"], expected);
    }
}

#[test]
fn api_workspace_sharing_shows_both_sides_of_a_masked_conflict() {
    let live = Live::new();
    let private = "fixture-only-value";
    let header =
        |key: &str, value: &str| json!({"key":key,"value":value,"enabled":true,"description":""});
    let collection = |url: String, headers: Value, body: &str| {
        json!({"id":"fleet","name":"Fleet","description":"","variables":[],"requests":[{
            "id":"list","name":"List","folder":"","description":"","method":"GET","url":url,
            "headers":headers,"body":body,"settings":{"timeoutMs":30000,"followRedirects":false,
                "maxRedirects":10,"verifyTls":true,"httpVersion":"Auto"}}]})
    };
    let review = |local: &Value, incoming: &Value, base: Option<&Value>| {
        let mut input = json!({"local":local,"incoming":incoming});
        if let Some(base) = base {
            input["base"] = json!([base]);
        }
        let input = json!({"reconcile":input}).to_string();
        let result = live.said(&["api", "handoff", "--json"], &input, &[]);
        assert_eq!(result["ok"], true, "{result}");
        let changes = result["data"]["changes"].clone();
        assert!(!changes.to_string().contains(private));
        assert_eq!(changes.as_array().unwrap().len(), 1, "{changes}");
        changes[0].clone()
    };

    // The base masks its path, so an edit made here is not visible in it.
    let base = collection("{{baseUrl}}/{{path1}}".into(), json!([]), "");
    let shown = collection("{{baseUrl}}/ships".into(), json!([]), "");
    let edited = collection(format!("https://{private}.invalid/boats"), json!([]), "");
    let change = review(&edited, &shown, Some(&base));
    assert_eq!(change["fields"], json!(["path"]));
    assert_eq!(change["side"], "both");
    // An untouched restored copy still holds the mask.
    assert_eq!(review(&base, &shown, Some(&base))["side"], "incoming");

    let encoded = collection(
        format!("https://host.invalid/{private}%20dock"),
        json!([]),
        "",
    );
    let change = review(&encoded, &shown, Some(&base));
    assert_eq!(change["side"], "both");
    assert_eq!(change["local"], "GET {{baseUrl}}/{{path1}}");
    let longer = collection("{{baseUrl}}/ships/{{path2}}".into(), json!([]), "");
    let saved = collection("https://host.invalid/ships/boats".into(), json!([]), "");
    assert_eq!(review(&saved, &shown, Some(&longer))["side"], "both");
    assert_eq!(review(&longer, &shown, Some(&longer))["side"], "incoming");

    let local = collection(
        format!("https://{private}.invalid/ships"),
        json!([header("X-Region", "{{west}}")]),
        "",
    );
    let incoming = collection(
        "{{baseUrl}}/ships".into(),
        json!([header("X-Region", "{{east}}")]),
        "{{payload}}",
    );
    let change = review(&local, &incoming, None);
    assert_eq!(change["fields"], json!(["headers", "body"]));
    assert_eq!(
        change["local"],
        "GET {{baseUrl}}/ships\nX-Region: {{west}}\nNo body"
    );
    assert_eq!(
        change["incoming"],
        "GET {{baseUrl}}/ships\nX-Region: {{east}}\nBody {{payload}}"
    );
}

#[test]
fn api_workspace_sharing_repeated_additions_need_individual_acceptance() {
    let live = Live::new();
    let request = |id: &str| {
        json!({
            "id":id,"name":"List","folder":"","description":"","method":"GET",
            "url":format!("{{{{baseUrl}}}}/{id}"),"headers":[],"body":"",
            "settings":{"timeoutMs":30000,"followRedirects":false,"maxRedirects":10,
                        "verifyTls":true,"httpVersion":"Auto"}
        })
    };
    let local = json!({"id":"fleet","name":"Fleet","description":"","variables":[],"requests":[]});
    let mut incoming = local.clone();
    incoming["requests"] = json!([request("ships"), request("boats")]);
    let input =
        json!({"reconcile":{"local":local,"incoming":incoming,"accept":["incoming:boats"]}});
    let result = live.said(&["api", "handoff", "--json"], &input.to_string(), &[]);
    assert_eq!(result["ok"], true, "{result}");
    let data = &result["data"];
    let changes = data["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert!(changes.iter().all(|change| change["kind"] == "ambiguous"));
    assert_eq!(data["collection"]["requests"], json!([request("boats")]));
}

/// A restored copy leaves its headers disabled, so sharing it back omits them all.
#[test]
fn api_workspace_sharing_missing_headers_need_their_own_acceptance() {
    let live = Live::new();
    let private = "fixture-only-value";
    let header =
        |key: &str, value: &str| json!({"key":key,"value":value,"enabled":true,"description":""});
    let collection = |method: &str, headers: Value| {
        json!({"id":"fleet","name":"Fleet","description":"","variables":[],"requests":[{
            "id":"list","name":"List","folder":"","description":"","method":method,
            "url":"{{baseUrl}}/ships","headers":headers,"body":"","settings":{"timeoutMs":30000,
                "followRedirects":false,"maxRedirects":10,"verifyTls":true,"httpVersion":"Auto"}}]})
    };
    let token = header("Authorization", "Bearer {{token}}");
    let local = collection(
        "GET",
        json!([
            token,
            header("X-Region", "{{region}}"),
            header("X-Shop", private)
        ]),
    );
    let base = collection(
        "GET",
        json!([
            token,
            header("X-Region", "{{region}}"),
            header("X-Shop", "")
        ]),
    );
    let merge = |incoming: &Value, accept: Value| {
        let input =
            json!({"reconcile":{"local":local,"incoming":incoming,"base":[base],"accept":accept}});
        let result = live.said(&["api", "handoff", "--json"], &input.to_string(), &[]);
        assert_eq!(result["ok"], true, "{result}");
        assert!(!result["data"]["changes"].to_string().contains(private));
        result["data"].clone()
    };
    let incoming = collection("POST", json!([]));
    let changes = merge(&incoming, json!([]))["changes"].clone();
    assert_eq!(changes.as_array().unwrap().len(), 2, "{changes}");
    assert_eq!(changes[0]["fields"], json!(["method"]));
    assert_eq!(changes[1]["subject"], "headers");
    assert_eq!(changes[1]["kind"], "removed");
    assert_eq!(changes[1]["side"], "incoming");
    assert_eq!(
        changes[1]["local"],
        "GET {{baseUrl}}/ships\nX-Region: {{region}}\nX-Shop (value not shown)"
    );

    // Accepting the edit keeps every header. Only the second change removes them.
    let edited = merge(&incoming, json!([changes[0]["id"]]));
    let request = &edited["collection"]["requests"][0];
    assert_eq!(request["method"], "POST");
    assert_eq!(request["headers"], local["requests"][0]["headers"]);
    let removed = merge(&incoming, json!([changes[1]["id"]]));
    let request = &removed["collection"]["requests"][0];
    assert_eq!(request["method"], "GET");
    assert_eq!(request["headers"], json!([token]));

    // A new reference under the same name is an edit, and leaves the missing header alone.
    let incoming = collection("GET", json!([header("X-Region", "{{east}}")]));
    let changes = merge(&incoming, json!([]))["changes"].clone();
    assert_eq!(changes[0]["fields"], json!(["headers"]));
    assert_eq!(changes[1]["fields"], json!(["removedHeaders"]));
    let edited = merge(&incoming, json!([changes[0]["id"]]));
    let headers = &edited["collection"]["requests"][0]["headers"];
    assert_eq!(headers[1], local["requests"][0]["headers"][2]);
    assert_eq!(headers[2]["value"], "{{east}}");
}

/// A header can change category between the sides, and its name can repeat.
#[test]
fn api_workspace_sharing_headers_keep_conflicts_and_repeats() {
    let live = Live::new();
    let collection = |headers: &[(&str, &str)]| {
        let headers: Vec<_> = headers
            .iter()
            .map(|(key, value)| json!({"key":key,"value":value,"enabled":true,"description":""}))
            .collect();
        json!({"id":"fleet","name":"Fleet","description":"","variables":[],"requests":[{
            "id":"list","name":"List","folder":"","description":"","method":"GET",
            "url":"{{baseUrl}}/ships","headers":headers,"body":"","settings":{"timeoutMs":30000,
                "followRedirects":false,"maxRedirects":10,"verifyTls":true,"httpVersion":"Auto"}}]})
    };
    let merge = |local: &Value, incoming: &Value, base: &Value, accept: Value| {
        let input =
            json!({"reconcile":{"local":local,"incoming":incoming,"base":[base],"accept":accept}});
        let result = live.said(&["api", "handoff", "--json"], &input.to_string(), &[]);
        assert_eq!(result["ok"], true, "{result}");
        result["data"].clone()
    };
    let none = collection(&[]);
    let west = collection(&[("X-Region", "{{west}}")]);
    let east = collection(&[("x-region", "{{east}}")]);
    let north = collection(&[("X-Region", "{{north}}")]);
    for (local, incoming, base, subject) in [
        // Both sides add the name, one edits what the other removes, then the reverse.
        (&west, &east, &none, "request"),
        (&east, &none, &west, "headers"),
        (&none, &east, &west, "request"),
        (&east, &north, &west, "request"),
    ] {
        let changes = merge(local, incoming, base, json!([]))["changes"].clone();
        assert_eq!(changes.as_array().unwrap().len(), 1, "{changes}");
        assert_eq!(changes[0]["subject"], subject, "{changes}");
        assert_eq!(changes[0]["side"], "both", "{changes}");
    }
    // An edit to one name does not conflict with a removal of another.
    let two = collection(&[("X-Region", "{{west}}"), ("X-Shop", "{{shop}}")]);
    let changes = merge(&two, &east, &two, json!([]))["changes"].clone();
    assert_eq!(changes[0]["fields"], json!(["headers"]));
    assert_eq!(changes[0]["side"], "incoming");
    assert_eq!(changes[1]["subject"], "headers");
    assert_eq!(changes[1]["side"], "incoming");

    // Omitting one of two rows is a removal. It never rides along with an ordinary edit.
    let both = collection(&[("X-Region", "{{west}}"), ("X-Region", "{{east}}")]);
    let changes = merge(&both, &west, &both, json!([]))["changes"].clone();
    assert_eq!(changes.as_array().unwrap().len(), 1, "{changes}");
    assert_eq!(changes[0]["subject"], "headers");
    assert_eq!(
        changes[0]["local"],
        "GET {{baseUrl}}/ships\nX-Region: {{east}}"
    );
    // One new row replaces one saved row. The other stays until its removal is accepted.
    let changes = merge(&both, &north, &both, json!([]))["changes"].clone();
    assert_eq!(changes.as_array().unwrap().len(), 2, "{changes}");
    let values = |accept: Value| {
        let merged = merge(&both, &north, &both, accept);
        let headers = merged["collection"]["requests"][0]["headers"].clone();
        let rows = headers.as_array().unwrap();
        json!(rows.iter().map(|h| &h["value"]).collect::<Vec<_>>())
    };
    let (edit, removal) = (&changes[0]["id"], &changes[1]["id"]);
    assert_eq!(values(json!([edit])), json!(["{{east}}", "{{north}}"]));
    assert_eq!(values(json!([removal])), json!(["{{west}}"]));
    assert_eq!(values(json!([edit, removal])), json!(["{{north}}"]));
}
