use super::super::{Import, parse};

fn import(source: &str) -> Import {
    let preview = parse(source).unwrap();
    assert!(
        !format!("{preview:?}").contains("do-not-copy"),
        "{preview:?}"
    );
    preview
}

/// Folder, method, URL and whether it waits for review.
fn lines(preview: &Import) -> Vec<String> {
    let requests = preview.collections.iter().flat_map(|c| &c.requests);
    requests
        .map(|r| {
            let hold = if r.requires_script { " (review)" } else { "" };
            format!("{} | {} | {} {}{hold}", r.folder, r.name, r.method, r.url)
        })
        .collect()
}

#[test]
fn insomnia_4_and_5_give_the_same_requests() {
    let four = import(
        r#"{"_type":"export","__export_format":4,"resources":[
        {"_id":"req_2","parentId":"fld_1","_type":"request","name":"Dock","method":"POST","url":"{{ _.base }}/dock",
         "metaSortKey":2,"body":{"mimeType":"application/json","text":"{\"berth\":\"{{ _.berth }}\"}"},
         "headers":[{"name":"X-Port","value":"west"},{"name":"X-Api-Key","value":"do-not-copy"}],
         "authentication":{"type":"bearer","token":"do-not-copy"}},
        {"_id":"req_1","parentId":"fld_1","_type":"request","name":"List","method":"GET","url":"{{ base }}/ships",
         "metaSortKey":1,"parameters":[{"name":"flag","value":"a&b"},{"name":"old","value":"1","disabled":true}],
         "authentication":{"type":"bearer","token":"{{ _.token }}"}},
        {"_id":"req_3","parentId":"wrk","_type":"request","name":"Signed","method":"GET","metaSortKey":9,
         "url":"{{ _.base }}/{% uuid 'v4' %}"},
        {"_id":"fld_1","parentId":"wrk","_type":"request_group","name":"Fleet","metaSortKey":0,"environment":{"a":1}},
        {"_id":"wrk","parentId":null,"_type":"workspace","name":"Harbor"},
        {"_id":"env","parentId":"wrk","_type":"environment","name":"Base","data":{"base":"https://harbor.test","password":"do-not-copy"}},
        {"_id":"sub","parentId":"env","_type":"environment","name":"West","data":{"pier":{"berth":7}}},
        {"_id":"jar","parentId":"wrk","_type":"cookie_jar","cookies":[{"value":"do-not-copy"}]}]}"#,
    );
    assert_eq!(
        lines(&four),
        [
            "Fleet | List | GET {{base}}/ships?flag=a%26b",
            "Fleet | Dock | POST {{base}}/dock",
            " | Signed | GET {{base}}/{% uuid 'v4' %} (review)",
        ]
    );
    let harbor = &four.collections[0];
    assert_eq!(harbor.requests[0].params.len(), 2);
    assert_eq!(harbor.requests[0].headers[0].value, "Bearer {{token}}");
    assert_eq!(harbor.requests[1].body, r#"{"berth":"{{berth}}"}"#);
    assert_eq!(harbor.variables[0].value, "https://harbor.test");
    assert_eq!(four.environments[0].variables[0].key, "pier.berth");
    assert_eq!(four.unsupported["Cookies"], 1);
    assert_eq!(four.unsupported["Folder variables"], 1);

    let five = import(
        r#"type: collection.insomnia.rest/5.0
name: Harbor
meta: {id: wrk}
collection:
  - name: Fleet
    meta: {id: fld_1, sortKey: 0}
    children:
      - {name: Dock, method: POST, url: "{{ _.base }}/dock", meta: {id: req_2, sortKey: 2}}
      - name: List
        method: GET
        url: "{{ _.base }}/ships"
        meta: {id: req_1, sortKey: 1}
        parameters: [{name: flag, value: a&b}]
        scripts: {afterResponse: "insomnia.test('x', () => {})"}
environments:
  data: {base: "https://harbor.test"}
"#,
    );
    assert_eq!(
        lines(&five),
        [
            "Fleet | List | GET {{base}}/ships?flag=a%26b (review)",
            "Fleet | Dock | POST {{base}}/dock",
        ]
    );
    // The same source gives the same identity, so importing again offers to replace.
    assert_eq!(five.collections[0].postman_id, harbor.postman_id);
    assert_eq!(
        five.collections[0].requests[0].postman_id,
        harbor.requests[0].postman_id
    );
    assert!(parse(r#"{"_type":"export","__export_format":3,"resources":[]}"#).is_err());
}

#[test]
fn hoppscotch_fills_a_request_s_own_variables() {
    let preview = import(
        r#"[{"v":10,"name":"Harbor","auth":{"authType":"bearer","authActive":true,"token":"<<token>>"},
        "headers":[{"key":"X-Port","value":"west","active":true}],
        "variables":[{"key":"base","initialValue":"https://harbor.test","currentValue":"","secret":false}],
        "folders":[{"v":10,"name":"Fleet","folders":[],"auth":{"authType":"inherit","authActive":true},"headers":[],
          "requests":[{"v":"15","name":"Dock","method":"POST","endpoint":"<<base>>/ships/<<id>>",
            "params":[{"key":"<<field>>","value":"<<id>>&<<port>>","active":true}],"headers":[{"key":"x-port","value":"east","active":true}],
            "auth":{"authType":"inherit","authActive":true},
            "body":{"contentType":"application/x-www-form-urlencoded","body":"name: Kelp\n# old: 1\npassword: do-not-copy"},
            "requestVariables":[{"key":"id","value":"7","active":true}],"preRequestScript":"","testScript":""}]}],
        "requests":[{"v":"15","name":"Checked","method":"GET","endpoint":"<<base>>/ships","params":[],"headers":[],
            "auth":{"authType":"none","authActive":true},"body":{"contentType":null,"body":null},
            "testScript":"pw.expect(1).toBe(1)","preRequestScript":""}]}]"#,
    );
    assert_eq!(
        lines(&preview),
        [
            "Fleet | Dock | POST {{base}}/ships/7?{{field}}=7%26{{port}}",
            " | Checked | GET {{base}}/ships (review)",
        ]
    );
    let dock = &preview.collections[0].requests[0];
    assert_eq!(dock.body, "name=Kelp");
    let sent: Vec<_> = dock
        .headers
        .iter()
        .map(|h| (h.key.as_str(), h.value.as_str()))
        .collect();
    assert!(sent.contains(&("x-port", "east")) && !sent.contains(&("X-Port", "west")));
    assert!(sent.contains(&("Authorization", "Bearer {{token}}")));
    let env = import(
        r#"{"v":2,"id":"e","name":"West","variables":[{"key":"base","value":"https://west.test","secret":false},{"key":"pin","value":"do-not-copy","secret":true}]}"#,
    );
    assert_eq!(env.environments[0].variables[0].value, "https://west.test");
}

#[test]
fn thunder_keeps_status_tests_and_holds_the_others() {
    let preview = import(
        r#"{"client":"Thunder Client","collectionName":"Harbor","version":"1.1",
        "folders":[{"_id":"f","name":"Fleet","containerId":"","sortNum":1}],
        "requests":[
         {"_id":"b","containerId":"f","name":"Dock","url":"/ships/{id}?old=1","method":"PUT","sortNum":2,
          "params":[{"name":"id","value":"7","isPath":true},{"name":"flag","value":"x"}],
          "body":{"type":"formdata","form":[{"name":"note","value":"hi"}],"files":[{"name":"plan","value":"/Users/do-not-copy/plan.txt"}]},
          "tests":[{"type":"res-code","action":"equal","value":"200"}]},
         {"_id":"a","containerId":"f","name":"List","url":"https://harbor.test/ships","method":"GET","sortNum":1,
          "headers":[{"name":"Accept","value":"*/*"}],"tests":[{"type":"json-query","custom":"json.id","action":"equal","value":"7"}]}],
        "settings":{"options":{"baseUrl":"{{base}}"},"auth":{"type":"basic","basic":{"username":"do-not-copy","password":"do-not-copy"}}}}"#,
    );
    assert_eq!(
        lines(&preview),
        [
            "Fleet | List | GET https://harbor.test/ships (review)",
            "Fleet | Dock | PUT {{base}}/ships/7?flag=x",
        ]
    );
    let dock = &preview.collections[0].requests[1];
    assert_eq!(dock.checks.len(), 1);
    assert!(dock.auth.is_some());
    let parts = dock
        .body_draft
        .as_ref()
        .unwrap()
        .multipart
        .as_ref()
        .unwrap();
    assert_eq!(parts[1].value, "plan.txt");
}

#[test]
fn soapui_keeps_envelopes_and_rest_parameters() {
    let preview = import(
        r##"<?xml version="1.0"?>
<con:soapui-project id="p" name="Harbor" xmlns:con="http://eviware.com/soapui/config">
 <con:interface name="Berths" soapVersion="1_1"><con:endpoints><con:endpoint>https://harbor.test/soap</con:endpoint></con:endpoints>
  <con:operation name="Dock" action="urn:Dock"><con:call id="c1" name="One"><con:settings>
    <con:setting id="com.eviware.soapui.impl.wsdl.WsdlRequest@request-headers">&lt;entry key="X-Port" value="west" xmlns="http://eviware.com/soapui/config"/></con:setting></con:settings>
    <con:request><![CDATA[<Envelope><Body>${#Project#berth}</Body></Envelope>]]></con:request>
    <con:assertion type="SOAP Response"/></con:call></con:operation></con:interface>
 <con:interface name="Ships" basePath="/v1"><con:endpoints><con:endpoint>https://harbor.test/</con:endpoint></con:endpoints>
  <con:resource name="Ship" path="ships/{id}"><con:parameters>
     <con:parameter><con:name>id</con:name><con:value>7</con:value><con:style>TEMPLATE</con:style></con:parameter>
     <con:parameter><con:name>flag</con:name><con:value/><con:style>QUERY</con:style></con:parameter></con:parameters>
   <con:method name="Read" method="GET"><con:request id="c2" name="One" mediaType="application/json">
     <con:credentials><con:username>do-not-copy</con:username><con:password>do-not-copy</con:password><con:authType>Basic</con:authType></con:credentials>
     <con:parameters><con:entry key="flag" value="a b"/></con:parameters></con:request>
     <con:request id="c3" name="Scripted"><con:parameters><con:entry key="flag" value="${=new Date()}"/></con:parameters></con:request></con:method>
  </con:resource></con:interface>
 <con:testSuite name="S"><con:testCase name="C"><con:testStep type="request"/><con:testStep type="groovy"/></con:testCase></con:testSuite>
 <con:properties><con:property><con:name>berth</con:name><con:value>12</con:value></con:property></con:properties>
</con:soapui-project>"##,
    );
    let shown = lines(&preview);
    assert_eq!(
        shown[0],
        "Berths | Dock - One | POST https://harbor.test/soap"
    );
    assert_eq!(
        shown[1],
        "Ships | Read - One | GET https://harbor.test/v1/ships/7?flag=a+b"
    );
    assert!(shown[2].ends_with("(review)"), "{shown:?}");
    let harbor = &preview.collections[0];
    assert_eq!(
        harbor.requests[0].body,
        "<Envelope><Body>{{berth}}</Body></Envelope>"
    );
    let sent: Vec<_> = harbor.requests[0]
        .headers
        .iter()
        .map(|h| h.key.as_str())
        .collect();
    assert_eq!(sent, ["X-Port", "Content-Type", "SOAPAction"]);
    assert!(harbor.requests[1].auth.is_some());
    assert_eq!(harbor.variables[0].value, "12");
    assert_eq!(preview.unsupported["Test case steps"], 2);
    assert_eq!(preview.unsupported["Assertions"], 1);
}

#[test]
fn jmeter_joins_the_settings_around_a_sampler() {
    let preview = import(
        r#"<jmeterTestPlan version="1.2"><hashTree>
<TestPlan testname="Harbor"><elementProp name="TestPlan.user_defined_variables"><collectionProp name="Arguments.arguments">
  <elementProp name="host"><stringProp name="Argument.name">host</stringProp><stringProp name="Argument.value">harbor.test</stringProp></elementProp>
</collectionProp></elementProp></TestPlan>
<hashTree><ThreadGroup testname="Fleet" enabled="true"/><hashTree>
 <HTTPSamplerProxy testname="List" enabled="true"><elementProp name="HTTPsampler.Arguments"><collectionProp name="Arguments.arguments">
   <elementProp name="q"><boolProp name="HTTPArgument.always_encode">false</boolProp><stringProp name="Argument.value">a%20b</stringProp><stringProp name="Argument.name">q</stringProp></elementProp>
  </collectionProp></elementProp><stringProp name="HTTPSampler.path">/ships</stringProp><stringProp name="HTTPSampler.method">GET</stringProp></HTTPSamplerProxy>
 <hashTree><ResponseAssertion testname="ok" enabled="true"><collectionProp name="Asserion.test_strings"><stringProp name="1">200</stringProp></collectionProp>
   <stringProp name="Assertion.test_field">Assertion.response_code</stringProp><intProp name="Assertion.test_type">8</intProp></ResponseAssertion><hashTree/></hashTree>
 <HTTPSamplerProxy testname="Dock" enabled="true"><boolProp name="HTTPSampler.postBodyRaw">true</boolProp><elementProp name="HTTPsampler.Arguments"><collectionProp name="Arguments.arguments">
   <elementProp name=""><stringProp name="Argument.value">{"id":"${__UUID()}"}</stringProp></elementProp></collectionProp></elementProp>
   <stringProp name="HTTPSampler.path">dock</stringProp><stringProp name="HTTPSampler.method">POST</stringProp></HTTPSamplerProxy><hashTree/>
 <HTTPSamplerProxy testname="Off" enabled="false"/><hashTree/>
 <ConfigTestElement guiclass="HttpDefaultsGui" enabled="true"><stringProp name="HTTPSampler.domain">${host}</stringProp><stringProp name="HTTPSampler.port">8443</stringProp><stringProp name="HTTPSampler.protocol">https</stringProp></ConfigTestElement><hashTree/>
 <HeaderManager enabled="true"><collectionProp name="HeaderManager.headers"><elementProp name=""><stringProp name="Header.name">Accept</stringProp><stringProp name="Header.value">*/*</stringProp></elementProp></collectionProp></HeaderManager><hashTree/>
</hashTree></hashTree></hashTree></jmeterTestPlan>"#,
    );
    assert_eq!(
        lines(&preview),
        [
            "Fleet | List | GET https://{{host}}:8443/ships?q=a+b",
            "Fleet | Dock | POST https://{{host}}:8443/dock (review)",
        ]
    );
    let list = &preview.collections[0].requests[0];
    assert_eq!(
        (list.checks.len(), list.headers[0].key.as_str()),
        (1, "Accept")
    );
    assert_eq!(preview.collections[0].variables[0].value, "harbor.test");
    assert_eq!(preview.unsupported["Disabled elements"], 1);
    assert!(parse("<!DOCTYPE a [<!ENTITY b \"c\">]><a>&b;</a>").is_err());
    assert!(parse("<html/>").is_err());
}

#[test]
fn jmeter_holds_every_sampler_a_step_beside_it_reaches() {
    let preview = import(
        r#"<jmeterTestPlan><hashTree><TestPlan testname="Load"/><hashTree>
        <JSR223PreProcessor testname="Sign"/><hashTree/>
        <HTTPSamplerProxy testname="Dock"><stringProp name="HTTPSampler.domain">harbor.test</stringProp></HTTPSamplerProxy><hashTree/>
        </hashTree></hashTree></jmeterTestPlan>"#,
    );
    assert_eq!(
        lines(&preview),
        [" | Dock | GET http://harbor.test (review)"]
    );
}

#[test]
fn folders_nested_without_end_are_refused() {
    let nested =
        |group: &dyn Fn(usize) -> String| (0..50_000).map(group).collect::<Vec<_>>().join(",");
    let insomnia = nested(&|n| {
        format!(
            r#"{{"_id":"f{}","parentId":"f{n}","_type":"request_group"}}"#,
            n + 1
        )
    });
    let thunder = nested(&|n| format!(r#"{{"_id":"f{}","containerId":"f{n}"}}"#, n + 1))
        .replacen("\"f0\"", "\"\"", 1);
    for export in [
        format!(
            r#"{{"_type":"export","__export_format":4,"resources":[{{"_id":"f0","_type":"workspace"}},{insomnia}]}}"#
        ),
        format!(r#"{{"client":"Thunder Client","folders":[{thunder}],"requests":[]}}"#),
    ] {
        assert!(parse(&export).unwrap_err().contains("nested too deeply"));
    }
}
