//! sessions/input/browser-annotation.ts for a session's page element: `browser select` and
//! `browser clear` record or drop it; `browser annotate-preview` answers only its refusals, since
//! a preview asks the owning webview over its socket (the original's).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    if let Some(code) = crate::lookups::session(call, id) {
        return Some(code);
    }
    let dir = crate::profile::path(call, "sessions")?;
    let dir = Path::new(&dir);
    if call.name == "browser clear" {
        let written = crate::records::update(dir, id, |_| vec![("browserSelection", None)])?;
        return Some(match written {
            Ok(_) => say_data(json, &json!({"cleared": true}), "browser selection cleared"),
            Err(message) => fail(json, "not_found", &message),
        });
    }
    let record = crate::records::find(dir, id)?.ok()??;
    let (source, revision) = match selection(call, &record)? {
        Ok(selected) => selected,
        Err(message) => return Some(usage_error(json, &message)),
    };
    if call.name == "browser select" {
        let pid = call.values.value("owner-pid")?;
        let pid = pid
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| pid.parse::<u64>().ok())?
            .filter(|p| (1..=9_007_199_254_740_991).contains(p));
        let Some(pid) = pid else {
            return Some(usage_error(json, "browser owner PID is invalid"));
        };
        let socket = call.values.value("owner-socket")?;
        if !socket.starts_with('/') || socket.contains('\0') {
            return Some(usage_error(json, "browser owner socket is invalid"));
        }
        let selected =
            json!({"source": source, "revision": revision, "ownerPid": pid, "ownerSocket": socket});
        crate::records::update(dir, id, |_| vec![("browserSelection", Some(selected))])?.ok()?;
        let data = json!({"source": source, "revision": revision});
        return Some(say_data(json, &data, &format!("selected element for {id}")));
    }
    // annotate-preview: previewBrowserAnnotation's checks, then the webview's (the original's).
    let comment = call.values.value("comment")?;
    if crate::schema::js_trim(comment).is_empty() || comment.contains('\0') || comment.len() > 4096
    {
        let message = "annotation comment must be 1-4096 bytes and contain no NUL";
        return Some(usage_error(json, message));
    }
    let current = record.get("browserSelection");
    let held = current.is_some_and(|c| {
        c["source"] == source.as_str()
            && c["revision"] == revision.as_str()
            && c["ownerPid"].as_f64().is_some_and(crate::process::alive)
    });
    if !held {
        let message = "the browser selection changed; pick the element again";
        return Some(fail(json, "locked", message));
    }
    None
}

/// `browserSelection`: the selection's source and revision hashes, core's usage refusal, or
/// `None` for an address browser_open.rs does not vouch for.
fn selection(call: &Call, record: &Map<String, Value>) -> Option<Result<(String, String), String>> {
    let refuse = |m: &str| Some(Err(m.to_owned()));
    if record.get("kind").and_then(Value::as_str) != Some("interactive")
        || record.get("agent").and_then(Value::as_str) == Some("terminal")
    {
        return refuse("browser feedback needs an interactive agent session");
    }
    if call.values.value("selection-profile")? != crate::profile::name(call)? {
        return refuse("the browser selection belongs to another Mesa profile");
    }
    let selector = call.values.value("selector")?;
    if crate::schema::js_trim(selector).is_empty()
        || selector.contains('\0')
        || selector.len() > 512
    {
        return refuse("selected element needs a selector under 512 bytes");
    }
    let (title, text) = (call.values.value("title")?, call.values.value("text")?);
    if title.contains('\0') || title.len() > 256 {
        return refuse("page title exceeds 256 bytes or contains NUL");
    }
    if text.contains('\0') || text.len() > 1024 {
        return refuse("selected element text exceeds 1 KiB or contains NUL");
    }
    let url = crate::browser_open::href(call.values.value("url")?)?;
    if url.len() > 2048 {
        return refuse("browser URL must be http or https without credentials, under 2 KiB");
    }
    let sha = |v: Value| -> String {
        Sha256::digest(v.to_string().as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    Some(Ok((sha(json!([url, selector])), sha(json!([title, text])))))
}
