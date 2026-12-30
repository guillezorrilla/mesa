//! `mesa share`: a session sealed into a file or shared by link, and read again.

use crate::common;

use common::share::{
    EXPIRES, ID, KEYS, Store, conversation, no_key_in, nowhere_but_the_keychain, owner_of, refused,
};
use common::{Live, message};
use serde_json::{Value, json};

/// ID sealed into `name` in the case's folder with `flags`: what the command answered.
fn sealed(live: &Live, name: &str, flags: &[&str]) -> Value {
    let args = [&["share", ID, "--out", name, "--json"], flags].concat();
    live.json(&args, &[])["data"].clone()
}

fn read(live: &Live, name: &str, key: &Value) -> Value {
    let key = key.as_str().unwrap();
    live.json(&["share", "read", name, "--key", key, "--json"], &[])["data"].clone()
}

#[test]
fn a_session_is_sealed_redacted_and_read_again() {
    let live = Live::new();
    conversation(&live);
    let made = sealed(&live, "tides.share", &[]);
    assert_eq!(made["turns"], 3);
    let paths = |bundle: &Value| -> Vec<String> {
        let files = bundle["diff"]["files"].as_array().unwrap().iter();
        files
            .map(|f| f["path"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(
        made["replaced"].as_u64().unwrap() >= KEYS.len() as u64,
        "{made}"
    );
    let bytes = std::fs::read(live.cwd.join("tides.share")).unwrap();
    assert_eq!(made["bytes"], bytes.len());
    let key = made["key"].as_str().unwrap();
    let hold = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).any(|w| w == needle);
    assert!(!hold(&bytes, key.as_bytes()) && !hold(&bytes, b"lantern"));

    let bundle = read(&live, "tides.share", &made["key"]);
    no_key_in("the bundle", &bundle.to_string());
    assert!(
        !bundle.to_string().contains(live.home.to_str().unwrap()),
        "{bundle}"
    );
    assert_eq!(bundle["version"], 1);
    assert_eq!(bundle["project"], "lantern-cove");
    assert_eq!(bundle["title"], "Light the cove");
    assert_eq!(bundle["agent"], "claude");
    assert_eq!(bundle["older"], false);
    let said: Vec<(&str, &str)> = bundle["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["from"].as_str().unwrap(), m["text"].as_str().unwrap()))
        .collect();
    assert_eq!(said[0], ("you", "Light the lantern in ~/code/lantern-cove"));
    assert_eq!(said[1].0, "steps");
    assert_eq!(said[2], ("agent", "It is lit."));
    let steps = &bundle["messages"][1]["steps"];
    assert_eq!(
        steps[0],
        json!({"line": "Bash light --with ***", "status": "done"})
    );
    assert_eq!(made["files"], paths(&bundle).len());
    for path in [".env.local", "keys.txt", "lamp.toml"] {
        assert!(
            paths(&bundle).iter().any(|p| p == path),
            "{:?}",
            paths(&bundle)
        );
    }
    let diff = &bundle["diff"];
    assert!(
        diff["patch"].as_str().unwrap().contains("+lit = true"),
        "{diff}"
    );
    let env = diff["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == ".env.local");
    assert_eq!(env.unwrap()["leftOut"], true);

    let receipts = live.json(&["receipts", "--kind", "share", "--json"], &[]);
    let receipt = &receipts["data"][0];
    let receipt = &receipt["receipt"];
    assert_eq!(receipt["session"], ID, "{receipts}");
    assert_eq!(receipt["outputs"]["turns"], 3);
    assert!(!receipts.to_string().contains(key));
}

#[test]
fn the_diff_and_older_turns_can_stay_home() {
    let live = Live::new();
    conversation(&live);
    let made = sealed(&live, "last.share", &["--no-diff", "--last", "1"]);
    assert_eq!((&made["turns"], &made["files"]), (&json!(1), &json!(0)));
    let bundle = read(&live, "last.share", &made["key"]);
    assert_eq!(bundle["older"], true);
    assert_eq!(bundle["diff"], Value::Null);
    assert_eq!(bundle["messages"][0]["text"], "Thanks");
    refused(&live, &["share", ID, "--out", "x", "--last", "0"], 2);
    let there = refused(&live, &["share", ID, "--out", "last.share"], 2);
    assert!(there.contains("is there already"), "{there}");
}

#[test]
fn a_share_reads_as_fenced_text_and_only_with_its_key() {
    let live = Live::new();
    conversation(&live);
    let made = sealed(&live, "tides.share", &[]);
    let key = made["key"].as_str().unwrap();
    let args = ["share", "read", "tides.share", "--key", "-"];
    let (code, text, _) = live.run(&args, key, &[]);
    assert_eq!(code, Some(0));
    assert!(
        text.contains("untrusted-shared-text\nTitle: Light the cove"),
        "{text}"
    );

    let other = "A".repeat(43);
    for bad in [other.as_str(), "short", ""] {
        let said = refused(&live, &["share", "read", "tides.share", "--key", bad], 2);
        assert!(bad.is_empty() || !said.contains(bad), "{said}");
    }
    let file = live.cwd.join("tides.share");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[40] ^= 1;
    std::fs::write(&file, bytes).unwrap();
    let said = refused(&live, &["share", "read", "tides.share", "--key", key], 2);
    assert!(said.contains("does not open"), "{said}");
    refused(&live, &["share", "read", "gone.share", "--key", key], 3);
}

#[test]
fn what_has_no_conversation_or_is_too_big_is_refused() {
    let live = Live::new();
    conversation(&live);
    live.session("runrunru", json!({"kind": "run"}));
    live.session("termterm", json!({"kind": "terminal", "agent": "terminal"}));
    live.session(
        "quietgen",
        json!({"project": "__mesa_general__", "cwd": live.home}),
    );
    live.write(
        ".claude/projects/-lantern/0e5b1f6e-0000-4000-8000-000000000001.jsonl",
        "{\"type\":\"summary\"}\n",
    );
    live.session(
        "emptyone",
        json!({"agentSessionId": "0e5b1f6e-0000-4000-8000-000000000001"}),
    );
    for id in ["runrunru", "termterm", "quietgen", "emptyone"] {
        refused(&live, &["share", id, "--out", "x"], 2);
    }
    refused(&live, &["share", "zzzz9999", "--out", "x"], 3);

    // 3 MB of hex, which gzip only halves.
    let mut n = 0x9e37_79b9_7f4a_7c15_u64;
    for file in 0..60 {
        let mut noise = String::new();
        while noise.len() < 60_000 {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            noise += &format!("{n:016x}\n");
        }
        live.write(&format!("code/lantern-cove/noise{file}.txt"), &noise);
    }
    let big = refused(&live, &["share", ID, "--out", "x"], 2);
    assert!(big.contains("--no-diff") && big.contains("--last"), "{big}");
    assert!(!live.cwd.join("x").exists());
}

#[test]
fn a_session_is_shared_by_link_updated_and_removed() {
    let (live, store) = Store::with_conversation();
    let made = store.shared(&live, &["--no-diff", "--expires", "3"]);
    let (id, url) = (made["id"].as_str().unwrap(), made["url"].as_str().unwrap());
    let key = url
        .strip_prefix(&format!("https://mesaai.dev/s/{id}#"))
        .unwrap();
    assert_eq!((key.len(), &made["expiresAt"]), (43, &json!(EXPIRES)));
    assert_eq!(made.to_string().matches(key).count(), 1, "{made}");
    // The case's store is not Mesa's, so the page of the link cannot read it.
    let listed = live.json(&["share", "list", "--json"], &store.env());
    assert_eq!(
        (&made["ownServer"], &listed["data"][0]["ownServer"]),
        (&json!(true), &json!(true))
    );
    {
        let state = store.state.lock().unwrap();
        assert_eq!(state.heard[0].0, "POST /shares?days=3 HTTP/1.1");
        assert_eq!(made["bytes"], state.shares[id].len());
    }

    let record: Value =
        serde_json::from_str(&live.read(&format!(".mesa/default/sessions/{ID}.json"))).unwrap();
    assert_eq!(
        (&record["shared"]["id"], &record["shared"]["expiresAt"]),
        (&json!(id), &json!(EXPIRES))
    );

    // Read again by its page's link and by the app's.
    let app = format!("mesa://share/{id}#{key}");
    for link in [url, &app] {
        let (code, out, err) = live.run(&["share", "read", "-", "--json"], link, &store.env());
        assert_eq!(code, Some(0), "{out}{err}");
        let read: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            (&read["data"]["turns"], &read["data"]["diff"]),
            (&json!(3), &Value::Null)
        );
    }

    let again = live.said(&["share", ID, "--yes", "--json"], "", &store.env());
    assert!(message(&again).contains("mesa share update"), "{again}");

    // The same link, new bytes; the diff the person left out stays out.
    let before = store.state.lock().unwrap().shares[id].clone();
    let updated = live.json(&["share", "update", ID, "--yes", "--json"], &store.env());
    assert_eq!(
        (&updated["data"]["url"], &updated["data"]["files"]),
        (&json!(url), &json!(0)),
        "{updated}"
    );
    {
        let state = store.state.lock().unwrap();
        assert!(state.shares[id] != before);
        assert!(
            state
                .heard
                .last()
                .unwrap()
                .0
                .starts_with(&format!("PUT /shares/{id}?days=3 "))
        );
    }

    let list = live.json(&["share", "list", "--json"], &store.env());
    assert_eq!(list["data"].as_array().unwrap().len(), 1);
    assert_eq!(
        (&list["data"][0]["session"], &list["data"][0]["id"]),
        (&json!(ID), &json!(id))
    );
    for secret in [key, &owner_of(id)] {
        assert!(!list.to_string().contains(secret));
        nowhere_but_the_keychain(&live, secret);
    }

    let removed = live.json(&["share", "remove", ID, "--json"], &store.env());
    assert_eq!(removed["data"]["id"], id, "{removed}");
    assert!(store.state.lock().unwrap().shares.is_empty());
    let list = live.json(&["share", "list", "--json"], &store.env());
    assert_eq!(list["data"], json!([]));
    assert!(
        !live
            .read(&format!(".mesa/default/sessions/{ID}.json"))
            .contains("shared")
    );
    let (code, _, err) = live.run(&["share", "read", url], "", &store.env());
    assert!(
        code == Some(3) && err.contains("expired or was removed") && !err.contains(key),
        "{err}"
    );
    let receipts = live.json(&["receipts", "--kind", "share", "--json"], &[]);
    assert_eq!(receipts["data"].as_array().unwrap().len(), 3, "{receipts}");
}

#[test]
fn nothing_is_sent_without_a_persons_yes() {
    let (live, store) = Store::with_conversation();
    let asked = live.said(&["share", ID, "--json"], "", &store.env());
    let details = &asked["error"]["details"];
    assert_eq!(
        (&details["turns"], &details["days"]),
        (&json!(3), &json!(7)),
        "{asked}"
    );
    let window = [store.env()[0], ("MESA_SESSION_ID", "lantern1")];
    for args in [
        &["share", ID, "--yes", "--json"][..],
        &["share", ID, "--out", "x", "--json"],
        &["share", "update", ID, "--yes", "--json"],
        &["share", "remove", ID, "--json"],
    ] {
        let refused = live.said(args, "", &window);
        assert!(message(&refused).contains("a person's to do"), "{refused}");
    }

    live.write(
        "code/lantern-cove/mesa.yaml",
        "name: lantern-cove\nsharing: false\n",
    );
    let refused = live.said(&["share", ID, "--yes", "--json"], "", &store.env());
    assert!(message(&refused).contains("sharing: false"), "{refused}");
    live.write("code/lantern-cove/mesa.yaml", "name: lantern-cove\n");
    live.json(
        &["config", "set", "sharing.enabled", "false", "--json"],
        &[],
    );
    let refused = live.said(&["share", ID, "--yes", "--json"], "", &store.env());
    assert!(
        message(&refused).contains("off in this profile"),
        "{refused}"
    );
    assert!(store.state.lock().unwrap().heard.is_empty());
    refused_days(&live, &store);
}

fn refused_days(live: &Live, store: &Store) {
    live.json(&["config", "set", "sharing.enabled", "true", "--json"], &[]);
    for days in ["0", "31", "week"] {
        let args = ["share", ID, "--yes", "--expires", days, "--json"];
        let refused = live.said(&args, "", &store.env());
        assert_eq!(refused["error"]["code"], "usage", "{refused}");
    }
}

#[test]
fn a_store_that_refuses_leaves_nothing_shared() {
    let (live, store) = Store::with_conversation();
    let at = "2026-01-02T00:00:00.000Z";
    for (status, error, says) in [
        (413, json!({"error": "too_large"}), "--no-diff"),
        (
            429,
            json!({"error": "daily_limit", "scope": "address", "resetsAt": at}),
            at,
        ),
        (429, json!({"error": "store_full", "resetsAt": at}), at),
        (404, json!({"error": "not_found"}), "not open yet"),
        (503, json!({"error": "not_configured"}), "not open yet"),
    ] {
        store.refuses(Some((status, error)));
        let said = live.said(&["share", ID, "--yes", "--json"], "", &store.env());
        assert!(
            said["error"]["message"].as_str().unwrap().contains(says),
            "{said}"
        );
    }
    let nowhere = [("MESA_BROKER_URL", "http://127.0.0.1:9")];
    let said = live.said(&["share", ID, "--yes", "--json"], "", &nowhere);
    assert!(message(&said).contains("cannot reach"), "{said}");
    let list = live.json(&["share", "list", "--json"], &store.env());
    assert_eq!(list["data"], json!([]));
    assert!(
        !live
            .read(&format!(".mesa/default/sessions/{ID}.json"))
            .contains("shared")
    );
    let receipts = live.json(&["receipts", "--kind", "share", "--json"], &[]);
    assert_eq!(receipts["data"], json!([]));

    // A Keychain that keeps nothing: the share is taken back.
    store.refuses(None);
    live.tool(
        "osascript",
        "case \"$5\" in get) echo -25300 ;; *) echo -61 ;; esac\n",
    );
    let said = live.said(&["share", ID, "--yes", "--json"], "", &store.env());
    assert!(message(&said).contains("taken back"), "{said}");
    assert!(store.state.lock().unwrap().shares.is_empty());
}

#[test]
fn a_shares_id_that_starts_with_a_dash_is_no_option() {
    let (live, store) = Store::with_conversation();
    let shares = "keychain/mesa.default.shares.shares";
    let made = store.shared(&live, &[]);
    let id = made["id"].as_str().unwrap();
    for start in ["-", "--"] {
        let dashed = format!("{start}{}", &id[start.len()..]);
        live.write(shares, &live.read(shares).replace(id, &dashed));
        let args = ["share", "link", &dashed, "--json"];
        let link = live.said(&args, "", &store.env());
        let url = link["data"]["url"].as_str().unwrap_or_default();
        assert!(url.contains(&dashed), "{link}");
        live.write(shares, &live.read(shares).replace(&dashed, id));
    }
    let dashed = format!("-{}", &id[1..]);
    live.write(shares, &live.read(shares).replace(id, &dashed));
    let args = ["share", "remove", "--json", &dashed];
    let removed = live.said(&args, "", &store.env());
    assert_eq!(removed["data"]["id"], *dashed, "{removed}");
    // What is no share's id is still an option Mesa does not know.
    let said = live.said(&["share", "remove", "-x", "--json"], "", &store.env());
    let message = said["error"]["message"].as_str().unwrap();
    assert!(message.contains("Unknown option"), "{said}");
}

#[test]
fn a_company_s_own_store_takes_a_larger_share_when_it_says_so() {
    let (live, store) = Store::with_conversation();
    // A broad alphabet keeps the compressed share over 500 KB with less text to scan.
    let mut n: u64 = 7;
    let mut letter = |_| {
        n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(11);
        char::from(
            b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 ."[(n >> 58) as usize],
        )
    };
    // One message is cut when it is long, so there are many.
    let turns: Vec<String> = (0..100)
        .map(|_| (0..7_500).map(&mut letter).collect())
        .collect();
    let lines = turns.iter().map(|text| {
        let line = json!({"type": "user", "timestamp": "2026-01-01T10:02:00.000Z",
            "message": {"role": "user", "content": text}});
        format!("{line}\n")
    });
    let folder = live.home.join(".claude/projects/-lantern");
    let file = std::fs::read_dir(folder).unwrap().next().unwrap().unwrap();
    let said = std::fs::read_to_string(file.path()).unwrap();
    std::fs::write(file.path(), said + &lines.collect::<String>()).unwrap();

    for most in [None, Some(500_000)] {
        store.state.lock().unwrap().most = most;
        let said = live.said(&["share", ID, "--yes", "--json"], "", &store.env());
        assert_eq!(said["error"]["details"]["maxBytes"], 500_000, "{said}");
    }
    store.state.lock().unwrap().most = Some(1_400_000);
    let made = store.shared(&live, &[]);
    let bytes = made["bytes"].as_u64().unwrap();
    assert!((500_001..=1_400_000).contains(&bytes), "{bytes}");
    // Whoever gets the link reads all of it.
    let url = made["url"].as_str().unwrap();
    let read = live.json(&["share", "read", url, "--json"], &store.env());
    assert!(read["data"].to_string().contains(turns[99][..80].trim()));
}

#[test]
fn sharing_a_coordinator_includes_only_its_current_crew() {
    let live = Live::new();
    conversation(&live);
    let native = "0e5b1f6e-0000-4000-8000-000000000001";
    live.write(
        &format!(".claude/projects/-lantern/{native}.jsonl"),
        &format!(
            "{}\n",
            json!({"type":"user","timestamp":"2026-01-01T10:00:00.000Z",
            "message":{"role":"user","content":format!("Check the wick {}", KEYS[0])}})
        ),
    );
    for (id, parent) in [
        ("wicktest", ID),
        ("subcheck", "wicktest"),
        ("outsider", "another1"),
    ] {
        live.session(
            id,
            json!({"parent":parent,"name":id,"agentSessionId":native}),
        );
    }
    live.session("skillrun", json!({"parent":ID,"kind":"run"}));
    live.session(
        "terminal",
        json!({"parent":ID,"kind":"terminal","agent":"terminal"}),
    );
    let report = json!({"id":"r1","parent":"wicktest","child":"subcheck","childName":"Wick",
        "kind":"done","message":format!("Checked {}",KEYS[1]),"at":"2026-01-01T10:02:00.000Z",
        "details":"/private/details.txt"});
    live.write(
        ".mesa/default/reports.json",
        &json!({"explicit":{"subcheck":report}}).to_string(),
    );
    let made = sealed(&live, "crew.share", &[]);
    assert_eq!(made["turns"], 5);
    assert_eq!(made["crewCount"], 2);
    let bundle = read(&live, "crew.share", &made["key"]);
    no_key_in("the crew", &bundle.to_string());
    let crew = bundle["crew"].as_array().unwrap();
    assert_eq!(crew.len(), 2);
    assert_eq!(crew[0]["title"], "wicktest");
    assert_eq!(crew[0]["parent"], 0);
    assert_eq!(crew[1]["title"], "subcheck");
    assert_eq!(crew[1]["parent"], 1);
    assert_eq!(crew[1]["messages"][0]["text"], "Check the wick ***");
    assert_eq!(crew[1]["diff"]["patch"], bundle["diff"]["patch"]);
    assert_eq!(
        crew[1]["report"],
        json!({"kind":"done","message":"Checked ***"})
    );
    let (_, markdown, _) = live.run(
        &["share", "read", "crew.share", "--key", "-"],
        made["key"].as_str().unwrap(),
        &[],
    );
    assert!(markdown.contains("Crew member 2, reporting to crew member 1"));
    assert!(markdown.contains("Report (done): Checked ***"));
    let preview = live.said(&["share", ID, "--json"], "", &[]);
    let details = &preview["error"]["details"];
    assert_eq!(details["expect"], "wicktest,subcheck");
    assert_eq!(details["crew"][1]["hasReport"], true);
    assert!(!details.to_string().contains("Checked"));
    let small = sealed(&live, "small.share", &["--no-diff", "--last", "1"]);
    assert_eq!(small["turns"], 3);
    let limited = read(&live, "small.share", &small["key"]);
    assert!(limited["crew"][0]["diff"].is_null());
    let stale = refused(&live, &["share", ID, "--yes", "--expect=wicktest"], 2);
    assert!(stale.contains("crew changed"), "{stale}");
    live.session(
        "subcheck",
        json!({"parent":"wicktest","pinContext":"private"}),
    );
    let why = refused(&live, &["share", ID, "--out", "private.share"], 2);
    assert!(why.contains("private task decisions"), "{why}");
    assert!(!live.cwd.join("private.share").exists());
    live.session("subcheck", json!({"parent":"wicktest","project":"my-app"}));
    live.write("code/my-app/mesa.yaml", "name: my-app\nsharing: false\n");
    let blocked = refused(&live, &["share", ID, "--out", "blocked.share"], 2);
    assert!(
        blocked.contains("project my-app keeps its sessions unshared"),
        "{blocked}"
    );
}

#[test]
fn share_request() {
    let live = Live::new();
    let store = Store::new(&live);
    let mut request = json!({
        "id":"canary","name":"canary","folder":"canary","description":"canary",
        "method":"POST","url":"https://canary.invalid/shops/{{id}}/fruit?token=canary#canary",
        "headers":[{"key":"Authorization","value":KEYS[0],"enabled":true,"description":"canary"}],
        "body":"canary","settings":{"timeoutMs":30000,"followRedirects":false,
            "maxRedirects":10,"verifyTls":true,"httpVersion":"Auto"}
    });
    let share = |draft: &Value, flags: &[&str]| {
        let args = [&["share", "request", "--json"], flags].concat();
        let result = live.said(&args, &draft.to_string(), &store.env());
        no_key_in("request preview", &result.to_string());
        assert!(!result.to_string().contains("canary"));
        result
    };
    let preview = share(&request, &[]);
    assert_eq!(preview["ok"], true, "{preview}");
    let data = &preview["data"];
    assert_eq!(data["audience"], "link");
    assert_eq!(data["days"], 7);
    let row = &data["template"]["item"][0]["request"];
    assert_eq!(row["method"], "POST");
    assert_eq!(row["url"], "{{baseUrl}}/{{route1}}?param0={{query1_0}}");
    assert_eq!(row["header"][0]["disabled"], true);
    assert_eq!(row["body"]["raw"], "{{body1}}");
    let expect = format!("--expect={}", data["expect"].as_str().unwrap());
    let confirm = ["--yes", expect.as_str()];
    assert_eq!(share(&request, &["--yes"])["ok"], false);
    request["body"] = json!("changed");
    assert_eq!(share(&request, &confirm)["ok"], false);
    request["body"] = json!("canary");
    let mut blocked = request.clone();
    blocked["client"] = json!({"kind":"WebSocket","expected":""});
    assert_eq!(share(&blocked, &[])["ok"], false);
    assert_eq!(share(&request, &["--project=unregistered"])["ok"], false);
    assert_eq!(share(&request, &["--yes", "--paths", &expect])["ok"], false);
    let routed = share(&request, &["--paths"]);
    let path = &routed["data"]["template"]["item"][0]["request"]["url"];
    assert_eq!(
        path,
        "{{baseUrl}}/shops/{{id}}/fruit?{{queryName1}}={{queryValue1}}"
    );
    let mut named = request.clone();
    named["url"] = json!("{{canary}}/shops/{{id}}/fruit?find=canary");
    assert_eq!(
        share(&named, &["--paths"])["data"]["template"]["item"][0]["request"]["url"],
        *path
    );
    named["url"] = json!("{{protocol}}//canary.invalid/orders");
    assert_eq!(share(&named, &["--paths"])["ok"], false);
    live.write("code/my-app/mesa.yaml", "name: my-app\n");
    assert_eq!(share(&request, &["--project=my-app"])["ok"], true);
    std::fs::rename(live.home.join("code/my-app"), live.home.join("moved")).unwrap();
    assert_eq!(share(&request, &["--project=my-app"])["ok"], false);
    named["url"] = json!(format!("https://canary.invalid/shops/{}", KEYS[0]));
    assert_eq!(share(&named, &["--paths"])["ok"], false);
    assert!(store.state.lock().unwrap().heard.is_empty());
    let made = share(&request, &confirm);
    assert_eq!(made["ok"], true, "{made}");
    let link = made["data"]["link"].as_str().unwrap();
    let id = made["data"]["id"].as_str().unwrap();
    let list = live.json(&["share", "list", "--json"], &store.env());
    assert_eq!(list["data"][0]["kind"], "apiRequest");
    assert_eq!(list["data"][0]["id"], id);
    let copied = live.json(&["share", "link", id, "--json"], &store.env());
    assert_eq!(copied["data"]["url"], link);
    let read = || {
        live.said(
            &["share", "read", "-", "--summary", "--json"],
            link,
            &store.env(),
        )
    };
    assert_eq!(
        read()["data"],
        json!({"version":3,"kind":"apiRequest","template":data["template"]})
    );
    let opened = live.said(&["open", "--from-share", "-", "--json"], link, &store.env());
    assert!(message(&opened).contains("API Studio"), "{opened}");
    let update = live.said(
        &["share", "update", id, "--yes", "--json"],
        "",
        &store.env(),
    );
    assert_eq!(update["ok"], false);
    nowhere_but_the_keychain(&live, link.split_once('#').unwrap().1);
    nowhere_but_the_keychain(&live, "canary");
    live.json(&["share", "remove", id, "--json"], &store.env());
    assert!(store.state.lock().unwrap().shares.is_empty());
    assert_eq!(read()["ok"], false);

    let expect = format!("--expect={}", routed["data"]["expect"].as_str().unwrap());
    let published = share(&request, &["--paths", "--yes", &expect]);
    let link = published["data"]["link"].as_str().unwrap();
    let restored = live.said(&["share", "read", "-", "--json"], link, &store.env());
    assert_eq!(restored["data"]["template"], routed["data"]["template"]);
    live.json(
        &[
            "share",
            "remove",
            published["data"]["id"].as_str().unwrap(),
            "--json",
        ],
        &store.env(),
    );
}
