//! Exports of other API tools: import each one, then send what it became. An invented curl answers.
use crate::common::Live;
use serde_json::{Value, json};
use std::fs;

const CURL: &str = r#"
printf '%s\n' "$(cat)" >> sent
printf 'HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{"ok":true}'
"#;

#[test]
fn api_tools_exports_import_and_run() {
    let live = Live::new();
    live.tool("curl", CURL);
    let insomnia = r#"type: collection.insomnia.rest/5.0
name: Harbor
collection:
  - {name: Dock, method: POST, url: "{{ _.base }}/dock", parameters: [{name: at, value: "{{ _.berth }}"}], body: {mimeType: application/json, text: '{"a":1}'}}
environments: {data: {base: "https://harbor.invalid", berth: a b}}
"#;
    let hoppscotch = r#"{"v":10,"name":"Harbor","folders":[],"variables":[{"key":"base","initialValue":"https://harbor.invalid","secret":false}],
        "requests":[{"v":"15","name":"Dock","method":"POST","endpoint":"<<base>>/dock","params":[{"key":"at","value":"<<berth>>","active":true}],
        "headers":[],"auth":{"authType":"none","authActive":true},"body":{"contentType":"application/json","body":"{\"a\":1}"},
        "requestVariables":[{"key":"berth","value":"a b","active":true}],"testScript":"","preRequestScript":""}]}"#;
    let thunder = r#"{"client":"Thunder Client","collectionName":"Harbor","settings":{"options":{"baseUrl":"https://harbor.invalid"}},
        "requests":[{"_id":"a","containerId":"","name":"Dock","method":"POST","url":"/dock","params":[{"name":"at","value":"a b"}],
        "body":{"type":"json","raw":"{\"a\":1}"},"tests":[{"type":"res-code","action":"equal","value":"200"}]}]}"#;
    let soapui = r#"<con:soapui-project name="Harbor" xmlns:con="http://eviware.com/soapui/config"><con:interface name="Docks">
        <con:endpoints><con:endpoint>https://harbor.invalid</con:endpoint></con:endpoints><con:resource name="Dock" path="/dock">
        <con:parameters><con:parameter><con:name>at</con:name><con:style>QUERY</con:style></con:parameter></con:parameters>
        <con:method name="Dock" method="POST"><con:request name="One" mediaType="application/json"><con:request>{"a":1}</con:request>
        <con:parameters><con:entry key="at" value="a b"/></con:parameters></con:request></con:method></con:resource></con:interface></con:soapui-project>"#;
    let jmeter = r#"<jmeterTestPlan><hashTree><TestPlan testname="Harbor"/><hashTree><HTTPSamplerProxy testname="Dock">
        <boolProp name="HTTPSampler.postBodyRaw">true</boolProp><elementProp name="HTTPsampler.Arguments"><collectionProp name="Arguments.arguments">
        <elementProp name=""><stringProp name="Argument.value">{"a":1}</stringProp></elementProp></collectionProp></elementProp>
        <stringProp name="HTTPSampler.protocol">https</stringProp><stringProp name="HTTPSampler.domain">harbor.invalid</stringProp>
        <stringProp name="HTTPSampler.path">/dock?at=a+b</stringProp><stringProp name="HTTPSampler.method">POST</stringProp>
        </HTTPSamplerProxy><hashTree/></hashTree></hashTree></jmeterTestPlan>"#;
    for (tool, export) in [
        ("Insomnia", insomnia),
        ("Hoppscotch", hoppscotch),
        ("Thunder Client", thunder),
        ("SoapUI", soapui),
        ("JMeter", jmeter),
    ] {
        let preview = live.said(&["api", "import", "--json"], export, &[]);
        assert_eq!(preview["ok"], true, "{tool}: {preview}");
        let collection = &preview["data"]["collections"][0];
        assert_eq!(collection["name"], "Harbor", "{tool}");
        let _ = fs::remove_file(live.cwd.join("sent"));
        let plan = json!({"collection":collection}).to_string();
        let (code, out, _) = live.run(&["api", "run", "--json"], &plan, &[]);
        assert_eq!(code, Some(0), "{tool}: {out}");
        let sent = fs::read_to_string(live.cwd.join("sent")).unwrap();
        for part in [
            "https://harbor.invalid/dock?at=a",
            "POST",
            r#"{\"a\":1}"#,
            "application/json",
        ] {
            assert!(sent.contains(part), "{tool} did not send {part}: {sent}");
        }
    }
}

#[test]
fn api_browser_test_reads_a_captured_collection() {
    let live = Live::new();
    let page = |path: &str, media: &str, body: &str| {
        let url = format!("http://127.0.0.1:3000{path}");
        json!({"name":path,"request":url,"response":[{"name":"Seen","code":200,"originalRequest":{"url":url},
            "header":[{"key":"content-type","value":media}],"body":body}]})
    };
    let export = json!({"info":{"name":"Captured"},"item":[page("/", "text/html", "<p>"),
        page("/api/ships", "application/json", r#"[{"name":"Kelp"}]"#)]});
    let preview = live.said(&["api", "import", "--json"], &export.to_string(), &[]);
    let captured = &preview["data"]["collections"][0];
    let written: Value = live.said(
        &["api", "browser-test", "--json"],
        &captured.to_string(),
        &[],
    );
    let code = written["data"]["code"].as_str().unwrap_or_default();
    assert!(
        code.contains(r#"{ path: "/api/ships", status: 200, fields: ["name"] }"#),
        "{written}"
    );
    assert!(!code.contains("Kelp"));
}
