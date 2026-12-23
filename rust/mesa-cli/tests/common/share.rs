//! A session to share: a conversation with keys planted wherever a share takes text from.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::Live;
use super::http::{self, Answer, Request};

pub const ID: &str = "sharecov";
const CONVERSATION: &str = "3c1b2f0a-27a4-4f4e-9d1e-5f0c6a529e11";
/// Invented keys, in the shapes the Guardrail knows; the last is the profile's own.
pub const KEYS: [&str; 5] = [
    "ghp_a1b2c3d4e5a1b2c3d4e5a1b2c3d4e5a1b2c3d4",
    "sk-ant-lanterncovelanterncove1234",
    "AKIALANTERNCOVE12345",
    "xoxb-5566778899-lanterncove",
    "lantern-own-key-77",
];

pub fn no_key_in(what: &str, text: &str) {
    for key in KEYS.iter().chain(&["cove-env-value"]) {
        assert!(!text.contains(key), "{what} holds {key}: {text}");
        assert!(
            !text.contains(&key[..12.min(key.len())]),
            "{what} holds the start of {key}"
        );
    }
}

/// Session ID on lantern-cove: three turns, a step, and a diff of three files.
pub fn conversation(live: &Live) {
    let [github, anthropic, aws, slack, own] = KEYS;
    let config = live.read(".mesa/default/config.yaml");
    let config = config.replace("keys: {}\n", "");
    live.write(
        ".mesa/default/config.yaml",
        &format!("{config}\nkeys:\n  typesafe: {own}\n"),
    );
    let home = live.home.display();
    let user = |text: &str| {
        serde_json::json!({"type": "user", "timestamp": "2026-01-01T10:00:00.000Z",
            "message": {"role": "user", "content": text}})
    };
    let agent = |content: serde_json::Value| {
        serde_json::json!({"type": "assistant", "timestamp": "2026-01-01T10:01:00.000Z",
            "message": {"role": "assistant", "content": content}})
    };
    let text = |text: &str| agent(serde_json::json!([{"type": "text", "text": text}]));
    // Mesa cuts a step's line at 160 characters: this key is cut through.
    let long = format!("echo {} {github}", "tide ".repeat(29));
    let lines = [
        user(&format!("Light the lantern in {home}/code/lantern-cove")),
        agent(serde_json::json!([
            {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": format!("light --with {aws}")}},
            {"type": "tool_use", "id": "t2", "name": "Bash", "input": {"command": long}}
        ])),
        serde_json::json!({"type": "user", "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "t1", "content": format!("printed {slack}")},
            {"type": "tool_result", "tool_use_id": "t2", "content": "ok"}
        ]}}),
        text("It is lit."),
        user(&format!("Use {anthropic} and {own}")),
        text(&format!("I used {slack}.")),
        user("Thanks"),
        text("Any time."),
    ];
    let lines: Vec<String> = lines.iter().map(ToString::to_string).collect();
    live.write(
        &format!(".claude/projects/-lantern/{CONVERSATION}.jsonl"),
        &format!("{}\n", lines.join("\n")),
    );
    live.session(
        ID,
        serde_json::json!({"agentSessionId": CONVERSATION, "name": "Light the cove"}),
    );
    live.write("code/lantern-cove/lamp.toml", "lit = true\n");
    live.write("code/lantern-cove/keys.txt", &format!("{github}\n{aws}\n"));
    live.write("code/lantern-cove/.env.local", "COVE=cove-env-value\n");
}

/// Mesa's share store on this Mac, in memory.
pub struct Store {
    base: String,
    pub state: Arc<Mutex<State>>,
}

#[derive(Default)]
pub struct State {
    pub shares: BTreeMap<String, Vec<u8>>,
    /// Each request's line and body.
    pub heard: Vec<(String, Vec<u8>)>,
    /// What every request is answered while set.
    pub refuses: Option<(u16, Value)>,
    /// The largest share it says it takes at `/about`, as a company's own Broker does.
    pub most: Option<usize>,
}

pub const EXPIRES: &str = "2099-01-08T00:00:00.000Z";

fn answer(request: Request, state: &Mutex<State>) -> Option<Answer> {
    let owner = request.header("authorization").unwrap_or("Bearer ");
    let owner = owner.strip_prefix("Bearer ")?.to_owned();
    let Request { line, body, .. } = request;
    let mut words = line.split(' ');
    let (method, path) = (words.next()?, words.next()?);
    // Behind MESA_TEST_BASE_URL the store's host comes first.
    if path.ends_with("/about") {
        let most = state.lock().unwrap().most;
        let about = json!({"broker": "mesa", "sources": [], "shareMaxBytes": most});
        return Some((200, String::new(), about.to_string().into_bytes()));
    }
    let path = &path[path.find("/shares")?..];
    let id = path.split(['/', '?']).nth(2).unwrap_or_default().to_owned();
    let mut state = state.lock().unwrap();
    state.heard.push((line.clone(), body.clone()));
    let mine = owner == owner_of(&id);
    let (status, answer) = match state.refuses.clone() {
        Some((status, error)) => (status, error.to_string().into_bytes()),
        None if method == "POST" => {
            let id = format!("{:0>22}", state.heard.len());
            state.shares.insert(id.clone(), body);
            let made = json!({"id": id, "ownerToken": owner_of(&id), "expiresAt": EXPIRES});
            (201, made.to_string().into_bytes())
        }
        None => match (method, state.shares.contains_key(&id)) {
            (_, false) => (404, br#"{"error":"unknown_share"}"#.to_vec()),
            ("GET", _) => (200, state.shares[&id].clone()),
            _ if !mine => (401, br#"{"error":"unauthorized"}"#.to_vec()),
            ("PUT", _) => {
                state.shares.insert(id.clone(), body);
                let kept = json!({"id": id, "expiresAt": EXPIRES});
                (200, kept.to_string().into_bytes())
            }
            _ => {
                state.shares.remove(&id);
                (204, Vec::new())
            }
        },
    };
    Some((status, String::new(), answer))
}

pub fn owner_of(id: &str) -> String {
    format!("{id:o>43}")
}

impl Store {
    /// The store, with `live`'s curl and Keychain set to use it.
    pub fn new(live: &Live) -> Store {
        let state: Arc<Mutex<State>> = Arc::default();
        let heard = state.clone();
        let base = http::serve(live, move |request| answer(request, &heard));
        Store { base, state }
    }

    /// A Mac with the session to share, and the store its links are kept in.
    pub fn with_conversation() -> (Live, Store) {
        let live = Live::new();
        conversation(&live);
        let store = Store::new(&live);
        (live, store)
    }

    pub fn env(&self) -> [(&'static str, &str); 1] {
        [("MESA_BROKER_URL", &self.base)]
    }

    /// The same on a Mac with a Managed config, where the environment names no Broker.
    pub fn managed_env(&self) -> [(&'static str, &str); 1] {
        [("MESA_TEST_BASE_URL", &self.base)]
    }

    pub fn refuses(&self, answer: Option<(u16, Value)>) {
        self.state.lock().unwrap().refuses = answer;
    }

    /// Session ID shared: what the command answered.
    pub fn shared(&self, live: &Live, flags: &[&str]) -> Value {
        let args = [&["share", ID, "--yes", "--json"], flags].concat();
        let said = live.json(&args, &self.env());
        assert_eq!(said["ok"], true, "{said}");
        said["data"].clone()
    }
}

/// What `args` said as it was refused with `code`.
pub fn refused(live: &Live, args: &[&str], code: i32) -> String {
    let (status, out, err) = live.run(args, "", &[]);
    assert_eq!(status, Some(code), "mesa {args:?}\n{out}\n{err}");
    err
}

/// No file of the case's home but the Keychain's holds `secret`.
pub fn nowhere_but_the_keychain(live: &Live, secret: &str) {
    let mut folders = vec![live.home.clone(), live.cwd.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.ends_with("keychain") || path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                let found = bytes.windows(secret.len()).any(|w| w == secret.as_bytes());
                assert!(!found, "{} holds the secret", path.display());
            }
        }
    }
}
