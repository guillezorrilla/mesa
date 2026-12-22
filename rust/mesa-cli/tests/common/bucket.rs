//! An S3-compatible store on this Mac, in memory: `https://<host>/<bucket>/<object>` asked of it as
//! `<base>/<host>/<bucket>/<object>` (MESA_TEST_BASE_URL). It checks who signed and for what, not the
//! signature, which sigv4.rs checks against Amazon's own examples.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::Live;

pub const HOST: &str = "s3.cove.example";
pub const ACCESS: &str = "AKCOVE1";
pub const SECRET: &str = "tide/secret+lantern=";

pub struct State {
    /// By bucket and path, `lantern/mesa-shares/<id>`.
    pub objects: BTreeMap<String, Vec<u8>>,
    /// Each request's line.
    pub heard: Vec<String>,
    pub cors: Option<&'static str>,
    pub public: bool,
}

pub struct S3 {
    base: String,
    pub state: Arc<Mutex<State>>,
}

fn serve(mut stream: TcpStream, state: &Mutex<State>) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let Some((name, value)) = header.trim_end().split_once(": ") else {
            break;
        };
        if name.eq_ignore_ascii_case("content-length") {
            length = value.parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let mut words = line.split(' ');
    let (method, target) = (words.next()?, words.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let object = path.strip_prefix(&format!("/{HOST}/"))?.to_owned();
    let mut state = state.lock().unwrap();
    state.heard.push(line.trim_end().to_owned());
    let who = query.split_once("X-Amz-Credential=").map(|(_, rest)| rest);
    let error = |code: &str| format!("<Error><Code>{code}</Code></Error>").into_bytes();
    let (status, answer) = match who {
        Some(who) if !who.starts_with(&format!("{ACCESS}%2F")) => {
            (403, error("InvalidAccessKeyId"))
        }
        None if !state.public => (403, error("AccessDenied")),
        _ if !object.starts_with("lantern") => (404, error("NoSuchBucket")),
        None if method == "GET" && !object.contains('/') => (200, b"<ListBucketResult/>".to_vec()),
        _ => match (method, state.objects.get(&object).cloned()) {
            ("PUT", _) => {
                state.objects.insert(object, body);
                (200, Vec::new())
            }
            ("DELETE", _) => {
                state.objects.remove(&object);
                (204, Vec::new())
            }
            (_, Some(bytes)) => (200, bytes),
            (_, None) => (404, error("NoSuchKey")),
        },
    };
    let cors = state.cors.map_or(String::new(), |origin| {
        format!("Access-Control-Allow-Origin: {origin}\r\n")
    });
    let head = format!(
        "HTTP/1.1 {status} Said\r\n{cors}Content-Length: {}\r\nConnection: close\r\n\r\n",
        answer.len()
    );
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(&answer).ok()
}

impl S3 {
    pub fn new(live: &Live) -> S3 {
        live.local_network();
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State {
            objects: BTreeMap::new(),
            heard: Vec::new(),
            cors: Some("https://mesa-hq.pages.dev"),
            public: false,
        }));
        let shared = state.clone();
        std::thread::spawn(move || {
            for stream in server.incoming().flatten() {
                serve(stream, &shared);
            }
        });
        S3 { base, state }
    }

    pub fn env(&self) -> [(&'static str, &str); 1] {
        [("MESA_TEST_BASE_URL", &self.base)]
    }

    /// What `args` answered with --json, `stdin` piped in.
    pub fn say(&self, live: &Live, args: &[&str], stdin: &str) -> Value {
        let args = [args, &["--json"]].concat();
        let (_, out, err) = live.run(&args, stdin, &self.env());
        serde_json::from_str(&out).unwrap_or_else(|_| panic!("mesa {args:?}\n{out}\n{err}"))
    }

    /// Bucket `name` set as the person's own, with `access` as its key.
    pub fn set(&self, live: &Live, name: &str, access: &str) -> Value {
        let endpoint = format!("https://{HOST}");
        let args = [
            "share",
            "store",
            "set",
            "s3",
            "--endpoint",
            &endpoint,
            "--region",
            "auto",
            "--bucket",
            name,
        ];
        self.say(live, &args, &format!("{access}\n{SECRET}\n"))
    }
}
