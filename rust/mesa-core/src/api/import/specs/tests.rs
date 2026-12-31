use super::super::{Import, parse};
use serde_json::json;

fn lines(preview: &Import) -> Vec<String> {
    let requests = preview.collections.iter().flat_map(|c| &c.requests);
    requests
        .map(|r| format!("{} | {} {} | {}", r.name, r.method, r.url, r.body))
        .collect()
}

#[test]
fn raml_1_reads_nested_resources_types_traits_and_sign_in() {
    let preview = parse(
        r#"#%RAML 1.0
title: Harbor
version: v2
baseUri: https://harbor.test/{version}
mediaType: application/json
securitySchemes:
  key:
    type: x-key
    describedBy: {headers: {X-Dock: string}}
securedBy: [key]
types:
  Named: {properties: {name: string}}
  Ship:
    type: Named
    properties:
      size: integer
      crew?: string[]
      token: string
traits:
  paged: {queryParameters: {limit: integer, after?: string}}
  sorted: {queryParameters: {by: {required: <<needed>>}}}
resourceTypes:
  base: {delete?: {headers: {X-Reason: string}}, get?: {description: "All <<resourcePathName>>"}}
  fleet:
    type: base
    post?: {displayName: "Add <<resourcePathName | !singularize>> to <<port>>"}
/ships:
  type: {fleet: {port: Kelp}}
  get:
    displayName: List ships
    is: [paged, sorted: {needed: true}, missing]
    responses: {200: {}}
  post:
    body: {type: Ship, example: !include ship.json}
    responses: {201: {body: {application/json: Ship}}}
  /{shipId}:
    uriParameters: {shipId: integer}
    patch:
      securedBy: [null]
      headers: {X-Tide?: string, X-Berth: string}
      body:
        application/json:
          example: |
            {"name":"Kelp"}
"#,
    )
    .unwrap();
    assert_eq!(
        lines(&preview),
        [
            "List ships | GET https://harbor.test/v2/ships?limit={{limit}}&by={{by}} | ",
            r#"Add ship to Kelp | POST https://harbor.test/v2/ships | {"name":"example","size":1,"crew":["example"]}"#,
            r#"PATCH /ships/{shipId} | PATCH https://harbor.test/v2/ships/{{shipId}} | {"name":"Kelp"}"#,
        ]
    );
    let requests = &preview.collections[0].requests;
    assert_eq!(requests[0].headers[0].key, "X-Dock");
    assert_eq!(requests[0].checks.len(), 1);
    assert!(requests[0].description.contains("All ships"));
    assert!(requests[2].headers.iter().any(|h| h.key == "X-Berth"));
    assert!(!requests[2].headers.iter().any(|h| h.key == "X-Dock"));
    assert!(
        preview
            .warnings
            .iter()
            .any(|w| w.contains("without their parameters"))
    );
}

#[test]
fn raml_08_reads_json_schemas_and_optional_parameters() {
    let preview = parse(
        r#"#%RAML 0.8
title: Harbor
baseUri: https://harbor.test
schemas:
  - ship: '{"type":"object","properties":{"name":{"type":"string"}}}'
/ships:
  get: {queryParameters: {limit: {type: integer}}}
  post: {body: {application/json: {schema: ship}}}
"#,
    )
    .unwrap();
    assert_eq!(
        lines(&preview),
        [
            "GET /ships | GET https://harbor.test/ships | ",
            r#"POST /ships | POST https://harbor.test/ships | {"name":"example"}"#,
        ]
    );
}

const IDL: &str = r#"
$version: "2.0"
// A comment
namespace test.harbor

use aws.api#service

/// Ships and docks.
@title("Harbor")
@httpBearerAuth
service Harbor {
    version: "2026-01-01"
    resources: [Ship]
}

resource Ship { identifiers: { shipId: ShipId }, read: GetShip, create: AddShip }

@pattern("^[a-z\\\"]+$")
string ShipId

@mixin
structure Named { @required name: String }

@readonly
@http(method: "GET", uri: "/ships/{shipId}?view=full", code: 200)
operation GetShip {
    input := for Ship {
        @required @httpLabel $shipId
        @required @httpQuery("tide") tide: Tide
        @httpHeader("X-Berth") berth: Integer = 1
    }
    output: ShipData
    errors: [Gone]
}

@http(method: "POST", uri: "/ships", code: 201)
operation AddShip { input: ShipData, output: ShipData }

operation Internal { input: Unit }

structure ShipData with [Named] {
    size: Integer
    tides: Tides
    @jsonName("dockedAt") docked: Timestamp
}

list Tides { member: Tide }
enum Tide { HIGH = "high" LOW }
@error("client") structure Gone {}
apply GetShip @documentation("One ship")
"#;

#[test]
fn smithy_idl_and_json_give_the_same_requests() {
    let preview = parse(IDL).unwrap();
    let expected = [
        "GetShip | GET {{baseUrl}}/ships/{{shipId}}?view=full&tide={{tide}} | ",
        r#"AddShip | POST {{baseUrl}}/ships | {"name":"example","size":1,"tides":["high"],"dockedAt":1}"#,
    ];
    assert_eq!(lines(&preview), expected);
    let harbor = &preview.collections[0];
    assert_eq!(harbor.name, "Harbor");
    assert_eq!(harbor.requests[0].headers[0].value, "Bearer {{token}}");
    assert!(harbor.requests[0].description.starts_with("One ship"));
    assert!(
        preview
            .warnings
            .iter()
            .any(|w| w.contains("without an HTTP binding"))
    );

    let model = super::smithy::idl::parse(IDL).unwrap().to_string();
    assert_eq!(lines(&parse(&model).unwrap()), expected);
    let error = parse("$version: \"2\"\nnamespace a\nstructure Ship {\n  name String\n}\n");
    assert_eq!(
        error.unwrap_err(),
        "Cannot read line 4 of this Smithy file."
    );
}

/// Smithy's converter names the parameter of a greedy label with or without its `+`.
#[test]
fn a_greedy_label_reads_the_same_from_smithy_and_openapi() {
    let string = json!({"target":"smithy.api#String","traits":{"smithy.api#required":{},"smithy.api#httpLabel":{}}});
    let model = json!({"smithy":"2.0","shapes":{
        "t#Harbor":{"type":"service","version":"1","operations":[{"target":"t#Moor"}]},
        "t#Moor":{"type":"operation","input":{"target":"t#MoorInput"},
            "traits":{"smithy.api#http":{"uri":"/{dock}/{berth+}","method":"POST"}}},
        "t#MoorInput":{"type":"structure","members":{"dock":string,"berth":string}}}});
    let openapi = |name: &str| {
        let row = |name: &str| json!({"name":name,"in":"path","required":true,"schema":{"type":"string"}});
        json!({"openapi":"3.0.2","info":{"title":"Harbor"},"paths":{"/{dock}/{berth+}":{"post":{
            "operationId":"Moor","parameters":[row("dock"), row(name)],"responses":{"200":{}}}}}})
    };
    for source in [model, openapi("berth+"), openapi("berth")] {
        let preview = parse(&source.to_string()).unwrap();
        assert_eq!(
            lines(&preview),
            ["Moor | POST {{baseUrl}}/{{dock}}/{{berth+}} | "]
        );
        let description = &preview.collections[0].requests[0].description;
        assert!(
            description.contains("{{berth+}} (string)")
                && description.contains("{{dock}} (string)")
        );
    }
}

#[test]
fn smithy_operations_without_a_route_are_named_not_invented() {
    let model = |more: &str| {
        format!(
            "$version: \"2\"\nnamespace t\nuse smithy.protocols#rpcv2Json\n@rpcv2Json\nservice Tides {{ version: \"1\" }}\noperation Echo {{}}\noperation Ebb {{}}\n{more}"
        )
    };
    assert_eq!(
        parse(&model("")).unwrap_err(),
        "Nothing to import: 2 Smithy operations without an HTTP binding (the http trait). The service speaks rpcv2Json. Mesa makes up no route for them."
    );
    let mixed = parse(&model(
        "@http(method: \"GET\", uri: \"/tides\")\noperation Flow {}\n",
    ))
    .unwrap();
    assert_eq!(lines(&mixed), ["Flow | GET {{baseUrl}}/tides | "]);
    assert_eq!(
        mixed.unsupported["Smithy operations without an HTTP binding"],
        2
    );
}

#[test]
fn asyncapi_2_and_3_take_the_other_side() {
    let two = parse(
        r##"asyncapi: 2.6.0
info: {title: Tides}
servers:
  broker: {url: "broker.test:9092", protocol: kafka}
  live: {url: "wss://live.test/{stage}", protocol: wss, variables: {stage: {default: v1}}}
  queue: {url: "queue.test", protocol: amqp}
channels:
  tide.levels:
    servers: [broker]
    publish: {operationId: sendLevel, message: {$ref: "#/components/messages/Level"}}
    subscribe: {operationId: readLevel, message: {$ref: "#/components/messages/Level"}}
  "ships/{shipId}":
    servers: [live]
    subscribe: {message: {payload: {type: string}}}
  jobs:
    servers: [queue]
    publish: {message: {payload: {type: string}}}
components:
  messages:
    Level: {payload: {type: object, required: [port], properties: {port: {type: string, maxLength: 9}, metres: {type: number}}}}
"##,
    )
    .unwrap();
    assert_eq!(
        lines(&two),
        [
            r#"sendLevel | POST kafka://broker.test:9092 | {"port":"example","metres":1}"#,
            "readLevel | POST kafka://broker.test:9092 | ",
            "subscribe ships/{shipId} | POST wss://live.test/v1/ships/{{shipId}} | ",
        ]
    );
    assert_eq!(two.unsupported["Channels of other protocols"], 1);
    let client = serde_json::to_value(&two.collections[0].requests[0].client).unwrap();
    assert_eq!(client["operation"], "Produce");
    assert_eq!(client["topic"], "tide.levels");
    let web = parse(
        r##"{"asyncapi":"3.0.0","info":{"title":"Tides"},
        "servers":{"web":{"url":"https://web.test","protocol":"http"}},
        "channels":{"tide/level":{"messages":{"Level":{"payload":{"type":"object","required":["port"],"properties":{"port":{"type":"string"}}}}}}},
        "operations":{"add":{"action":"receive","channel":{"$ref":"#/channels/tide~1level"}}}}"##,
    )
    .unwrap();
    assert_eq!(
        lines(&web),
        [r#"add | POST https://web.test/tide/level | {"port":"example"}"#]
    );
    let sent = &web.collections[0].requests[0].headers[0];
    assert_eq!(
        (&*sent.key, &*sent.value),
        ("Content-Type", "application/json")
    );
    let schema: serde_json::Value =
        serde_json::from_str(client["schema"].as_str().unwrap()).unwrap();
    assert_eq!(
        schema["properties"]["port"],
        serde_json::json!({"type":"string"})
    );

    let three = parse(
        r##"{"asyncapi":"3.0.0","info":{"title":"Tides"},
        "servers":{"live":{"host":"broker.test:1883","protocol":"mqtt"}},
        "channels":{"level":{"address":"tide/level","messages":{"Level":{"payload":{"type":"object","properties":{"metres":{"type":"number"}}},
            "examples":[{"payload":{"metres":2.5}}]}}}},
        "operations":{"onLevel":{"action":"receive","channel":{"$ref":"#/channels/level"}},
            "sendLevel":{"action":"send","channel":{"$ref":"#/channels/level"}}}}"##,
    )
    .unwrap();
    assert_eq!(
        lines(&three),
        [
            r#"onLevel | POST mqtt://broker.test:1883 | {"metres":2.5}"#,
            "sendLevel | POST mqtt://broker.test:1883 | ",
        ]
    );
}

#[test]
fn raml_takes_the_fields_of_every_parent() {
    let preview = parse(
        r#"#%RAML 1.0
title: Harbor
mediaType: []
baseUri: https://harbor.test
types:
  Named: {properties: {name: string}}
  Dated: {properties: {day: string}}
  Trip: {type: [Named, Dated], properties: {stops: integer}}
/trips: {post: {body: {application/json: Trip}}}
"#,
    )
    .unwrap();
    assert_eq!(
        lines(&preview),
        [
            r#"POST /trips | POST https://harbor.test/trips | {"name":"example","day":"example","stops":1}"#
        ]
    );
}

/// Each file is small and would grow without end.
#[test]
fn a_specification_cannot_expand_beyond_the_limit() {
    let long = "x".repeat(1 << 20);
    let many = "<<word>>".repeat(100);
    let raml = format!(
        "#%RAML 1.0\ntitle: Tide\ntraits:\n  wide: {{description: \"{many}\"}}\n/a:\n  get: {{is: [wide: {{word: {long}}}]}}\n"
    );
    let message = json!({"payload":{"type":"string"},"examples":[{"payload":long}]});
    let operations: serde_json::Map<_, _> = (0..100)
        .map(|n| {
            (
                n.to_string(),
                json!({"action":"receive","channel":{"$ref":"#/channels/c"}}),
            )
        })
        .collect();
    let asyncapi = json!({"asyncapi":"3.0.0","info":{"title":"Tide"},"operations":operations,
        "servers":{"s":{"protocol":"ws","host":"localhost"}},
        "channels":{"c":{"messages":{"m":message}}}});
    let mut shapes = serde_json::Map::new();
    shapes.insert(
        "t#Wide".into(),
        json!({"type":"structure","members":{long.clone():{"target":"smithy.api#String"}}}),
    );
    for n in 0..20 {
        shapes.insert(
            format!("t#Op{n}"),
            json!({"type":"operation","input":{"target":"t#Wide"},
            "traits":{"smithy.api#http":{"method":"POST","uri":format!("/{n}")}}}),
        );
    }
    let smithy = json!({"smithy":"2.0","shapes":shapes});
    for source in [raml, asyncapi.to_string(), smithy.to_string()] {
        let refused = parse(&source).err().unwrap_or_default();
        assert!(refused.contains("Split"), "{refused}");
    }
}

fn batch(files: &[(&str, &str)]) -> Vec<serde_json::Value> {
    let files: Vec<_> = files
        .iter()
        .map(|(file, text)| json!({"file":file,"text":text}))
        .collect();
    super::super::batch::preview(json!({"files":files}).to_string().as_bytes()).unwrap()
}

/// The requests of one file, and what the preview says about each of the others.
fn sent(rows: &[serde_json::Value], at: usize) -> Vec<String> {
    let preview: Import = serde_json::from_value(rows[at]["data"].clone()).unwrap();
    lines(&preview)
}

fn note(row: &serde_json::Value) -> String {
    let said = row["error"]
        .as_str()
        .or(row["data"]["warnings"][0].as_str());
    said.unwrap_or_default().to_owned()
}

#[test]
fn openapi_and_asyncapi_follow_the_files_chosen_with_them() {
    let rows = batch(&[
        (
            "harbor/api.yaml",
            "openapi: 3.1.0\ninfo: {title: Harbor}\npaths:\n  /ships: {$ref: paths/ships.yaml}\n  /tides:\n    get: {responses: {200: {$ref: '../outside.yaml#/ok'}}}\ncomponents: {schemas: {Port: {type: string}}}\n",
        ),
        (
            "harbor/paths/ships.yaml",
            "post:\n  requestBody: {content: {application/json: {schema: {$ref: '../types/ship.json#/Ship'}}}}\n",
        ),
        // It refers to itself, back to the first file and to a loop.
        (
            "harbor/types/ship.json",
            r##"{"Ship":{"type":"object","properties":{"name":{"$ref":"#/Name"},"port":{"$ref":"../api.yaml#/components/schemas/Port"}}},"Name":{"type":"string"},"Loop":{"$ref":"#/Loop"}}"##,
        ),
        ("harbor/spare.yaml", "post: {}"),
        (
            "tides/live.yaml",
            "asyncapi: 2.6.0\ninfo: {title: Tides}\nservers: {live: {url: 'wss://live.test', protocol: ws}}\nchannels: {level: {publish: {message: {$ref: level.yaml}}}}\n",
        ),
        (
            "tides/level.yaml",
            "payload: {type: object, properties: {metres: {type: number}}}\n",
        ),
    ]);
    assert_eq!(
        sent(&rows, 0),
        [
            r#"POST /ships | POST {{baseUrl}}/ships | {"name":"example","port":"example"}"#,
            "GET /tides | GET {{baseUrl}}/tides | ",
        ]
    );
    assert_eq!(
        sent(&rows, 4),
        [r#"publish level | POST wss://live.test/level | {"metres":1}"#]
    );
    assert_eq!(note(&rows[1]), "Read as part of harbor/api.yaml.");
    assert_eq!(note(&rows[2]), "Read as part of harbor/paths/ships.yaml.");
    assert_eq!(note(&rows[5]), "Read as part of tides/live.yaml.");
    assert!(rows[3]["error"].is_string());
}

#[test]
fn a_linked_file_that_does_not_parse_keeps_its_error() {
    let rows = batch(&[
        (
            "api.yaml",
            "openapi: 3.1.0\ninfo: {title: Harbor}\npaths:\n  /ships: {$ref: ships.yaml}\n  /tides: {get: {}}\n",
        ),
        ("ships.yaml", "get: {summary: [}\n"),
    ]);
    assert_eq!(sent(&rows, 0), ["GET /tides | GET {{baseUrl}}/tides | "]);
    assert!(!note(&rows[0]).is_empty());
    assert!(rows[1]["error"].is_string(), "{}", rows[1]);
}

#[test]
fn raml_takes_its_includes_and_libraries() {
    let rows = batch(&[
        (
            "api.raml",
            "#%RAML 1.0\ntitle: Harbor\nmediaType: application/json\nbaseUri: https://harbor.test\nuses: {fleet: libs/fleet.raml}\n/ships:\n  type: {fleet.listed: {noun: ship}}\n  is: [fleet.paged]\n  get:\n  post:\n    body: {type: fleet.Ship}\n  /moor:\n    post: {body: {type: fleet.Berth, example: !include examples/berth.json}}\n    put: {body: {type: fleet.Berth}}\n/gone: {post: {body: {type: !include missing.raml}}}\n",
        ),
        (
            "libs/fleet.raml",
            "#%RAML 1.0 Library\nuses: {ports: ports.raml}\ntypes:\n  Ship: {type: Hull, properties: {home: ports.Port, crew: 'Name[]'}}\n  Hull: {properties: {size: integer}}\n  Name: string\n  Berth: !include berth.raml\ntraits:\n  paged: {queryParameters: {limit: integer}}\nresourceTypes:\n  listed: {get?: {description: \"Every <<noun>>\"}}\n",
        ),
        (
            "libs/ports.raml",
            "#%RAML 1.0 Library\ntypes: {Port: {properties: {dock: string}}}\n",
        ),
        (
            "libs/berth.raml",
            // It uses the library that includes it, by another name.
            "#%RAML 1.0 DataType\nuses: {own: fleet.raml}\nproperties: {number: integer, holds: own.Hull}\n",
        ),
        ("examples/berth.json", r#"{"number":7}"#),
    ]);
    assert_eq!(
        sent(&rows, 0),
        [
            "GET /ships | GET https://harbor.test/ships?limit={{limit}} | ",
            r#"POST /ships | POST https://harbor.test/ships?limit={{limit}} | {"size":1,"home":{"dock":"example"},"crew":["example"]}"#,
            r#"POST /ships/moor | POST https://harbor.test/ships/moor | {"number":7}"#,
            r#"PUT /ships/moor | PUT https://harbor.test/ships/moor | {"number":1,"holds":{"size":1}}"#,
            "POST /gone | POST https://harbor.test/gone | ",
        ]
    );
    assert!(
        rows[0]["data"]["collections"][0]["requests"][0]["description"]
            .as_str()
            .unwrap()
            .contains("Every ship")
    );
    assert!(
        note(&rows[0]).contains("not in this import"),
        "{}",
        rows[0]["data"]["warnings"]
    );
    assert!(
        rows[1..]
            .iter()
            .all(|row| note(row).starts_with("Read as part of ")),
        "{rows:?}"
    );
}

#[test]
fn smithy_files_of_one_namespace_are_one_model() {
    let shapes = "$version: \"2\"\nnamespace harbor.types\nstructure Ship { name: String }\n";
    let rows = batch(&[
        ("model/types.smithy", shapes),
        (
            "model/ships.smithy",
            "$version: \"2\"\nnamespace harbor\nuse harbor.types#Ship\n@http(method: \"PUT\", uri: \"/ships/{id}\")\noperation PutShip { input := { @required @httpLabel id: String, @httpPayload ship: Ship } }\n",
        ),
        (
            "model/main.smithy",
            "$version: \"2\"\nnamespace harbor\n@title(\"Harbor\")\nservice Harbor { version: \"1\", operations: [PutShip] }\n",
        ),
        (
            "other.smithy",
            "$version: \"2\"\nnamespace tides\n@http(method: \"GET\", uri: \"/tides\")\noperation Tides {}\n",
        ),
    ]);
    assert_eq!(
        sent(&rows, 2),
        [r#"PutShip | PUT {{baseUrl}}/ships/{{id}} | {"name":"example"}"#]
    );
    assert_eq!(rows[2]["data"]["collections"][0]["name"], "Harbor");
    assert_eq!(note(&rows[0]), "Read as part of model/main.smithy.");
    assert_eq!(note(&rows[1]), "Read as part of model/main.smithy.");
    assert_eq!(sent(&rows, 3), ["Tides | GET {{baseUrl}}/tides | "]);
    // The same shape twice is two models, not one.
    let twice = batch(&[("a.smithy", shapes), ("b.smithy", shapes)]);
    assert!(twice.iter().all(|row| row["error"].is_string()));
}
