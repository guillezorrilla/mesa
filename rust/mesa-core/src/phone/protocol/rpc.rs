//! packages/core/src/phone/protocol/rpc.ts `phoneCall` and the calls of bots.ts, changes.ts, crew.ts,
//! inbox.ts, usage.ts, pushes.ts, steer.ts, prs.ts, terminal.ts, steps.ts and start.ts: which calls
//! a phone's request may name, checked as zod's discriminated union checks them. A request whose
//! call does not check is no message (openMessage's `unreadable`), so it is never answered.

use serde_json::{Map, Value};

/// One field's schema.
#[derive(Clone, Copy)]
enum F {
    /// `z.string()` with `.min` and `.max` on its UTF-16 length.
    Str(usize, usize),
    /// `z.number().int()` between the two, inclusive.
    Int(f64, f64),
    Bool,
    Enum(&'static [&'static str]),
    /// terminal.ts `keys`: 1 to 16 keys a terminal takes.
    Keys,
    /// pushes.ts `phonePushes.partial()`.
    Pushes,
    /// rpc.ts `answers`: 1 to 20 answers to a prompt's questions.
    Answers,
    ExtraImages,
}

const ANY: F = F::Str(0, usize::MAX);
const SOME: F = F::Str(1, usize::MAX);
const NAT: F = F::Int(0.0, MAX_SAFE);
const MAX_SAFE: f64 = 9_007_199_254_740_991.0;
const REPLIES: F = F::Int(1.0, 20.0);
const NUMBER: F = F::Int(1.0, MAX_SAFE);
const TEXT_MAX: usize = 20_000;
/// bots.ts `key`: names one send, so the same one asked again is not done again.
const KEY: F = F::Str(16, 64);

/// (field, schema, optional)
type Fields = &'static [(&'static str, F, bool)];

const ID: Fields = &[("id", ANY, false)];
const NONE: Fields = &[];
const PR: Fields = &[("project", ANY, false), ("number", NUMBER, false)];

/// Each method's fields past `method`, in its schema's order.
const CALLS: &[(&str, Fields)] = &[
    ("sessions", NONE),
    ("session", &[("id", ANY, false), ("replies", REPLIES, true)]),
    ("settings", ID),
    (
        "restart-model",
        &[
            ("id", ANY, false),
            ("model", F::Str(1, 200), false),
            ("since", F::Str(1, 64), false),
        ],
    ),
    (
        "set-settings",
        &[
            ("id", ANY, false),
            ("model", F::Str(1, 200), true),
            ("effort", F::Str(1, 64), true),
        ],
    ),
    (
        "chat-search",
        &[
            ("id", ANY, false),
            ("query", F::Str(1, 200), false),
            ("before", NUMBER, true),
            ("offset", NUMBER, true),
        ],
    ),
    (
        "watch",
        &[
            ("id", ANY, false),
            ("replies", REPLIES, true),
            ("stream", F::Bool, true),
        ],
    ),
    ("unwatch", ID),
    ("mark", &[("id", ANY, false), ("unread", F::Bool, false)]),
    (
        "prompt",
        &[("id", ANY, false), ("questions", F::Bool, true)],
    ),
    (
        "answer",
        &[
            ("id", ANY, false),
            ("prompt", ANY, false),
            ("option", ANY, true),
            ("text", F::Str(0, 4000), true),
            ("answers", F::Answers, true),
        ],
    ),
    ("automations", NONE),
    (
        "automation-set",
        &[
            ("name", F::Str(1, 80), false),
            ("revision", F::Str(64, 64), false),
            ("enabled", F::Bool, false),
        ],
    ),
    (
        "automation-run",
        &[
            ("name", F::Str(1, 80), false),
            ("revision", F::Str(64, 64), false),
            ("yes", F::Bool, true),
        ],
    ),
    ("crew", ID),
    ("bots", NONE),
    ("bot-chats", &[("bot", ANY, false)]),
    ("bot-item", ID),
    (
        "bot-start",
        &[
            ("bot", ANY, false),
            ("text", F::Str(1, TEXT_MAX), false),
            ("separate", F::Bool, false),
            ("yes", F::Bool, true),
            ("key", KEY, false),
        ],
    ),
    (
        "bot-answer",
        &[
            ("id", ANY, false),
            ("need", SOME, false),
            ("text", F::Str(1, 4000), false),
            ("yes", F::Bool, true),
            ("key", KEY, false),
        ],
    ),
    (
        "bot-comment",
        &[
            ("id", ANY, false),
            ("text", F::Str(1, 4000), false),
            ("yes", F::Bool, true),
            ("key", KEY, false),
        ],
    ),
    (
        "bot-pause",
        &[("bot", ANY, false), ("paused", F::Bool, false)],
    ),
    ("bot-schedule", &[("bot", ANY, false)]),
    ("bot-memory", &[("bot", ANY, false)]),
    ("bot-group", ID),
    (
        "bot-group-post",
        &[
            ("id", ANY, false),
            ("text", F::Str(1, 8000), false),
            ("to", F::Str(1, 400), true),
            ("key", KEY, false),
        ],
    ),
    ("bot-group-stop", &[("id", ANY, false), ("bot", SOME, true)]),
    ("gates", NONE),
    ("gate", ID),
    ("resolve", &[("id", ANY, false), ("option", ANY, false)]),
    ("merge", ID),
    ("inbox", NONE),
    ("noticeRead", ID),
    ("noticesRead", NONE),
    ("usage", NONE),
    ("pushes", &[("set", F::Pushes, true)]),
    (
        "send",
        &[
            ("id", ANY, false),
            ("text", F::Str(0, TEXT_MAX), false),
            ("yes", F::Bool, true),
            ("image", F::Str(0, 560_000), true),
            ("extraImages", F::ExtraImages, true),
        ],
    ),
    ("unqueue", &[("id", ANY, false), ("message", ANY, false)]),
    (
        "act",
        &[
            ("id", ANY, false),
            (
                "action",
                F::Enum(&[
                    "stop",
                    "resume",
                    "fork",
                    "handoff",
                    "rename",
                    "archive",
                    "unarchive",
                ]),
                false,
            ),
            ("text", F::Str(0, TEXT_MAX), true),
        ],
    ),
    ("prompts", NONE),
    ("changes", ID),
    (
        "diff",
        &[
            ("id", ANY, false),
            ("path", ANY, false),
            ("rev", ANY, false),
            ("from", NAT, false),
        ],
    ),
    (
        "note",
        &[
            ("id", ANY, false),
            ("path", ANY, false),
            ("line", NAT, false),
            ("end", NAT, false),
            ("text", SOME, false),
        ],
    ),
    (
        "quote",
        &[
            ("id", ANY, false),
            ("revision", ANY, false),
            ("passage", SOME, false),
            ("comment", SOME, false),
        ],
    ),
    ("status", ID),
    (
        "stage",
        &[
            ("id", ANY, false),
            ("path", ANY, false),
            ("staged", F::Bool, false),
        ],
    ),
    ("message", ID),
    ("commit", &[("id", ANY, false), ("message", SOME, false)]),
    (
        "sync",
        &[
            ("id", ANY, false),
            ("action", F::Enum(&["push", "pull"]), false),
        ],
    ),
    ("branches", ID),
    ("switch", &[("id", ANY, false), ("name", SOME, false)]),
    ("files", ID),
    (
        "search",
        &[
            ("id", ANY, false),
            ("query", SOME, false),
            ("mode", F::Enum(&["name", "content"]), false),
        ],
    ),
    ("file", &[("id", ANY, false), ("path", ANY, false)]),
    (
        "write",
        &[
            ("id", ANY, false),
            ("path", ANY, false),
            ("text", F::Str(0, 200 * 1024), false),
            ("revision", ANY, false),
        ],
    ),
    ("prs", NONE),
    ("pr", PR),
    ("prChanges", PR),
    (
        "prDiff",
        &[
            ("project", ANY, false),
            ("number", NUMBER, false),
            ("path", ANY, false),
            ("rev", ANY, false),
            ("from", NAT, false),
        ],
    ),
    (
        "prStart",
        &[
            ("project", ANY, false),
            ("number", NUMBER, false),
            ("post", F::Bool, false),
        ],
    ),
    (
        "prDiscard",
        &[
            ("project", ANY, false),
            ("number", NUMBER, false),
            ("draft", ANY, false),
        ],
    ),
    (
        "prReply",
        &[
            ("project", ANY, false),
            ("number", NUMBER, false),
            ("thread", ANY, false),
            ("text", F::Str(1, 4000), false),
        ],
    ),
    (
        "prResolve",
        &[
            ("project", ANY, false),
            ("number", NUMBER, false),
            ("thread", ANY, false),
            ("resolved", F::Bool, false),
        ],
    ),
    (
        "prMerge",
        &[
            ("project", ANY, false),
            ("number", NUMBER, false),
            ("how", F::Enum(&["squash", "merge", "rebase"]), false),
            ("confirm", F::Bool, false),
        ],
    ),
    ("prSend", PR),
    ("output", ID),
    (
        "screen",
        &[
            ("id", ANY, false),
            ("cols", F::Int(1.0, 1000.0), false),
            ("rows", F::Int(1.0, 1000.0), false),
        ],
    ),
    ("keys", &[("id", ANY, false), ("keys", F::Keys, false)]),
    ("step", &[("id", ANY, false), ("step", ANY, false)]),
    ("projects", NONE),
    ("worktrees", &[("project", ANY, false)]),
    (
        "start",
        &[
            ("project", ANY, false),
            ("goal", F::Str(0, 20_000), false),
            ("agent", F::Enum(&["claude", "codex", "antigravity"]), true),
            (
                "place",
                F::Enum(&["checkout", "worktree", "existing"]),
                false,
            ),
            ("branch", ANY, true),
            ("checkout", ANY, true),
            ("after", ANY, true),
            ("from", ANY, true),
            ("yes", F::Bool, true),
        ],
    ),
    ("tickets", &[("project", ANY, false)]),
    ("ticket", &[("id", ANY, false), ("site", ANY, true)]),
    ("assign", &[("id", ANY, false), ("site", ANY, true)]),
    ("history", &[("query", F::Str(0, 200), true)]),
    ("adopt", &[("project", ANY, false), ("id", ANY, false)]),
];

/// `.length` of a JavaScript string.
pub fn js_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `z.number().int()`: a safe integer.
pub fn int_in(value: &Value, min: f64, max: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|n| n.fract() == 0.0 && n.abs() <= MAX_SAFE && n >= min && n <= max)
}

fn checks(value: &Value, schema: F) -> Option<Value> {
    match schema {
        F::Str(min, max) => {
            let text = value.as_str()?;
            (min..=max).contains(&js_len(text)).then(|| value.clone())
        }
        F::Int(min, max) => int_in(value, min, max).then(|| value.clone()),
        F::Bool => value.is_boolean().then(|| value.clone()),
        F::Enum(options) => options.contains(&value.as_str()?).then(|| value.clone()),
        F::Keys => {
            let keys = value.as_array()?;
            let fine = (1..=16).contains(&keys.len())
                && keys.iter().all(|k| {
                    k.as_str()
                        .is_some_and(crate::sessions::input::terminal_input::is_terminal_key)
                });
            fine.then(|| value.clone())
        }
        F::ExtraImages => {
            let items = value.as_array()?;
            ((1..=3).contains(&items.len())
                && items
                    .iter()
                    .all(|v| checks(v, F::Str(1, 560_000)).is_some()))
            .then(|| value.clone())
        }
        F::Answers => {
            let answers = value.as_array()?;
            let one: Fields = &[("option", ANY, true), ("text", F::Str(0, 4000), true)];
            let checked: Option<Vec<Value>> = answers.iter().map(|a| object(a, one)).collect();
            (1..=20)
                .contains(&answers.len())
                .then(|| checked.map(Value::from))?
        }
        F::Pushes => object(
            value,
            &[
                ("push", F::Enum(&["away", "always", "never"]), true),
                ("awayAfter", F::Int(1.0, 240.0), true),
                ("finished", F::Bool, true),
            ],
        ),
    }
}

/// `z.object(fields)`: the fields it knows, checked, the rest dropped.
fn object(value: &Value, fields: Fields) -> Option<Value> {
    let given = value.as_object()?;
    let mut out = Map::new();
    for (name, schema, optional) in fields {
        match given.get(*name) {
            None if *optional => {}
            None => return None,
            Some(found) => {
                out.insert((*name).into(), checks(found, *schema)?);
            }
        }
    }
    Some(Value::Object(out))
}

/// `phoneCall.safeParse`: the call as zod gives it back, or `None` when it does not check.
pub fn call(value: &Value) -> Option<Value> {
    let method = value.as_object()?.get("method")?.as_str()?;
    let (_, fields) = CALLS.iter().find(|(name, _)| *name == method)?;
    let mut checked = object(value, fields)?;
    let map = checked.as_object_mut()?;
    if method == "chat-search" && map.contains_key("offset") && !map.contains_key("before") {
        return None;
    }
    if method == "set-settings" && map.contains_key("model") == map.contains_key("effort") {
        return None;
    }
    map.shift_insert(0, "method".into(), Value::from(method));
    Some(checked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_changes_one_choice_at_a_time() {
        let mut ask = json!({"method":"set-settings","id":"a","mode":"auto"});
        assert!(call(&ask).is_none());
        ask["model"] = json!("opus");
        assert_eq!(
            call(&ask).unwrap(),
            json!({"method":"set-settings","id":"a","model":"opus"})
        );
        ask["effort"] = json!("low");
        assert!(call(&ask).is_none());
        ask.as_object_mut().unwrap().remove("model");
        assert!(call(&ask).is_some());
        ask["effort"] = json!("x".repeat(65));
        assert!(call(&ask).is_none());
    }

    #[test]
    fn chat_search_checks_utf16_query_and_exclusive_cursor() {
        let mut ask = json!({"method":"chat-search","id":"a","query":"🚢".repeat(100)});
        assert_eq!(call(&ask).unwrap(), ask);
        ask["offset"] = json!(17);
        assert!(call(&ask).is_none());
        ask["before"] = json!(1);
        assert_eq!(call(&ask).unwrap(), ask);
        ask["before"] = json!(0);
        assert!(call(&ask).is_none());
        ask["before"] = json!(1);
        ask["offset"] = json!(0);
        assert!(call(&ask).is_none());
        ask["offset"] = json!(17);
        assert_eq!(call(&ask).unwrap(), ask);
        for query in [String::new(), "🚢".repeat(101)] {
            ask["query"] = json!(query);
            assert!(call(&ask).is_none());
        }
    }

    #[test]
    fn four_photos_keep_the_first_for_older_macs() {
        let mut turn = json!({"method":"send","id":"a","text":"compare","image":"a","extraImages":["b","c","d"]});
        assert_eq!(call(&turn).unwrap(), turn);
        turn["extraImages"] = json!(["b", "c", "d", "e"]);
        assert!(call(&turn).is_none());
    }

    #[test]
    fn a_bot_call_is_only_what_its_name_allows() {
        let key = "k".repeat(16);
        let start = json!({"method": "bot-start", "bot": "b1", "text": "Hi", "separate": false, "key": key});
        assert_eq!(call(&start).unwrap(), start);
        let with = |of: &Value, field: &str, value: Value| {
            let mut ask = of.clone();
            ask[field] = value;
            call(&ask)
        };
        // No way past a guardrail block, or to stop a bot's workers, is the phone's.
        assert!(
            with(&start, "force", json!(true))
                .unwrap()
                .get("force")
                .is_none()
        );
        assert!(with(&start, "text", json!("")).is_none());
        assert!(with(&start, "text", json!("x".repeat(20_001))).is_none());
        assert!(with(&start, "key", json!("short")).is_none());
        let comment = json!({"method": "bot-comment", "id": "t1", "text": "Hi", "key": key});
        assert_eq!(call(&comment).unwrap(), comment);
        assert!(with(&comment, "text", json!("x".repeat(4_001))).is_none());
        let answer =
            json!({"method": "bot-answer", "id": "t1", "need": "g1", "text": "Yes", "key": key});
        assert_eq!(call(&answer).unwrap(), answer);
        assert!(with(&answer, "need", json!("")).is_none());
        let pause = json!({"method": "bot-pause", "bot": "b1", "paused": true});
        let workers = with(&pause, "stopWorkers", json!(true)).unwrap();
        assert_eq!(workers, pause);
        for (of, field) in [
            (&start, "key"),
            (&comment, "key"),
            (&answer, "key"),
            (&pause, "paused"),
        ] {
            let mut ask = of.clone();
            ask.as_object_mut().unwrap().remove(field);
            assert!(call(&ask).is_none(), "{ask}");
        }
        let post = json!({"method": "bot-group-post", "id": "g1", "text": "Hi", "to": "scout", "key": key});
        assert_eq!(call(&post).unwrap(), post);
        assert!(with(&post, "text", json!("x".repeat(8_001))).is_none());
        assert!(with(&post, "key", Value::Null).is_none());
        let stop = json!({"method": "bot-group-stop", "id": "g1"});
        assert_eq!(call(&stop).unwrap(), stop);
        assert!(with(&stop, "bot", json!("")).is_none());
        for name in [
            "bot-remove",
            "bot-set",
            "bot-create",
            "bot-hand",
            "bot-memory-edit",
            "bot-group-remove",
        ] {
            assert!(with(&start, "method", json!(name)).is_none());
        }
    }

    #[test]
    fn calls_check_as_zod_checks_them() {
        assert_eq!(
            call(&json!({"method": "sessions", "x": 1})),
            Some(json!({"method": "sessions"}))
        );
        assert!(call(&json!({"method": "nope"})).is_none());
        assert!(call(&json!({"method": "session", "id": "a", "replies": 21})).is_none());
        assert!(call(&json!({"method": "session", "id": "a", "replies": 2.5})).is_none());
        assert!(call(&json!({"method": "session", "id": "a", "replies": null})).is_none());
        assert!(call(&json!({"method": "session", "id": "a", "replies": 3})).is_some());
        assert!(call(&json!({"method": "keys", "id": "a", "keys": ["C-c", "Up"]})).is_some());
        assert!(call(&json!({"method": "keys", "id": "a", "keys": ["C-C"]})).is_none());
        assert!(call(&json!({"method": "keys", "id": "a", "keys": []})).is_none());
        assert!(call(&json!({"method": "pushes", "set": {"awayAfter": 0}})).is_none());
        assert_eq!(
            call(&json!({"method": "pushes", "set": {"finished": true, "x": 1}})),
            Some(json!({"method": "pushes", "set": {"finished": true}}))
        );
        let answer = |answers: Value| {
            call(&json!({"method": "answer", "id": "a", "prompt": "p", "answers": answers}))
        };
        assert!(answer(json!([])).is_none());
        assert!(answer(json!([{"option": 1}])).is_none());
        assert_eq!(
            answer(json!([{"option": "1,3", "x": 1}, {"text": "hi"}])).unwrap()["answers"],
            json!([{"option": "1,3"}, {"text": "hi"}])
        );
        assert!(call(&json!({"method": "pr", "project": "p", "number": 0})).is_none());
        assert!(call(&json!({"method": "commit", "id": "a", "message": ""})).is_none());
    }
}
