//! The requests a Codex app-server waits on Mesa for, read off their JSON-RPC lines: the card a person
//! is shown for each (sessions/host/structured.rs), the result each answer is, and what Mesa declines
//! by itself, so no turn waits on a request nobody sees.

use serde_json::{Map, Value, json};

use crate::agents::reading::prompt_readers::MOST_CHOICES;

const COMMAND: &str = "item/commandExecution/requestApproval";
const FILE: &str = "item/fileChange/requestApproval";
const PERMISSIONS: &str = "item/permissions/requestApproval";
const QUESTION: &str = "item/tool/requestUserInput";
const FORM: &str = "mcpServer/elicitation/request";

/// What a person is asked.
#[derive(Debug, Default)]
pub(crate) struct Card {
    /// The permission's tool; none for a question.
    pub tool: Option<&'static str>,
    pub about: Option<String>,
    /// A question's, as Claude Code's AskUserQuestion has it.
    pub questions: Vec<Value>,
    /// What "Allow always" remembers, when the request offers it.
    pub always: Option<String>,
    /// A question that takes one of its answers only, or can be declined.
    pub fixed: bool,
    pub declines: bool,
}

/// A request read: a card, or the message that answers it at once and why, for the chat.
#[derive(Debug)]
pub(crate) enum Asked {
    Card(Card),
    Refused(Value, String),
}

fn text(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty())
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

/// Request `raw`'s id as the journal and the host's socket name it.
pub(crate) fn id(raw: &Value) -> Option<String> {
    text(&raw["method"])?;
    match &raw["id"] {
        id @ (Value::String(_) | Value::Number(_)) => {
            let key = codex_appserver_events::port::request_key(id.clone()).ok()?;
            key.as_str().map(str::to_owned)
        }
        _ => None,
    }
}

/// Whether Codex's own PermissionRequest hook says that `raw` asks: it does for a command, a file
/// change and an MCP tool's approval, which comes as a form.
pub(crate) fn hooked(raw: &Value) -> bool {
    let method = raw["method"].as_str().unwrap_or_default();
    [COMMAND, FILE].contains(&method)
        || (method == FORM && raw["params"]["_meta"]["codex_approval_kind"].is_string())
}

/// What the line `raw` asks; none for one that is no request.
pub(crate) fn read(raw: &Value) -> Option<Asked> {
    id(raw)?;
    let method = text(&raw["method"])?;
    let p = &raw["params"];
    let about = || {
        text(&p["command"])
            .or(text(&p["reason"]))
            .map(str::to_owned)
    };
    let card = match method {
        COMMAND | FILE => Card {
            tool: Some(if method == COMMAND {
                "Command"
            } else {
                "File change"
            }),
            about: about(),
            always: remembered(p).map(|(_, what)| what),
            ..Card::default()
        },
        PERMISSIONS => {
            let access = access(&p["permissions"]);
            Card {
                tool: Some("Permissions"),
                about: Some(match text(&p["reason"]) {
                    Some(reason) => format!("{reason} ({access})"),
                    None => access,
                }),
                always: Some("Codex keeps this access until the session ends.".into()),
                ..Card::default()
            }
        }
        QUESTION => {
            // The journal and the receipt keep an answer as it is typed.
            if list(&p["questions"]).any(|q| q["isSecret"] == true) {
                let why = "Mesa declined Codex's question: it asks for a secret, which Mesa would keep in the chat. Give it to the tool that needs it yourself.";
                let reply = result(raw, json!({"answers": {}}));
                return Some(Asked::Refused(reply, why.into()));
            }
            let questions = list(&p["questions"]).zip(wordings(p)).map(|(q, asked)| {
                json!({"question": asked, "header": q["header"], "options": list(&q["options"]).collect::<Vec<_>>()})
            });
            Card {
                questions: questions.collect(),
                ..Card::default()
            }
        }
        FORM => match form(p) {
            Some(card) => card,
            None => {
                let server = text(&p["serverName"]).unwrap_or("An MCP server");
                let asked = text(&p["message"])
                    .or(text(&p["title"]))
                    .unwrap_or("no words");
                let why = format!(
                    "Mesa declined a request from {server}, whose form Chat cannot show: {asked}"
                );
                let reply = result(raw, json!({"action": "decline", "content": null}));
                return Some(Asked::Refused(reply, why));
            }
        },
        _ => {
            let why = format!("Mesa does not answer Codex's request {method}.");
            let error = json!({"code": -32601, "message": why});
            return Some(Asked::Refused(
                json!({"id": raw["id"], "error": error}),
                why,
            ));
        }
    };
    Some(Asked::Card(card))
}

/// The question an agentMessage item of `raw` asks with no request to answer, and its id: what is
/// answered is the next message.
pub(crate) fn asked_in_message(raw: &Value) -> Option<(String, Card)> {
    let item = &raw["params"]["item"];
    if raw["method"] != "item/completed" || item["delivery"] != "async" {
        return None;
    }
    let question = |q: &Value| {
        let options: Vec<Value> = list(&q["options"]).map(|o| json!({"label": o})).collect();
        json!({"question": q["title"], "options": options})
    };
    let questions: Vec<Value> = list(&item["questions"]).map(question).collect();
    let id = text(&item["id"]).filter(|_| !questions.is_empty())?;
    let card = Card {
        questions,
        ..Card::default()
    };
    Some((id.to_owned(), card))
}

fn result(raw: &Value, result: Value) -> Value {
    json!({"id": raw["id"], "result": result})
}

/// The message that allows request `raw`, for good when `always`; a question's answers are in
/// `input`, as AskUserQuestion gives them back.
pub(crate) fn accept(raw: &Value, input: &Value, always: bool) -> Value {
    let p = &raw["params"];
    let answered = |question: &str| input["answers"][question].as_str().unwrap_or_default();
    let given = match raw["method"].as_str().unwrap_or_default() {
        PERMISSIONS => {
            let scope = if always { "session" } else { "turn" };
            json!({"permissions": p["permissions"], "scope": scope})
        }
        QUESTION => json!({"answers": answers(p, answered)}),
        FORM => {
            let mut given =
                json!({"action": "accept", "content": filled(p, answered(&question(p)))});
            if let Some((how, _)) = persists(p).filter(|_| always) {
                given["_meta"] = json!({"persist": how});
            }
            given
        }
        _ => {
            let remembered = remembered(p).filter(|_| always);
            let decision = remembered.map_or(json!("accept"), |(decision, _)| decision);
            json!({"decision": decision})
        }
    };
    result(raw, given)
}

/// The message that denies request `raw`, and whether `why` is in it.
pub(crate) fn decline(raw: &Value, why: &str) -> (Value, bool) {
    let p = &raw["params"];
    let (given, heard) = match raw["method"].as_str().unwrap_or_default() {
        PERMISSIONS => (json!({"permissions": {}, "scope": "turn"}), false),
        QUESTION => (json!({"answers": answers(p, |_| why)}), true),
        FORM => (json!({"action": "decline", "content": null}), false),
        _ => (json!({"decision": "decline"}), false),
    };
    (result(raw, given), heard)
}

/// What each question of `p` is asked as: answers come back by it, so one asked twice is numbered.
fn wordings(p: &Value) -> Vec<String> {
    let mut asked: Vec<String> = Vec::new();
    for q in list(&p["questions"]) {
        let words = q["question"].as_str().unwrap_or_default();
        let mut unique = words.to_owned();
        let mut at = 2;
        while asked.contains(&unique) {
            unique = format!("{words} ({at})");
            at += 1;
        }
        asked.push(unique);
    }
    asked
}

/// Each question's answer by its id, `answer` told what it is asked as.
fn answers<'a>(p: &Value, answer: impl Fn(&str) -> &'a str) -> Map<String, Value> {
    list(&p["questions"])
        .zip(wordings(p))
        .filter_map(|(q, asked)| {
            Some((
                text(&q["id"])?.to_owned(),
                json!({"answers": [answer(&asked)]}),
            ))
        })
        .collect()
}

/// The decision of approval `p` that Codex remembers, the narrower first, and what it remembers; none
/// when it offers none.
fn remembered(p: &Value) -> Option<(Value, String)> {
    let offered =
        |found: &dyn Fn(&Value) -> bool| list(&p["availableDecisions"]).find(|d| found(d));
    if let Some(session) = offered(&|d| d == "acceptForSession") {
        let what = "Codex does not ask for this again in this session.";
        return Some((session.clone(), what.into()));
    }
    let rule = |d: &Value| {
        let words = list(&d["acceptWithExecpolicyAmendment"]["execpolicy_amendment"]);
        let words: Vec<&str> = words.filter_map(Value::as_str).collect();
        words.join(" ")
    };
    let amendment = offered(&|d| !rule(d).is_empty())?;
    let what = format!(
        "Codex stops asking for commands that start with `{}`, in every session.",
        rule(amendment)
    );
    Some((amendment.clone(), what))
}

/// The access a permission profile asks for, in words.
fn access(asked: &Value) -> String {
    let mut words = Vec::new();
    if asked["network"]["enabled"] == true {
        words.push("network".to_owned());
    }
    let files = &asked["fileSystem"];
    for entry in list(&files["entries"]) {
        let path = &entry["path"];
        let place = [
            &path["path"],
            &path["pattern"],
            &path["value"]["path"],
            &path["value"]["kind"],
        ];
        let place = place.into_iter().find_map(text).unwrap_or("files");
        words.push(format!(
            "{} {place}",
            text(&entry["access"]).unwrap_or("use")
        ));
    }
    for how in ["read", "write"] {
        // Codex gives both the old lists and the entries they became.
        for place in list(&files[how]).filter_map(Value::as_str) {
            let said = format!("{how} {place}");
            if !words.contains(&said) {
                words.push(said);
            }
        }
    }
    if words.is_empty() {
        return "more access".into();
    }
    words.join(", ")
}

/// The one field form `p` asks for: its name and schema. None in a form with no field or several.
fn field(p: &Value) -> Option<(&String, &Value)> {
    let fields = p["requestedSchema"]["properties"].as_object()?;
    fields.iter().next().filter(|_| fields.len() == 1)
}

/// What a field offers, each answer's words and value: none for text; `None` for a field a card
/// cannot ask for.
fn choices(schema: &Value) -> Option<Vec<(String, Value)>> {
    let own = |v: &Value| v.as_str().map(str::to_owned);
    if schema["oneOf"].is_array() {
        let titled = |o: &Value| Some((own(&o["title"])?, o["const"].clone()));
        return list(&schema["oneOf"]).map(titled).collect();
    }
    if schema["enum"].is_array() {
        let named = |(at, value): (usize, &Value)| {
            let name = own(&schema["enumNames"][at]).or(own(value))?;
            Some((name, value.clone()))
        };
        return list(&schema["enum"]).enumerate().map(named).collect();
    }
    match schema["type"].as_str()? {
        "boolean" => Some(vec![
            ("Yes".into(), json!(true)),
            ("No".into(), json!(false)),
        ]),
        "string" => Some(Vec::new()),
        _ => None,
    }
}

/// The question a form's card asks.
fn question(p: &Value) -> String {
    let said = [&p["serverName"], &p["message"]].map(|v| text(v).unwrap_or_default());
    let named = field(p).and_then(|(_, f)| text(&f["title"]).or(text(&f["description"])));
    let [server, message] = said;
    match named {
        Some(name) if name != message => format!("{server}: {message} ({name})"),
        _ => format!("{server}: {message}"),
    }
}

/// How long Codex can keep the approval of an MCP tool that form `p` asks for, the shorter first, and
/// what it remembers; none for a form of the server's own.
fn persists(p: &Value) -> Option<(&'static str, &'static str)> {
    let meta = &p["_meta"];
    let offered = |how: &str| meta["persist"] == how || list(&meta["persist"]).any(|h| h == how);
    let ways = [
        (
            "session",
            "Codex does not ask for this tool again in this session.",
        ),
        (
            "always",
            "Codex does not ask for this tool again, in any session.",
        ),
    ];
    let tool = meta["codex_approval_kind"].is_string();
    ways.into_iter().find(|(how, _)| tool && offered(how))
}

/// An MCP server's form as a card: one with no field is a permission, one with a single field a
/// question; none for any other.
fn form(p: &Value) -> Option<Card> {
    if !["form", "openai/form", "openaiForm"].contains(&p["mode"].as_str()?) {
        return None;
    }
    if p["requestedSchema"]["properties"].as_object()?.is_empty() {
        return Some(Card {
            tool: Some("MCP server"),
            about: Some(question(p)),
            always: persists(p).map(|(_, what)| what.to_owned()),
            ..Card::default()
        });
    }
    let choices = choices(field(p)?.1)?;
    if choices.len() > MOST_CHOICES {
        return None;
    }
    let options: Vec<Value> = choices.iter().map(|c| json!({"label": c.0})).collect();
    Some(Card {
        fixed: !options.is_empty(),
        questions: vec![json!({"question": question(p), "options": options})],
        declines: true,
        ..Card::default()
    })
}

/// Form `p` filled in with `answer`.
fn filled(p: &Value, answer: &str) -> Value {
    let Some((name, schema)) = field(p) else {
        return json!({});
    };
    let chosen = choices(schema)
        .into_iter()
        .flatten()
        .find(|c| c.0 == answer);
    let mut content = Map::new();
    content.insert(name.clone(), chosen.map_or(json!(answer), |c| c.1));
    Value::Object(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, params: Value) -> Value {
        json!({"id": 7, "method": method, "params": params})
    }

    fn card(raw: &Value) -> Card {
        match read(raw) {
            Some(Asked::Card(card)) => card,
            other => panic!("no card: {other:?}"),
        }
    }

    #[test]
    fn allow_always_is_offered_only_as_codex_offers_it() {
        let amendment = json!({"acceptWithExecpolicyAmendment": {"execpolicy_amendment": ["touch", "tide.txt"]}});
        let asked = |decisions: Value| {
            request(
                COMMAND,
                json!({"command": "touch tide.txt", "availableDecisions": decisions}),
            )
        };
        let rule = asked(json!(["accept", amendment, "cancel"]));
        assert!(
            card(&rule)
                .always
                .unwrap()
                .contains("`touch tide.txt`, in every session")
        );
        assert_eq!(
            accept(&rule, &json!({}), true)["result"]["decision"],
            amendment
        );
        assert_eq!(
            accept(&rule, &json!({}), false)["result"]["decision"],
            "accept"
        );
        let session = asked(json!(["accept", amendment, "acceptForSession"]));
        assert_eq!(
            accept(&session, &json!({}), true)["result"]["decision"],
            "acceptForSession"
        );
        for none in [json!(null), json!(["accept", "decline"])] {
            let raw = asked(none);
            assert!(card(&raw).always.is_none());
            assert_eq!(
                accept(&raw, &json!({}), true)["result"]["decision"],
                "accept"
            );
        }
        assert_eq!(
            decline(&rule, "no"),
            (json!({"id": 7, "result": {"decision": "decline"}}), false)
        );
    }

    #[test]
    fn a_question_is_answered_by_its_id() {
        let raw = request(
            QUESTION,
            json!({"questions": [{"id": "boat", "header": "Boat", "question": "Which boat?", "options": [{"label": "Tern", "description": "Small"}]}]}),
        );
        assert_eq!(card(&raw).questions[0]["options"][0]["label"], "Tern");
        let said = accept(&raw, &json!({"answers": {"Which boat?": "Tern"}}), false);
        assert_eq!(
            said,
            json!({"id": 7, "result": {"answers": {"boat": {"answers": ["Tern"]}}}})
        );
        let twice = request(
            QUESTION,
            json!({"questions": [{"id": "a", "question": "Which port?"}, {"id": "b", "question": "Which port?"}]}),
        );
        let said = accept(
            &twice,
            &json!({"answers": {"Which port?": "North", "Which port? (2)": "South"}}),
            false,
        );
        assert_eq!(said["result"]["answers"]["b"]["answers"], json!(["South"]));
        let (said, heard) = decline(&raw, "Neither");
        assert_eq!(
            said["result"]["answers"]["boat"]["answers"],
            json!(["Neither"])
        );
        assert!(heard);
        let secret = request(
            QUESTION,
            json!({"questions": [{"id": "k", "question": "Key?", "isSecret": true}]}),
        );
        assert!(matches!(read(&secret), Some(Asked::Refused(..))));
    }

    #[test]
    fn a_question_in_a_message_has_the_items_id() {
        let raw = json!({"method": "item/completed", "params": {"item": {"type": "agentMessage", "id": "m1", "text": "Which boat?", "delivery": "async", "questions": [{"title": "Which boat?", "options": ["Tern", "Plover"]}]}}});
        let (id, card) = asked_in_message(&raw).unwrap();
        assert_eq!(
            (id.as_str(), &card.questions[0]["options"][1]["label"]),
            ("m1", &json!("Plover"))
        );
        let plain = json!({"method": "item/completed", "params": {"item": {"type": "agentMessage", "id": "m2", "questions": null}}});
        assert!(asked_in_message(&plain).is_none());
    }

    #[test]
    fn more_access_is_for_the_turn_or_the_session() {
        let asked = json!({"network": {"enabled": true}, "fileSystem": {"write": ["/srv/reef"], "entries": [{"access": "write", "path": {"type": "path", "path": "/srv/reef"}}]}});
        let raw = request(
            PERMISSIONS,
            json!({"reason": "Fetch the tides", "permissions": asked}),
        );
        assert_eq!(
            card(&raw).about.unwrap(),
            "Fetch the tides (network, write /srv/reef)"
        );
        let turn = accept(&raw, &json!({}), false);
        assert_eq!(
            turn["result"],
            json!({"permissions": asked, "scope": "turn"})
        );
        assert_eq!(accept(&raw, &json!({}), true)["result"]["scope"], "session");
        assert_eq!(decline(&raw, "").0["result"]["permissions"], json!({}));
    }

    #[test]
    fn a_simple_form_is_a_card_and_another_is_declined() {
        let form = |fields: Value| {
            request(
                FORM,
                json!({"mode": "form", "serverName": "harbour", "message": "Pick one", "requestedSchema": {"type": "object", "properties": fields}}),
            )
        };
        let berth = form(
            json!({"berth": {"type": "string", "title": "Berth", "oneOf": [{"const": "b1", "title": "North"}]}}),
        );
        let asked = card(&berth);
        assert!(asked.fixed && asked.declines);
        assert_eq!(asked.questions[0]["question"], "harbour: Pick one (Berth)");
        let said = accept(
            &berth,
            &json!({"answers": {"harbour: Pick one (Berth)": "North"}}),
            false,
        );
        assert_eq!(
            said["result"],
            json!({"action": "accept", "content": {"berth": "b1"}})
        );
        assert_eq!(card(&form(json!({}))).tool, Some("MCP server"));
        let two = form(json!({"a": {"type": "string"}, "b": {"type": "string"}}));
        let Some(Asked::Refused(said, why)) = read(&two) else {
            panic!("a form of two fields has a card");
        };
        assert_eq!(said["result"]["action"], "decline");
        assert!(why.contains("harbour") && why.contains("Pick one"), "{why}");
    }

    #[test]
    fn an_mcp_tools_approval_is_kept_as_codex_offers_it() {
        let asked = |meta: Value| {
            request(
                FORM,
                json!({"mode": "form", "serverName": "harbour", "message": "Ring the bell?", "_meta": meta, "requestedSchema": {"type": "object", "properties": {}}}),
            )
        };
        let both = asked(
            json!({"codex_approval_kind": "mcp_tool_call", "persist": ["session", "always"]}),
        );
        assert!(card(&both).always.unwrap().contains("in this session"));
        let kept = accept(&both, &json!({}), true);
        assert_eq!(kept["result"]["_meta"], json!({"persist": "session"}));
        assert!(accept(&both, &json!({}), false)["result"]["_meta"].is_null());
        let ever = asked(json!({"codex_approval_kind": "mcp_tool_call", "persist": "always"}));
        let kept = accept(&ever, &json!({}), true);
        assert_eq!(kept["result"]["_meta"]["persist"], "always");
        assert!(card(&asked(json!({"persist": "always"}))).always.is_none());
    }

    #[test]
    fn a_request_mesa_does_not_know_is_answered_with_an_error() {
        let Some(Asked::Refused(said, _)) = read(&request("item/tool/call", json!({}))) else {
            panic!("it has a card");
        };
        assert_eq!(
            (&said["id"], &said["error"]["code"]),
            (&json!(7), &json!(-32601))
        );
        assert!(read(&json!({"method": "turn/started", "params": {}})).is_none());
    }
}
