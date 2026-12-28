//! A Structured session's host (ADR-0029) as its clients reach it: one request line on the unix
//! socket `hosts/<id>.sock`, one reply line back (sessions/host/socket.ts).

use std::io::Read;
use std::path::Path;

use serde_json::{Value, json};

/// Waits up to ten seconds for a host that was just started to listen on the socket at `path`.
pub fn await_listening(path: &Path) {
    const TRIES: u32 = 100;
    for _ in 0..TRIES {
        if std::os::unix::net::UnixStream::connect(path).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// socket.ts `askHost`: none when no host listens (nothing was sent), else its reply, or why it
/// gave none (`unsure`: the request went out).
pub fn ask(path: &Path, request: &str) -> Option<Value> {
    use std::io::Write;
    use std::time::{Duration, Instant};
    const WAIT: Duration = Duration::from_millis(5000);
    let mut socket = std::os::unix::net::UnixStream::connect(path).ok()?;
    let lost = |error: &str| Some(json!({"ok": false, "error": error, "unsure": true}));
    if socket.set_read_timeout(Some(WAIT)).is_err()
        || socket.write_all(format!("{request}\n").as_bytes()).is_err()
    {
        return lost("the host connection broke");
    }
    let mut got: Vec<u8> = Vec::new();
    let mut last = Instant::now();
    let mut chunk = [0u8; 4096];
    loop {
        match socket.read(&mut chunk) {
            Ok(0) => {
                // Closed with no line: the idle timer still runs out.
                std::thread::sleep(WAIT.saturating_sub(last.elapsed()));
                return lost("the host did not answer");
            }
            Ok(n) => {
                last = Instant::now();
                got.extend_from_slice(&chunk[..n]);
                if let Some(end) = got.iter().position(|b| *b == b'\n') {
                    let line = String::from_utf8_lossy(&got[..end]).into_owned();
                    return Some(match crate::shared::formats::js_json::parse(&line) {
                        Some(Some(reply)) => reply,
                        _ => {
                            json!({"ok": false, "error": "the host replied with something other than JSON"})
                        }
                    });
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return lost("the host did not answer");
            }
            Err(_) => return lost("the host connection broke"),
        }
    }
}

/// zod's name for a value's type in its messages (`received ...`); `undefined` for none.
fn received(v: Option<&Value>) -> &'static str {
    match v {
        None => "undefined",
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    }
}

/// socket.ts `RequestSchema` over one request line: the request as zod gives it (its fields in
/// the schema's order, any other dropped), or the reply's error, as zod words its first issue.
pub fn request(line: &str) -> Result<Value, String> {
    // shortcut: a line serde_json is unsure of (a lone surrogate's escape) is refused as not JSON,
    // where JSON.parse reads it; only a hand-written client sends one.
    let Some(Some(parsed)) = crate::shared::formats::js_json::parse(line) else {
        return Err("not JSON".into());
    };
    let refused = |message: String| Err(format!("not a host request: {message}"));
    let Value::Object(given) = parsed else {
        return refused(format!(
            "Invalid input: expected object, received {}",
            received(Some(&parsed))
        ));
    };
    const TYPES: [&str; 10] = [
        "ping",
        "send",
        "allow",
        "deny",
        "interrupt",
        "model",
        "mode",
        "stop",
        "commands",
        "reads",
    ];
    let Some(kind) = given
        .get("type")
        .and_then(Value::as_str)
        .filter(|t| TYPES.contains(t))
    else {
        let expected: Vec<String> = TYPES.iter().map(|t| format!("'{t}'")).collect();
        return refused(format!(
            "Invalid discriminator value. Expected {}",
            expected.join(" | ")
        ));
    };
    let mut out = serde_json::Map::new();
    out.insert("type".into(), json!(kind));
    // z.string(), .min(1) when `least`; an optional one may be missing.
    let mut string = |key: &str, least: bool, optional: bool| -> Result<(), String> {
        match given.get(key) {
            None if optional => Ok(()),
            Some(Value::String(s)) if least && s.is_empty() => {
                Err("Too small: expected string to have >=1 characters".into())
            }
            Some(v @ Value::String(_)) => {
                out.insert(key.into(), v.clone());
                Ok(())
            }
            other => Err(format!(
                "Invalid input: expected string, received {}",
                received(other)
            )),
        }
    };
    let checked = match kind {
        "send" => string("text", true, false)
            .and_then(|()| string("sendId", true, true))
            .and_then(|()| string("delivery", true, true)),
        "deny" => string("requestId", true, false).and_then(|()| string("message", false, false)),
        "model" => string("model", true, true).and_then(|()| string("effort", true, true)),
        "allow" => string("requestId", true, false),
        "reads" => string("tool", true, false),
        _ => Ok(()),
    };
    if let Err(message) = checked {
        return refused(message);
    }
    match kind {
        "send" => match given.get("images") {
            None => {}
            Some(Value::Array(list)) if list.iter().all(Value::is_string) => {
                out.insert("images".into(), json!(list));
            }
            other => {
                return refused(format!(
                    "Invalid input: expected array of strings, received {}",
                    received(other)
                ));
            }
        },
        "allow" => {
            match given.get("input") {
                Some(input @ Value::Object(_)) => {
                    out.insert(
                        "input".into(),
                        crate::shared::formats::js_json::as_js(input),
                    );
                }
                other => {
                    return refused(format!(
                        "Invalid input: expected record, received {}",
                        received(other)
                    ));
                }
            }
            match given.get("permissions") {
                None => {}
                Some(list @ Value::Array(_)) => {
                    out.insert(
                        "permissions".into(),
                        crate::shared::formats::js_json::as_js(list),
                    );
                }
                other => {
                    return refused(format!(
                        "Invalid input: expected array, received {}",
                        received(other)
                    ));
                }
            }
        }
        "model" if !out.contains_key("model") && !out.contains_key("effort") => {
            return refused("a model or an effort".into());
        }
        "mode" => {
            use crate::agents::permission_modes as modes;
            let known = |m: &str| {
                let agents = crate::profile::config::AGENTS.iter();
                agents.into_iter().any(|a| modes::modes(a).contains(&m))
            };
            match given.get("mode") {
                Some(mode @ Value::String(m)) if known(m) => {
                    out.insert("mode".into(), mode.clone());
                }
                _ => return refused("Invalid input".into()),
            }
        }
        _ => {}
    }
    Ok(Value::Object(out))
}

/// socket.ts `serveHost`'s opening: the socket at `path` listened on, one a dead host left
/// replaced; refused when the path is too long for a unix socket, or a live host answers there.
pub fn serve(path: &Path) -> Result<std::os::unix::net::UnixListener, crate::cli::output::Failure> {
    use crate::cli::output::Failure;
    use std::os::unix::fs::DirBuilderExt;
    // fitsUnixSocket
    if path.as_os_str().len() > 103 {
        return Err(Failure::new(
            "usage",
            format!(
                "the host socket path is too long for a unix socket: {}",
                path.display()
            ),
        ));
    }
    if path.exists() {
        if ask(path, "{\"type\":\"ping\"}").is_some() {
            return Err(Failure::new(
                "usage",
                "a host already runs for this session",
            ));
        }
        std::fs::remove_file(path).map_err(|e| Failure::internal(e.to_string()))?;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir);
    }
    std::os::unix::net::UnixListener::bind(path).map_err(|e| Failure::internal(e.to_string()))
}

/// socket.ts `serveHost`'s answers: each connection's request lines, each answered on one line
/// with `handle`'s reply to the request, or why it is none. Runs until the process ends.
pub fn answer_each(
    listener: std::os::unix::net::UnixListener,
    handle: impl Fn(&Value) -> Value + Send + Sync + 'static,
) {
    use std::io::{BufRead, Write};
    let handle = std::sync::Arc::new(handle);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let handle = handle.clone();
            std::thread::spawn(move || {
                let Ok(mut out) = stream.try_clone() else {
                    return;
                };
                let mut reader = std::io::BufReader::new(stream);
                let mut line = Vec::new();
                while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                    let text = String::from_utf8_lossy(&line).into_owned();
                    line.clear();
                    // lineSplitter: a line waits for its newline; a blank one is no request.
                    let Some(text) = text.strip_suffix('\n') else {
                        break;
                    };
                    if crate::shared::formats::schema::js_trim(text).is_empty() {
                        continue;
                    }
                    let reply = match request(text) {
                        Ok(request) => handle(&request),
                        Err(error) => json!({"ok": false, "error": error}),
                    };
                    let sent = format!("{}\n", crate::shared::formats::js_json::compact(&reply));
                    if out.write_all(sent.as_bytes()).is_err() {
                        break;
                    }
                }
            });
        }
    });
}

/// A template literal's `${value}` of a JSON value.
pub fn js_string(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(_) => crate::shared::formats::js_json::compact(v),
        Value::Array(items) => items
            .iter()
            .map(|i| {
                if i.is_null() {
                    String::new()
                } else {
                    js_string(i)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn waits_for_a_host_that_listens_later() {
        // Short: a unix socket's path has a limit.
        let path = std::env::temp_dir().join(format!("mh{}", std::process::id()));
        let late = path.clone();
        let host = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(250));
            std::os::unix::net::UnixListener::bind(late).unwrap()
        });
        await_listening(&path);
        assert!(path.exists());
        drop(host.join().unwrap());
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn asks_a_host_as_core_does() {
        use std::io::{BufRead, Write};
        let path = &std::env::temp_dir().join(format!("mesa-ask-host-{}.sock", std::process::id()));
        let _ = fs::remove_file(path);
        let listener = std::os::unix::net::UnixListener::bind(path).unwrap();
        let host = std::thread::spawn(move || {
            for reply in ["{\"ok\":true}\n", "nope\n"] {
                let (stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                std::io::BufReader::new(&stream)
                    .read_line(&mut line)
                    .unwrap();
                assert_eq!(line, "{\"type\":\"interrupt\"}\n");
                (&stream).write_all(reply.as_bytes()).unwrap();
            }
        });
        let asked = || ask(path, "{\"type\":\"interrupt\"}").unwrap();
        assert_eq!(asked(), json!({"ok": true}));
        assert_eq!(
            asked()["error"],
            "the host replied with something other than JSON"
        );
        host.join().unwrap();
        let _ = fs::remove_file(path);
        assert_eq!(ask(Path::new("target/no-host.sock"), "{}"), None);
    }

    /// Each line core's serveHost was sent, with its reply's error or the request it handled.
    #[test]
    fn requests_read_as_zod_reads_them() {
        let cases: Vec<(&str, Result<String, String>)> = vec![
            ("not json", Err("not JSON".to_owned())),
            ("[]", Err("not a host request: Invalid input: expected object, received array".to_owned())),
            ("1", Err("not a host request: Invalid input: expected object, received number".to_owned())),
            ("null", Err("not a host request: Invalid input: expected object, received null".to_owned())),
            ("\"x\"", Err("not a host request: Invalid input: expected object, received string".to_owned())),
            ("{}", Err("not a host request: Invalid discriminator value. Expected 'ping' | 'send' | 'allow' | 'deny' | 'interrupt' | 'model' | 'mode' | 'stop' | 'commands' | 'reads'".to_owned())),
            ("{\"type\":\"nope\"}", Err("not a host request: Invalid discriminator value. Expected 'ping' | 'send' | 'allow' | 'deny' | 'interrupt' | 'model' | 'mode' | 'stop' | 'commands' | 'reads'".to_owned())),
            ("{\"type\":5}", Err("not a host request: Invalid discriminator value. Expected 'ping' | 'send' | 'allow' | 'deny' | 'interrupt' | 'model' | 'mode' | 'stop' | 'commands' | 'reads'".to_owned())),
            ("{\"type\":\"send\"}", Err("not a host request: Invalid input: expected string, received undefined".to_owned())),
            ("{\"type\":\"send\",\"text\":\"\"}", Err("not a host request: Too small: expected string to have >=1 characters".to_owned())),
            ("{\"type\":\"send\",\"text\":5}", Err("not a host request: Invalid input: expected string, received number".to_owned())),
            ("{\"type\":\"send\",\"text\":\"hi\",\"extra\":1}", Ok("{\"type\":\"send\",\"text\":\"hi\"}".to_owned())),
            ("{\"type\":\"allow\"}", Err("not a host request: Invalid input: expected string, received undefined".to_owned())),
            ("{\"type\":\"allow\",\"requestId\":\"\"}", Err("not a host request: Too small: expected string to have >=1 characters".to_owned())),
            ("{\"type\":\"allow\",\"requestId\":\"r\"}", Err("not a host request: Invalid input: expected record, received undefined".to_owned())),
            ("{\"type\":\"allow\",\"requestId\":\"r\",\"input\":[]}", Err("not a host request: Invalid input: expected record, received array".to_owned())),
            ("{\"type\":\"allow\",\"requestId\":\"r\",\"input\":null}", Err("not a host request: Invalid input: expected record, received null".to_owned())),
            ("{\"type\":\"allow\",\"requestId\":\"r\",\"input\":{\"b\":1,\"2\":2,\"a\":[1.0,1e21]},\"permissions\":5}", Err("not a host request: Invalid input: expected array, received number".to_owned())),
            ("{\"permissions\":[{\"x\":1}],\"input\":{},\"requestId\":\"r\",\"type\":\"allow\",\"z\":1}", Ok("{\"type\":\"allow\",\"requestId\":\"r\",\"input\":{},\"permissions\":[{\"x\":1}]}".to_owned())),
            ("{\"type\":\"allow\",\"requestId\":\"r\",\"input\":{},\"permissions\":null}", Err("not a host request: Invalid input: expected array, received null".to_owned())),
            ("{\"type\":\"deny\",\"requestId\":\"r\"}", Err("not a host request: Invalid input: expected string, received undefined".to_owned())),
            ("{\"type\":\"deny\",\"requestId\":\"r\",\"message\":5}", Err("not a host request: Invalid input: expected string, received number".to_owned())),
            ("{\"message\":\"\",\"requestId\":\"r\",\"type\":\"deny\"}", Ok("{\"type\":\"deny\",\"requestId\":\"r\",\"message\":\"\"}".to_owned())),
            ("{\"type\":\"deny\",\"message\":\"m\"}", Err("not a host request: Invalid input: expected string, received undefined".to_owned())),
            ("{\"type\":\"model\"}", Err("not a host request: a model or an effort".to_owned())),
            ("{\"type\":\"model\",\"model\":\"\"}", Err("not a host request: Too small: expected string to have >=1 characters".to_owned())),
            ("{\"type\":\"model\",\"effort\":5}", Err("not a host request: Invalid input: expected string, received number".to_owned())),
            ("{\"effort\":\"high\",\"type\":\"model\",\"model\":\"opus\"}", Ok("{\"type\":\"model\",\"model\":\"opus\",\"effort\":\"high\"}".to_owned())),
            ("{\"type\":\"model\",\"model\":null}", Err("not a host request: Invalid input: expected string, received null".to_owned())),
            ("{\"type\":\"mode\"}", Err("not a host request: Invalid input".to_owned())),
            ("{\"type\":\"mode\",\"mode\":\"nope\"}", Err("not a host request: Invalid input".to_owned())),
            ("{\"type\":\"mode\",\"mode\":\"plan\"}", Ok("{\"type\":\"mode\",\"mode\":\"plan\"}".to_owned())),
            ("{\"type\":\"mode\",\"mode\":\"auto\"}", Ok("{\"type\":\"mode\",\"mode\":\"auto\"}".to_owned())),
            ("{\"type\":\"mode\",\"mode\":\"full-access\"}", Ok("{\"type\":\"mode\",\"mode\":\"full-access\"}".to_owned())),
            ("{\"type\":\"mode\",\"mode\":5}", Err("not a host request: Invalid input".to_owned())),
            ("{\"type\":\"ping\",\"x\":1}", Ok("{\"type\":\"ping\"}".to_owned())),
            ("{\"type\":\"interrupt\",\"x\":1}", Ok("{\"type\":\"interrupt\"}".to_owned())),
            ("{\"type\":\"reads\",\"tool\":\"mcp__tides__query\",\"x\":1}", Ok("{\"type\":\"reads\",\"tool\":\"mcp__tides__query\"}".to_owned())),
            ("{\"type\":\"stop\"}", Ok("{\"type\":\"stop\"}".to_owned())),
            ("{\"type\":\"send\",\"text\":\"a\",\"type\":\"ping\"}", Ok("{\"type\":\"ping\"}".to_owned())),
            ("{\"__proto__\":{\"type\":\"ping\"}}", Err("not a host request: Invalid discriminator value. Expected 'ping' | 'send' | 'allow' | 'deny' | 'interrupt' | 'model' | 'mode' | 'stop' | 'commands' | 'reads'".to_owned())),
        ];
        for (line, expected) in cases {
            let got = super::request(line).map(|r| crate::shared::formats::js_json::compact(&r));
            assert_eq!(got, expected, "{line}");
        }
    }
}
