//! Local mock traffic and a controlled scheduler clock in a fixture profile.
use crate::common::{Live, holding};
use serde_json::{Value, json};

#[test]
fn api_automation_run() {
    let live = Live::new();
    // Allow only the two fixed loopback routes, regardless of other curl settings.
    live.tool("curl", r#"
port_and_path=$(sed -n 's|^url = "http://127\.0\.0\.1:\([0-9][0-9]*/[a-z]*\)"$|\1|p')
case "$port_and_path" in
    */health|*/missing) exec /usr/bin/curl -q -si --noproxy '*' --max-time 2 "http://127.0.0.1:$port_and_path" ;;
    *) exit 97 ;;
esac"#);
    let call = |minute: u8, input: Value| {
        let time = format!("2026-01-01T00:{minute:02}:00.000Z");
        let answer = live.said(
            &["api", "automation", "--json"],
            &input.to_string(),
            &[("MESA_TEST_TICK", &time)],
        );
        assert!(!answer.to_string().contains("invented-secret"));
        answer
    };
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
    assert_eq!(call(0, configure("/health", false, 2))["ok"], true);
    let failed = act(0, "resume");
    assert_eq!(failed["notification"], "failed", "{failed}");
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
    assert_eq!(recovery["monitor"]["requests"], 9);
    assert_eq!(recovery["notification"], "recovered");
    assert_eq!(
        recovery["monitor"]["history"][0]["attempts"][1]["status"],
        200
    );
    let paused = act(6, "pause");
    assert!(paused["monitor"]["nextAt"].is_null());
    scheduled("2026-01-01T00:09:00.000Z");
    assert_eq!(act(9, "tick"), paused);
    assert_eq!(act(9, "run"), paused);
    assert_eq!(act(9, "inspect"), paused);
    assert!(holding(&live.home, "invented-secret").is_empty());
}
