//! Local mock traffic and a controlled scheduler clock in a fixture profile.
use crate::common::{Live, holding};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

fn post(url: &str, suffix: &str) -> String {
    let (port, path) = url
        .strip_prefix("http://127.0.0.1:")
        .unwrap()
        .split_once('/')
        .unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap())).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let body = r#"{"ok":true,"private":{"details":"invented-secret"}}"#;
    write!(stream, "POST /{path}{suffix} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: invented-secret\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(!response.contains("invented-secret"));
    response
}

fn wait_for(mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(
            start.elapsed() < Duration::from_secs(8),
            "fixture did not start"
        );
        std::thread::sleep(Duration::from_millis(30));
    }
}

#[test]
fn api_automation_run() {
    let live = Live::new();
    // Allow only the disposable loopback routes, regardless of other curl settings.
    let loopback = r#"
config=$(cat)
port_and_path=$(printf '%s\n' "$config" | sed -n 's|^url = "http://127\.0\.0\.1:\([0-9][0-9]*/[a-z0-9/]*\)"$|\1|p')
case "$port_and_path" in
    */verify)
        case "$config" in
            *'request = "POST"'*'data-raw = "{\"ok\":true}"'*) body='{"ok":true}' ;;
            *'request = "POST"'*'data-raw = "{\"ok\":false}"'*) body='{"ok":false}' ;;
            *) exit 97 ;;
        esac
        exec /usr/bin/curl -q -si --noproxy '*' --max-time 2 --data-raw "$body" "http://127.0.0.1:$port_and_path" ;;
    */orders)
        case "$config" in
            *'request = "POST"'*'data-raw = "{\"value\":\"true\"}"'*) ;;
            *) exit 97 ;;
        esac
        exec /usr/bin/curl -q -si --noproxy '*' --max-time 2 --data-raw '{"value":"true"}' "http://127.0.0.1:$port_and_path" ;;
    */health|*/ready|*/missing|*/orders/4[23]|*/orders/processing) exec /usr/bin/curl -q -si --noproxy '*' --max-time 2 "http://127.0.0.1:$port_and_path" ;;
    *) exit 97 ;;
esac"#;
    live.tool("curl", loopback);
    let call_at = |minute: u8, second: u8, input: Value| {
        let time = format!("2026-01-01T00:{minute:02}:{second:02}.000Z");
        let answer = live.said(
            &["api", "automation", "--json"],
            &input.to_string(),
            &[("MESA_TEST_TICK", &time)],
        );
        assert!(!answer.to_string().contains("invented-secret"));
        answer
    };
    let call = |minute, input| call_at(minute, 0, input);
    let configure = |route: &str, ok: bool, retries: u8| {
        json!({
            "action":"configure","seconds":60,"retries":retries,"route":route,
            "example":{"ok":ok,"token":"invented-secret","nested":{"value":"invented-secret"}}
        })
    };
    let act = |minute, action: &str| {
        let result = call(minute, json!({"action":action}));
        assert_eq!(result["ok"], true, "{result}");
        result["data"].clone()
    };
    assert_eq!(
        call(0, configure("https://example.invalid", true, 1))["error"]["code"],
        "usage"
    );
    assert_eq!(
        call(0, configure("/health", false, 3))["error"]["code"],
        "usage"
    );
    let outside = json!({"action":"run","request":{"client":{"kind":"WebSocket","expected":""}}});
    assert_eq!(call(0, outside)["error"]["code"], "usage");
    let mut short = configure("/health", false, 2);
    short["keepRuns"] = json!(1);
    assert_eq!(call(0, short)["ok"], true);
    let failed = act(0, "resume");
    assert_eq!(failed["notification"], "failed", "{failed}");
    assert_eq!(failed["monitor"]["history"][0]["transition"], "failed");
    assert_eq!(failed["monitor"]["history"][0]["notification"], "failed");
    let attempts = failed["monitor"]["history"][0]["attempts"]
        .as_array()
        .unwrap();
    assert_eq!(attempts.len(), 3);
    assert!(
        attempts
            .iter()
            .all(|a| a["status"] == 503 && a["ok"] == false),
        "{failed}"
    );
    assert_eq!(act(0, "tick")["monitor"], failed["monitor"]);
    live.write(
        ".mesa/default/automation-state.yaml",
        "installed: true\nobservations: {}\nruns: []\n",
    );
    let scheduled = |at: &str| {
        live.json(
            &["automations", "tick", "--json"],
            &[("MESA_TEST_TICK", at)],
        );
    };
    scheduled("2026-01-01T00:01:00.000Z");
    let repeated = act(1, "inspect");
    assert_eq!(repeated["installed"], true);
    assert_eq!(repeated["monitor"]["history"].as_array().unwrap().len(), 1);
    assert_eq!(
        repeated["monitor"]["transitionAt"],
        failed["monitor"]["history"][0]["at"]
    );
    assert_eq!(repeated["monitor"]["requests"], 6);
    assert!(repeated["monitor"]["history"][0]["notification"].is_null());
    assert_eq!(call(1, configure("/missing", true, 2))["ok"], true);
    let missing = act(2, "tick");
    assert_eq!(missing["monitor"]["unmatched"], 1);
    assert_eq!(missing["monitor"]["requests"], 7);
    let mut recover = configure("/health", true, 2);
    recover["example"]["failFirst"] = json!(1);
    assert_eq!(call(2, recover)["ok"], true);
    let recovery = act(6, "tick");
    assert_eq!(recovery["monitor"]["missed"], 3);
    let minute = |n: i64| 1_767_225_600_000 + n * 60_000;
    assert_eq!(
        recovery["monitor"]["history"][0]["gap"],
        json!({"runs":3,"from":minute(3)})
    );
    assert!(recovery["monitor"]["history"][1]["gap"].is_null());
    assert_eq!(recovery["monitor"]["requests"], 9);
    assert_eq!(recovery["notification"], "recovered");
    assert_eq!(recovery["monitor"]["transitionAt"], minute(6));
    assert_eq!(
        recovery["monitor"]["history"][0]["attempts"][1]["status"],
        200
    );
    let notices = || {
        let items = live.json(&["notifications", "--json"], &[]);
        items["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["title"].as_str())
            .filter(|title| title.starts_with("Local API monitor"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let mut recorded = notices();
    recorded.sort();
    assert_eq!(
        recorded,
        ["Local API monitor failed", "Local API monitor recovered"]
    );
    let paused = act(6, "pause");
    assert!(paused["monitor"]["nextAt"].is_null());
    scheduled("2026-01-01T00:09:00.000Z");
    assert_eq!(act(9, "tick"), paused);
    assert_eq!(act(9, "run"), paused);
    assert_eq!(act(9, "inspect"), paused);
    assert_eq!(notices().len(), 2);
    let mut plan = configure("/ready", true, 1);
    plan["flow"] = json!({"endpoint":"/ready","map":"retried","onTrue":"verify","onFalse":"fail"});
    assert_eq!(call(9, plan.clone())["ok"], true);
    let failed = act(9, "resume");
    let first = &failed["monitor"]["history"][0];
    assert_eq!(first["mapped"], false);
    assert_eq!(first["branch"], "fail");
    assert_eq!(failed["notification"], "failed");
    let mut ask = json!({"action":"diagnose","agent":"codex","approved":false,"id":first["id"],"runId":"agent-1"});
    live.tool(
        "codex",
        r#"cat > "$HOME/input"
printf 'mapping'"#,
    );
    assert_eq!(call(9, ask.clone())["ok"], false);
    assert!(!live.home.join("input").exists());
    ask["approved"] = json!(true);
    let diagnosis = call(9, ask.clone());
    assert_eq!(diagnosis["data"]["diagnosis"]["agent"], "codex");
    assert_eq!(
        diagnosis["data"]["diagnosis"]["output"], "mapping",
        "{diagnosis}"
    );
    assert!(
        std::fs::read_to_string(live.home.join("input"))
            .unwrap()
            .contains(r#""mapped":false"#)
    );
    live.tool(
        "agy",
        r#"printf '%s' '{"status":"SUCCESS","conversation_id":"d14214bf-73ee-408e-8699-dd276a3951ab","response":"route","duration_seconds":1}'"#,
    );
    ask["agent"] = json!("antigravity");
    assert_eq!(call(9, ask)["data"]["diagnosis"]["output"], "route");
    plan["example"]["failFirst"] = json!(1);
    assert_eq!(call(9, plan)["ok"], true);
    let verified = act(10, "tick");
    assert_eq!(verified["notification"], "recovered", "{verified}");
    assert_eq!(
        verified["monitor"]["history"][0]["verification"]["status"],
        200
    );
    assert_eq!(verified["monitor"]["requests"], 13);

    let capture = || call(11, json!({"action":"capture","runId":"hook-1"}));
    let listening = || act(11, "inspect")["webhook"]["state"] == "listening";
    let cancel = |id: &str| {
        let result = live.said(
            &["api", "cancel", "--json"],
            &json!({"runId":id}).to_string(),
            &[],
        );
        assert_eq!(result["data"]["cancelled"], true, "{result}");
    };
    std::thread::scope(|scope| {
        let handler = scope.spawn(capture);
        wait_for(listening);
        assert_eq!(act(11, "tick")["monitor"]["requests"], 16);
        cancel("hook-1");
        assert_eq!(handler.join().unwrap()["data"]["capture"], "cancelled");
        assert!(act(11, "inspect")["webhook"].is_null());

        for action in ["replay", "clear"] {
            let handler = scope.spawn(capture);
            wait_for(listening);
            let hook = act(11, "inspect")["webhook"].clone();
            let url = hook["url"].as_str().unwrap();
            assert!(post(url, "?invented-secret").starts_with("HTTP/1.1 404"));
            assert!(post(url, "").starts_with("HTTP/1.1 202"));
            let event = handler.join().unwrap()["data"]["webhook"].clone();
            assert_eq!(event["ok"], true);
            assert!(holding(&live.home, "invented-secret").is_empty());
            assert_eq!(act(11, "inspect")["webhook"], event);
            assert_eq!(
                call(11, json!({"action":"replay","id":"stale"}))["ok"],
                false
            );
            let consume = json!({"action":action,"id":event["id"]});
            let consumed = call(11, consume.clone());
            assert_eq!(consumed["ok"], true);
            if action == "replay" {
                assert_eq!(consumed["data"]["replay"]["status"], 200, "{consumed}");
            } else {
                assert!(consumed["data"]["replay"].is_null());
            }
            assert!(act(11, "inspect")["webhook"].is_null());
            assert_eq!(call(11, consume)["ok"], false);
        }

        // An unreadable Inbox must not retry a completed check or claim a notice.
        let ledger = ".mesa/default/automation-state.yaml";
        let saved = live.read(ledger);
        let count = notices().len();
        live.write(ledger, "runs: [");
        assert_eq!(call(11, configure("/health", false, 0))["ok"], true);
        let missed = act(11, "run");
        let failed = &missed["monitor"]["history"][0];
        assert_eq!(failed["transition"], "failed");
        assert!(failed["notification"].is_null());
        assert!(missed["notification"].is_null());
        assert_eq!(missed["monitor"]["lastCompletedPassed"], false);
        assert_eq!(act(11, "tick")["monitor"], missed["monitor"]);
        live.write(ledger, &saved);
        assert_eq!(notices().len(), count);

        // Migrate an old monitor whose only completed run is about to age out.
        let mut monitor = missed["monitor"].clone();
        monitor
            .as_object_mut()
            .unwrap()
            .remove("lastCompletedPassed");
        monitor.as_object_mut().unwrap().remove("transitionAt");
        let mut prior = failed.clone();
        prior.as_object_mut().unwrap().remove("transition");
        prior["notification"] = json!("failed");
        let mut history = Vec::new();
        for i in 0..49 {
            let mut cancelled = prior.clone();
            cancelled["id"] = json!(format!("cancel-{i}"));
            cancelled["cancelled"] = json!(true);
            cancelled["notification"] = Value::Null;
            history.push(cancelled);
        }
        history.push(prior);
        monitor["history"] = json!(history);
        live.write(".mesa/default/api-monitor.json", &monitor.to_string());
        let migrated = act(11, "inspect");
        let old = &migrated["monitor"]["history"][49];
        assert_eq!(old["transition"], "failed");
        assert_eq!(migrated["monitor"]["transitionAt"], old["at"]);
        assert!(old["notification"].is_null());

        let marker = live.root.join("started");
        live.tool(
            "curl",
            &format!("touch '{}'\nexec sleep 5", marker.display()),
        );
        let handler = scope.spawn(|| call(11, json!({"action":"run","runId":"slow"})));
        wait_for(|| marker.exists());
        cancel("slow");
        let result = handler.join().unwrap();
        let last = &result["data"]["monitor"]["history"][0];
        assert_eq!(last["cancelled"], true, "{result}");
        assert!(last["notification"].is_null());
        assert_eq!(last["attempts"].as_array().unwrap().len(), 1);
        assert!(last["verification"].is_null());
        let retained = act(11, "inspect");
        let history = retained["monitor"]["history"].as_array().unwrap();
        assert_eq!(history.len(), 50);
        assert!(history.iter().all(|run| run["cancelled"] == true));
        assert_eq!(retained["monitor"]["lastCompletedPassed"], false);
        live.tool("curl", loopback);
        assert_eq!(call(11, configure("/health", true, 0))["ok"], true);
        assert_eq!(act(11, "run")["notification"], "recovered");
        assert_eq!(notices().len(), count + 1);
    });

    // Two calls over sanitized examples. The first maps an id into the path of the second.
    let mut orders = configure("/health", true, 0);
    orders["keepRuns"] = json!(2);
    orders["examples"] = json!([
        {"method":"POST","path":"/orders","status":201,"body":{
            "id":42,"status":"open","email":"invented-secret","token":"invented-secret","phone":5_550_100_200_i64
        }},
        {"method":"GET","path":"/orders/42","status":200,"body":{"status":"paid"}},
    ]);
    orders["flow"] = json!({"endpoint":"/health","map":"ok","onTrue":"steps","onFalse":"fail","steps":[
        {"method":"POST","path":"/orders","map":"/id","equals":"","onTrue":"next","onFalse":"fail"},
        {"method":"GET","path":"/orders/{value}","map":"/status","equals":"paid","onTrue":"pass","onFalse":"fail"},
    ]});
    for (at, bad) in [
        ("/flow/steps/1/onFalse", json!("next")),
        ("/flow/steps", json!([])),
        ("/examples/1", orders["examples"][0].clone()),
        ("/examples/1/path", json!("/orders?id=42")),
        ("/examples/1/status", json!(205)),
        ("/keepRuns", json!(0)),
    ] {
        let mut refused = orders.clone();
        *refused.pointer_mut(at).unwrap() = bad;
        assert_eq!(call(11, refused)["error"]["code"], "usage", "{at}");
    }
    let saved = call(11, orders.clone());
    assert_eq!(
        saved["data"]["monitor"]["examples"][0]["body"],
        json!({"id":42,"status":"open","email":"[redacted]","token":"[redacted]","phone":0}),
        "{saved}"
    );
    let kept = |answer: &Value| answer["monitor"]["history"].as_array().unwrap().len();
    assert_eq!(kept(&saved["data"]), 2);
    let paid = act(11, "run");
    let run = &paid["monitor"]["history"][0];
    assert_eq!(run["passed"], true, "{paid}");
    assert_eq!(run["steps"][0]["value"], "42");
    assert_eq!(run["steps"][1]["path"], "/orders/42");
    assert_eq!(run["steps"][1]["value"], "paid");
    assert_eq!(kept(&paid), 2);

    // A call can ask again, as often as its limit allows.
    let mut waits = orders.clone();
    waits["flow"]["steps"][1]["equals"] = json!("shipped");
    waits["flow"]["steps"][1]["path"] = json!("/orders/42");
    waits["flow"]["steps"][1]["onFalse"] = json!("again");
    waits["flow"]["steps"][1]["repeat"] = json!(21);
    assert_eq!(call(11, waits.clone())["error"]["code"], "usage");
    waits["flow"]["steps"][1]["repeat"] = json!(2);
    assert_eq!(call(11, waits)["ok"], true);
    let waited = act(11, "run");
    let run = &waited["monitor"]["history"][0];
    assert_eq!(run["passed"], false, "{waited}");
    assert_eq!(run["steps"].as_array().unwrap().len(), 4);
    assert_eq!(run["steps"][3]["branch"], "again");
    assert_eq!(run["steps"][3]["input"], "paid");
    // The value it asks with stays until an answer gives another.
    let mut pending = orders.clone();
    pending["flow"]["steps"][1]["map"] = json!("/later");
    pending["flow"]["steps"][1]["onFalse"] = json!("again");
    pending["flow"]["steps"][1]["repeat"] = json!(1);
    assert_eq!(call(11, pending)["ok"], true);
    let run = &act(11, "run")["monitor"]["history"][0];
    assert_eq!(run["steps"][2]["path"], "/orders/42", "{run}");
    assert_eq!(call(11, orders.clone())["ok"], true);
    act(11, "run");

    let mut moved = orders.clone();
    moved["examples"][1]["path"] = json!("/orders/43");
    assert_eq!(call(11, moved)["ok"], true);
    let lost = act(11, "run");
    let run = &lost["monitor"]["history"][0];
    assert_eq!(lost["notification"], "failed", "{lost}");
    assert_eq!(run["steps"][1]["unmatched"], true);
    assert_eq!(run["steps"][1]["canAddExample"], true);
    assert!(run["steps"][1]["branch"].is_null());
    let ask = json!({"action":"diagnose","agent":"antigravity","approved":true,"id":run["id"],"runId":"agent-2"});
    let asked = call(11, ask.clone());
    assert_eq!(asked["data"]["diagnosis"]["retained"], true);
    let task = &asked["data"]["monitor"]["history"][0]["diagnosis"];
    assert_eq!(task["output"], "route", "{asked}");
    assert_eq!(task["input"]["steps"][1]["unmatched"], true);
    live.tool("agy", "exit 1");
    let retry = call(11, ask);
    assert_eq!(retry["data"]["diagnosis"]["output"], "unavailable");
    assert_eq!(retry["data"]["monitor"]["history"][0]["diagnosis"], *task);
    let mut expanded = orders.clone();
    expanded["examples"][0]["body"]["status"] = json!("processing");
    expanded["flow"]["steps"][0]["map"] = json!("/status");
    expanded["flow"]["steps"][1]["path"] = json!(format!("{}/{{value}}", "/orders".repeat(16)));
    assert_eq!(call(11, expanded)["ok"], true);
    let long = act(11, "run");
    let step = &long["monitor"]["history"][0]["steps"][1];
    assert_eq!(step["unmatched"], true, "{long}");
    assert_eq!(step["canAddExample"], false);
    let forgotten = act(11, "forget");
    assert_eq!(kept(&forgotten), 0);
    assert_eq!(forgotten["monitor"]["lastCompletedPassed"], false);
    orders["retries"] = json!(1);
    assert_eq!(call(11, orders)["ok"], true);
    assert_eq!(act(11, "run")["notification"], "recovered");

    // An expired event is deleted, not only hidden.
    let event = ".mesa/default/api-webhook.json";
    live.write(
        event,
        r#"{"state":"captured","id":"d14214bf-73ee-408e-8699-dd276a3951ab","ok":true,"at":0,"until":1}"#,
    );
    assert!(act(11, "inspect")["webhook"].is_null());
    assert!(!live.home.join(event).exists());

    // Pause outlasts a slow run, and a notice is either sent before it or never.
    let marker = live.root.join("held");
    live.tool(
        "curl",
        &format!("touch '{}'\nexec sleep 5", marker.display()),
    );
    let before = notices().len();
    std::thread::scope(|scope| {
        let slow = scope.spawn(|| call(11, json!({"action":"run","runId":"held"})));
        wait_for(|| marker.exists());
        assert!(act(11, "pause")["monitor"]["nextAt"].is_null());
        let sent = usize::from(!slow.join().unwrap()["data"]["notification"].is_null());
        assert_eq!(notices().len(), before + sent);
    });
    let requests = act(11, "inspect")["monitor"]["requests"].clone();
    scheduled("2026-01-01T00:30:00.000Z");
    assert_eq!(act(30, "tick")["monitor"]["requests"], requests);

    // Pausing or a new interval after a sleep still counts what was missed. The next run says when.
    live.tool("curl", loopback);
    let before = act(30, "resume")["monitor"]["missed"].as_i64().unwrap();
    let paused = call_at(32, 30, json!({"action":"pause"}))["data"].clone();
    assert_eq!(paused["monitor"]["missed"], before + 2, "{paused}");
    assert_eq!(act(40, "tick"), paused);
    let resumed = act(41, "resume");
    assert_eq!(
        resumed["monitor"]["history"][0]["gap"],
        json!({"runs":2,"from":minute(31)})
    );
    assert!(resumed["monitor"]["gap"].is_null());
    let mut slower = configure("/health", true, 0);
    slower["seconds"] = json!(120);
    let slower = call_at(44, 30, slower);
    assert_eq!(slower["data"]["monitor"]["missed"], before + 5, "{slower}");
    assert_eq!(slower["data"]["monitor"]["nextAt"], minute(46) + 30_000);
    assert!(holding(&live.home, "invented-secret").is_empty());
}
