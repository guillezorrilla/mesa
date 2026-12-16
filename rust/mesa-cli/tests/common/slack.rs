//! A fake Slack on 127.0.0.1 for the app cases: its Web API, which the binary reaches through
//! MESA_TEST_BASE_URL with curl let through only there, its Socket Mode server, and a Keychain of
//! files in the case's folder.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tungstenite::Message;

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
    /// The methods whose next call is limited, and for how many seconds.
    limited: BTreeMap<String, u64>,
    /// The socket each connection got, in order; what is sent on it goes to the listener, and
    /// `None` ends it with no close frame.
    links: Vec<Sender<Option<Value>>>,
    /// The acks heard: on which connection (from 1), of which envelope.
    acks: Vec<(usize, String)>,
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
fn usual(method: &str, args: &BTreeMap<String, String>, socket: &str) -> Value {
    match method {
        "auth.test" => json!({"ok": true, "url": "https://lantern-cove.slack.com/",
            "team": "Lantern Cove", "user": "mesa", "team_id": "T0TIDE", "user_id": "U0BOT",
            "bot_id": "B0BOT"}),
        "apps.connections.open" => json!({"ok": true, "url": socket}),
        "bots.info" => json!({"ok": true, "bot": {"id": "B0BOT", "app_id": "A0TIDE"}}),
        "users.info" => {
            let name = match args["user"].as_str() {
                "U0OWNER" => "Wren",
                "U0PEBBLE" => "Pebble\u{202e} <!channel>",
                _ => return json!({"ok": false, "error": "user_not_found"}),
            };
            json!({"ok": true, "user": {"profile": {"display_name": name}}})
        }
        "users.list" if args["cursor"].is_empty() => json!({"ok": true, "members": [
            {"id": "U0OWNER", "profile": {"display_name": "Wren"}},
            {"id": "U0BOT", "is_bot": true, "profile": {"display_name": "mesa"}},
            {"id": "USLACKBOT", "profile": {"display_name": "Slackbot"}},
            {"id": "U0GONE", "deleted": true, "profile": {"display_name": "Gull"}},
        ], "response_metadata": {"next_cursor": "two"}}),
        "users.list" => json!({"ok": true, "members": [
            {"id": "U0KELP", "profile": {"display_name": "", "real_name": "Kelp"}},
        ]}),
        "chat.postMessage" => json!({"ok": true, "ts": "1765800001.000200"}),
        "chat.postEphemeral" => json!({"ok": true, "message_ts": "1.1"}),
        _ => json!({"ok": false, "error": "unknown_method"}),
    }
}

/// One Socket Mode connection, the `n`th: hello, then what the case sends, and the acks it gets.
fn link(tcp: TcpStream, n: usize, says: &Receiver<Option<Value>>, state: &Mutex<State>) {
    let mut socket = tungstenite::accept(tcp).unwrap();
    let poll = Some(Duration::from_millis(10));
    socket.get_ref().set_read_timeout(poll).unwrap();
    let hello = json!({"type": "hello", "num_connections": 1});
    socket.send(Message::text(hello.to_string())).unwrap();
    loop {
        match says.try_recv() {
            Ok(Some(value)) => socket.send(Message::text(value.to_string())).unwrap(),
            Ok(None) => return,
            Err(_) => {}
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                let ack: Value = serde_json::from_str(text.as_str()).unwrap();
                let id = ack["envelope_id"].as_str().unwrap().to_owned();
                state.lock().unwrap().acks.push((n, id));
            }
            Err(tungstenite::Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Ok(_) => {}
            Err(_) => return,
        }
    }
}

fn answer(mut stream: TcpStream, state: &Mutex<State>, socket: &str) -> Option<()> {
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
    let limited = state.lock().unwrap().limited.remove(&method);
    if let Some(seconds) = limited {
        let mut state = state.lock().unwrap();
        state.called.push((method, token, args));
        return write!(
            stream,
            "HTTP/1.1 429 Too Many Requests\r\nRetry-After: {seconds}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .ok();
    }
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
            None => usual(&method, &args, socket),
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
        let sockets = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = format!("ws://{}/link", sockets.local_addr().unwrap());
        let heard = state.clone();
        std::thread::spawn(move || {
            for stream in server.incoming().flatten() {
                let (state, socket) = (heard.clone(), socket.clone());
                std::thread::spawn(move || answer(stream, &state, &socket));
            }
        });
        let heard = state.clone();
        std::thread::spawn(move || {
            for tcp in sockets.incoming().flatten() {
                let (says, said) = channel();
                let state = heard.clone();
                let mut links = heard.lock().unwrap();
                links.links.push(says);
                let n = links.links.len();
                std::thread::spawn(move || link(tcp, n, &said, &state));
            }
        });
        // launchd takes what it is told; nothing runs, so a case starts its own listener.
        live.tool("id", "echo 501\n");
        live.tool(
            "launchctl",
            "echo \"$1 $2\" >> \"$HOME/launchctl.log\"\n[ \"$1\" != print ]\n",
        );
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

    /// The next call of `method` is limited for `seconds`.
    pub fn limits(&self, method: &str, seconds: u64) {
        let limited = &mut self.state.lock().unwrap().limited;
        limited.insert(method.into(), seconds);
    }

    /// The arguments of each call of `method` so far.
    pub fn called(&self, method: &str) -> Vec<BTreeMap<String, String>> {
        let state = self.state.lock().unwrap();
        let calls = state.called.iter().filter(|(name, ..)| name == method);
        calls.map(|(.., args)| args.clone()).collect()
    }

    /// `mesa slack serve` started and heard on its first connection.
    pub fn listen(&self, live: &Live) -> Listener {
        let before = self.links();
        let log = live.root.join("listener.log");
        let out = std::fs::File::create(&log).unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_mesa"))
            .args(["slack", "serve", "--verbose"])
            .current_dir(&live.cwd)
            .env_clear()
            .envs(live.env())
            .envs(self.env())
            .stdin(Stdio::null())
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .unwrap();
        until("the first connection", || self.links() > before);
        Listener { child, log }
    }

    /// How many connections were opened.
    pub fn links(&self) -> usize {
        self.state.lock().unwrap().links.len()
    }

    /// Slack says `value` on connection `n`, from 1.
    pub fn say(&self, n: usize, value: Value) {
        self.state.lock().unwrap().links[n - 1]
            .send(Some(value))
            .unwrap();
    }

    /// Connection `n` ends with no close frame.
    pub fn cut(&self, n: usize) {
        self.state.lock().unwrap().links[n - 1].send(None).unwrap();
    }

    pub fn acks(&self) -> Vec<(usize, String)> {
        self.state.lock().unwrap().acks.clone()
    }

    /// Slack sends `event` as `envelope` on connection `n`, and has its ack.
    pub fn send(&self, n: usize, envelope: &str, event: &Value) {
        self.say(n, enveloped(envelope, event));
        let ack = (n, envelope.to_owned());
        until(&format!("the ack of {envelope}"), || {
            self.acks().contains(&ack)
        });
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

/// A running `mesa slack serve`, killed when the case ends.
pub struct Listener {
    pub child: Child,
    log: std::path::PathBuf,
}

impl Listener {
    /// What it printed so far.
    pub fn printed(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap()
    }

    /// Waits for it to end by itself.
    pub fn ended(&mut self) -> Option<i32> {
        until("the listener's end", || {
            self.child.try_wait().unwrap().is_some()
        });
        self.child.wait().unwrap().code()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Waits for `done`, up to 20 seconds.
pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed().as_secs() < 20, "no {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The payload of a mention `id` by `user` in #tide-tables, saying `text`.
pub fn mention(id: &str, user: &str, text: &str) -> Value {
    json!({"type": "event_callback", "team_id": "T0TIDE", "event_id": id, "event": {
        "type": "app_mention", "user": user, "text": text, "team": "T0TIDE",
        "channel": "C0COVE", "ts": "1765800000.000100"}})
}

fn enveloped(envelope: &str, payload: &Value) -> Value {
    json!({"type": "events_api", "envelope_id": envelope, "accepts_response_payload": false,
        "payload": payload})
}
