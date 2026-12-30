//! A public client and a loopback authorization server with no browser or stored credentials.
use crate::common::{
    Live, http,
    identity::{encode, field},
};
use ring::digest::{SHA256, digest};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

#[test]
fn api_exchange_replay_local_pkce() {
    let live = Live::new();
    crate::common::http::exchange_curl(&live);
    let (waiting, ready) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let log = calls.clone();
    let pending = Mutex::new(None);
    let origin = http::serve(&live, move |request| {
        let target = request.line.split_whitespace().nth(1)?;
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        log.lock().unwrap().push(path.to_owned());
        if path == "/resource" {
            let access = request.header("authorization")?;
            if access != "Bearer private-fresh" {
                return None;
            }
            let echo = if log.lock().unwrap().len() == 4 {
                "private-refresh"
            } else {
                "private-code"
            };
            return Some((
                200,
                format!("X-Echo: {echo}\r\n"),
                b"private-fresh".to_vec(),
            ));
        }
        assert!(request.header("authorization").is_none() && request.header("cookie").is_none());
        if path == "/authorize" {
            let client = field(query, "client_id")?;
            let back = field(query, "redirect_uri")?;
            let state = field(query, "state")?;
            assert_eq!(field(query, "response_type")?, "code");
            assert_eq!(field(query, "code_challenge_method")?, "S256");
            let challenge = field(query, "code_challenge")?;
            assert!(back.starts_with("http://127.0.0.1:") && back.ends_with("/callback"));
            if client == "cancel" {
                waiting.send(()).unwrap();
                wait.recv_timeout(Duration::from_secs(8)).ok()?;
                return None;
            }
            let redirect = match client.as_str() {
                "deny" => format!("{back}?error=access_denied&state={state}"),
                "wrong" => format!("{back}?code=private-code&state=wrong"),
                "duplicate" => format!("{back}?code=private-code&state={state}&state={state}"),
                "other" => format!("{back}/elsewhere?code=private-code&state={state}"),
                _ => format!("{back}?code=private-code&state={state}"),
            };
            *pending.lock().unwrap() = Some((back, challenge));
            return Some((302, format!("Location: {redirect}\r\n"), vec![]));
        }
        assert_eq!(path, "/token");
        let form = std::str::from_utf8(&request.body).ok()?;
        let client = field(form, "client_id")?;
        let tokens = match field(form, "grant_type")?.as_str() {
            "authorization_code" => {
                let (back, challenge) = pending.lock().unwrap().take()?;
                if field(form, "code")? != "private-code" || field(form, "redirect_uri")? != back {
                    return None;
                }
                let verifier = field(form, "code_verifier")?;
                assert_eq!(verifier.len(), 43);
                if encode(digest(&SHA256, verifier.as_bytes()).as_ref()) != challenge {
                    return None;
                }
                match client.as_str() {
                    "expired" => {
                        json!({"token_type":"Bearer","access_token":"private-old","expires_in":0})
                    }
                    "fresh" => {
                        json!({"token_type":"Bearer","access_token":"private-fresh","expires_in":60})
                    }
                    _ => {
                        json!({"token_type":"Bearer","access_token":"private-old","expires_in":0,"refresh_token":"private-refresh"})
                    }
                }
            }
            "refresh_token" => {
                if field(form, "refresh_token")? != "private-refresh"
                    || field(form, "code").is_some()
                {
                    return None;
                }
                json!({"token_type":"Bearer","access_token":"private-fresh","expires_in":if client=="twice"{0}else{60},"refresh_token":"private-rotated"})
            }
            _ => return None,
        };
        Some((
            200,
            "Content-Type: application/json\r\n".into(),
            tokens.to_string().into_bytes(),
        ))
    });
    let run = |client: &str| {
        let mut input = json!({"attempt":"local-pkce","variables":[],
            "connection":{"origin":origin,"credentials":{"clientId":client,"authorizeUrl":format!("{origin}/authorize"),"tokenUrl":format!("{origin}/token")}},
            "request":{"id":"x","name":"Check","folder":"","description":"","method":"POST","auth":"oauth2Pkce",
            "url":format!("{origin}/resource"),"body":"","headers":[],"settings":{"timeoutMs":15000,"followRedirects":false,"maxRedirects":0,"verifyTls":true,"httpVersion":"Auto"}}});
        if client == "mismatch" {
            input["connection"]["credentials"]["tokenUrl"] = json!("http://127.0.0.1:1/token");
        }
        let (_, out, err) = live.run(&["api", "send", "--json"], &input.to_string(), &[]);
        assert!(!out.contains("private-") && !err.contains("private-"));
        serde_json::from_str::<Value>(&out).unwrap()
    };
    let observed = || std::mem::take(&mut *calls.lock().unwrap());
    assert_eq!(run("mismatch")["ok"], false);
    assert!(observed().is_empty());
    for client in ["wrong", "duplicate", "other", "deny"] {
        let reply = run(client);
        assert_eq!(reply["ok"], false);
        assert_eq!(observed(), ["/authorize"]);
    }
    for (client, expected) in [("expired", 2), ("twice", 3), ("fresh", 3), ("refresh", 4)] {
        let reply = run(client);
        let requests = observed();
        assert_eq!(requests.len(), expected);
        if matches!(client, "expired" | "twice") {
            assert!(
                reply["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("expired")
            );
            assert!(!requests.iter().any(|r| r == "/resource"));
        } else {
            assert_eq!(reply["data"]["status"], 200);
            assert_eq!(reply["data"]["body"], "[redacted]");
            assert_eq!(reply["data"]["headers"][0]["value"], "[redacted]");
            assert_eq!(
                requests
                    .iter()
                    .filter(|r| r.as_str() == "/resource")
                    .count(),
                1
            );
        }
    }
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| run("cancel"));
        ready.recv_timeout(Duration::from_secs(8)).unwrap();
        let result = live.said(
            &["api", "send", "--json"],
            r#"{"cancel":"local-pkce"}"#,
            &[],
        );
        assert_eq!(result["data"]["cancelled"], true);
        let reply = worker.join().unwrap();
        let _ = release.send(());
        assert!(
            reply["error"]["message"]
                .as_str()
                .unwrap()
                .contains("cancelled")
        );
        assert_eq!(observed(), ["/authorize"]);
    });
    assert!(!live.home.join(".mesa/default/api.json").exists());
}
