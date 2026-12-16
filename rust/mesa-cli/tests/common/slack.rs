//! A fake Slack on 127.0.0.1 for the app cases: its Web API, which the binary reaches through
//! MESA_TEST_BASE_URL with curl let through only there, and a Keychain of files in the case's folder.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::Live;

pub const APP_TOKEN: &str = "xapp-1-A0TIDE-7788-lanternappsecret";
pub const BOT_TOKEN: &str = "xoxb-5566-lanternbotsecret";

/// What a method was called with: its name, token and arguments.
pub type Called = (String, String, BTreeMap<String, String>);

#[derive(Default)]
struct State {
    called: Vec<Called>,
    /// The answer of a method that is not its usual one.
    answers: BTreeMap<String, Value>,
}

pub struct Slack {
    base: String,
    state: Arc<Mutex<State>>,
}

fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' => {
                out.push(u8::from_str_radix(&text[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

/// What Slack answers when nothing is wrong.
fn usual(method: &str, args: &BTreeMap<String, String>) -> Value {
    match method {
        "auth.test" => json!({"ok": true, "url": "https://lantern-cove.slack.com/",
            "team": "Lantern Cove", "user": "mesa", "team_id": "T0TIDE", "user_id": "U0BOT",
            "bot_id": "B0BOT"}),
        "apps.connections.open" => json!({"ok": true, "url": "wss://slack.invalid/link"}),
        "bots.info" => json!({"ok": true, "bot": {"id": "B0BOT", "app_id": "A0TIDE"}}),
        "users.info" => {
            let name = match args["user"].as_str() {
                "U0OWNER" => "Wren",
                "U0PEBBLE" => "Pebble\u{202e} <!channel>",
                _ => return json!({"ok": false, "error": "user_not_found"}),
            };
            json!({"ok": true, "user": {"profile": {"display_name": name}}})
        }
        "chat.postEphemeral" => json!({"ok": true, "message_ts": "1.1"}),
        _ => json!({"ok": false, "error": "unknown_method"}),
    }
}

fn answer(mut stream: TcpStream, state: &Mutex<State>) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let method = line.split(' ').nth(1)?.rsplit('/').next()?.to_owned();
    let (mut length, mut token) = (0, String::new());
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let Some((name, value)) = header.trim_end().split_once(": ") else {
            break;
        };
        match name.to_lowercase().as_str() {
            "content-length" => length = value.parse().ok()?,
            "authorization" => token = value.strip_prefix("Bearer ")?.to_owned(),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let args: BTreeMap<String, String> = String::from_utf8(body)
        .ok()?
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (key.to_owned(), decoded(value)))
        .collect();
    let body = {
        let mut state = state.lock().unwrap();
        state
            .called
            .push((method.clone(), token.clone(), args.clone()));
        let wanted = match method.as_str() {
            "apps.connections.open" => APP_TOKEN,
            _ => BOT_TOKEN,
        };
        match state.answers.get(&method) {
            Some(answer) => answer.clone(),
            None if token != wanted => json!({"ok": false, "error": "invalid_auth"}),
            None => usual(&method, &args),
        }
    }
    .to_string();
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .ok()
}

impl Slack {
    /// The fake, with `live`'s curl and Keychain set to use it.
    pub fn new(live: &Live) -> Slack {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        let state: Arc<Mutex<State>> = Arc::default();
        let heard = state.clone();
        std::thread::spawn(move || {
            for stream in server.incoming().flatten() {
                let state = heard.clone();
                std::thread::spawn(move || answer(stream, &state));
            }
        });
        live.tool(
            "curl",
            "config=$(cat)\ncase \"$config\" in\n  'url = \"http://127.0.0.1:'*) printf '%s\\n' \"$config\" | /usr/bin/curl --noproxy '*' -K - ;;\n  *) echo 'fake curl: 127.0.0.1 only' >&2; exit 97 ;;\nesac\n",
        );
        live.tool(
            "osascript",
            "mkdir -p \"$HOME/keychain\"\nitem=\"$HOME/keychain/$6.$7\"\ncase \"$5\" in\n  set) cat > \"$item\"; echo 0 ;;\n  get) if [ -f \"$item\" ]; then printf '0 %s\\n' \"$(cat \"$item\")\"; else echo -25300; fi ;;\n  delete) if [ -f \"$item\" ]; then rm \"$item\"; echo 0; else echo -25300; fi ;;\nesac\n",
        );
        Slack { base, state }
    }

    /// The environment that sends the binary here.
    pub fn env(&self) -> [(&'static str, &str); 1] {
        [("MESA_TEST_BASE_URL", &self.base)]
    }

    /// `method` answers `answer` from now on, or as usual again.
    pub fn answers(&self, method: &str, answer: Option<Value>) {
        let answers = &mut self.state.lock().unwrap().answers;
        match answer {
            Some(answer) => answers.insert(method.into(), answer),
            None => answers.remove(method),
        };
    }

    /// The arguments of each call of `method` so far.
    pub fn called(&self, method: &str) -> Vec<BTreeMap<String, String>> {
        let state = self.state.lock().unwrap();
        let calls = state.called.iter().filter(|(name, ..)| name == method);
        calls.map(|(.., args)| args.clone()).collect()
    }

    /// Slack connected as U0OWNER, from `mesa slack connect`.
    pub fn connect(&self, live: &Live) -> Value {
        let tokens = format!("{APP_TOKEN}\n{BOT_TOKEN}\n");
        let args = ["slack", "connect", "--me", "U0OWNER", "--json"];
        let (code, out, err) = live.run(&args, &tokens, &self.env());
        assert_eq!(code, Some(0), "{out}{err}");
        serde_json::from_str::<Value>(&out).unwrap()["data"].clone()
    }
}
