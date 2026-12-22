//! An S3-compatible store on this Mac, in memory: `https://<host>/<bucket>/<object>` asked of it as
//! `<base>/<host>/<bucket>/<object>` (MESA_TEST_BASE_URL). It checks who signed and for what, not the
//! signature, which sigv4.rs checks against Amazon's own examples.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::Live;
use super::http::{self, Answer, Request};

pub const HOST: &str = "s3.cove.example";
pub const ACCESS: &str = "AKCOVE1";
pub const SECRET: &str = "tide/secret+lantern=";

pub struct State {
    /// By bucket and path, `lantern/mesa-shares/<id>`.
    pub objects: BTreeMap<String, Vec<u8>>,
    /// Each request's line.
    pub heard: Vec<String>,
    /// The page's address its browser rule names.
    pub cors: Option<&'static str>,
    pub public: bool,
    /// The key may do more than its folder needs.
    pub wide: bool,
    /// The access key it knows, ACCESS without one.
    pub access: Option<String>,
}

pub struct S3 {
    base: String,
    pub state: Arc<Mutex<State>>,
}

fn answer(request: Request, state: &Mutex<State>) -> Option<Answer> {
    let from = request.header("origin").unwrap_or_default().to_owned();
    let Request { line, body, .. } = request;
    let mut words = line.split(' ');
    let (method, target) = (words.next()?, words.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (host, object) = path.strip_prefix('/')?.split_once('/')?;
    let object = object.to_owned();
    let mut state = state.lock().unwrap();
    state.heard.push(line.clone());
    if host == "api.backblazeb2.com" {
        let at =
            r#"{"apiInfo":{"storageApi":{"s3ApiUrl":"https://s3.us-west-004.backblazeb2.com"}}}"#;
        return Some((200, String::new(), at.into()));
    }
    let who = query.split_once("X-Amz-Credential=").map(|(_, rest)| rest);
    let error = |code: &str| format!("<Error><Code>{code}</Code></Error>").into_bytes();
    let (status, answer) = match who {
        Some(who)
            if !who.starts_with(&format!("{}%2F", state.access.as_deref().unwrap_or(ACCESS))) =>
        {
            (403, error("InvalidAccessKeyId"))
        }
        // S3 says to anyone that a name is not taken.
        _ if !object.is_empty() && !object.starts_with("lantern") => (404, error("NoSuchBucket")),
        None if !state.public => (403, error("AccessDenied")),
        Some(_) if state.wide && method == "GET" && !object.contains('/') => {
            (200, b"<ListBucketResult/>".to_vec())
        }
        Some(_) if !state.wide && object.split('/').count() < 3 => (403, error("AccessDenied")),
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
    let named = state
        .cors
        .filter(|allowed| *allowed == "*" || *allowed == from);
    let cors = named.map_or(String::new(), |origin| {
        format!("Access-Control-Allow-Origin: {origin}\r\n")
    });
    Some((status, cors, answer))
}

impl S3 {
    pub fn new(live: &Live) -> S3 {
        let state = Arc::new(Mutex::new(State {
            objects: BTreeMap::new(),
            heard: Vec::new(),
            cors: Some("https://mesaai.dev"),
            public: false,
            wide: false,
            access: None,
        }));
        let shared = state.clone();
        let base = http::serve(live, move |request| answer(request, &shared));
        S3 { base, state }
    }

    pub fn env(&self) -> [(&'static str, &str); 1] {
        [("MESA_TEST_BASE_URL", &self.base)]
    }

    /// What `args` answered with --json, `stdin` piped in.
    pub fn say(&self, live: &Live, args: &[&str], stdin: &str) -> Value {
        let args = [args, &["--json"]].concat();
        live.said(&args, stdin, &self.env())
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
