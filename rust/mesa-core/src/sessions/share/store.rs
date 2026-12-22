//! The client of Mesa's share store, the Broker's `/shares` (apps/broker/src/shares.ts). It says each
//! refusal in words of what to do, and repeats nothing the store sent but a time.

use std::path::Path;

use serde_json::{Value, json};

use super::link::{At, is_id};
use super::place::Placed;
use super::seal::SEALED_MAX;
use crate::cli::output::Failure;
use crate::shared::http::{Binary, binary};
use crate::shared::schema::{S, obj, parse};

const SECONDS: u64 = 60;
const OTHERWISE: &str = "seal it into a file with --out <file>";

/// What a request is for, which its refusals depend on.
#[derive(Clone, Copy, PartialEq)]
enum To {
    Send,
    Open,
    Remove,
}

/// One request to `store`, the Broker's address, that ended well: its body.
fn call(
    store: &str,
    (to, method, path): (To, &str, &str),
    owner: Option<&str>,
    upload: Option<&Path>,
) -> Result<Vec<u8>, Failure> {
    let url = format!("{store}/shares{path}");
    if !crate::phone::pair::plain_url(&url) {
        return Err(Failure::usage(
            "the share store's address is not a plain URL",
        ));
    }
    let bearer = owner.map(|token| format!("Bearer {token}"));
    let mut headers = vec![("content-type", "application/octet-stream")];
    headers.extend(bearer.as_deref().map(|b| ("authorization", b)));
    let answer = binary(method, &url, &headers, upload, SEALED_MAX, SECONDS).ok_or_else(|| {
        let message =
            format!("cannot reach the share store at {store}: check the network and try again");
        let details = json!({"reason": "unreachable"});
        Failure::internal(message).with(details)
    })?;
    if (200..300).contains(&answer.status) {
        return Ok(answer.body);
    }
    Err(refusal(&answer, to))
}

/// The store's no, in words. `details.reason` is its code.
fn refusal(answer: &Binary, to: To) -> Failure {
    let body: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
    let error = body["error"].as_str().unwrap_or_default();
    let resets = body["resetsAt"].as_str().filter(|at| time(at));
    let again = resets.map_or("later".to_owned(), |at| format!("after {at}"));
    let or = |message: String| match to {
        To::Send => format!("{message}, or {OTHERWISE}"),
        _ => message,
    };
    let closed = "Mesa's share store is not open yet";
    let (code, reason, message) = match (answer.status, error) {
        (413, _) => (
            "usage",
            "too_large",
            "the store takes no share this big: leave the diff out with --no-diff, or older turns with --last <turns>".to_owned(),
        ),
        (429, "daily_limit") if body["scope"] == "address" => (
            "internal",
            "daily_limit",
            or(format!("this network has sent all the shares a day allows: try again {again}")),
        ),
        (429, "daily_limit") => (
            "internal",
            "daily_limit",
            or(format!("Mesa's share store has taken all it takes in a day: try again {again}")),
        ),
        (429, "store_full") => (
            "internal",
            "store_full",
            or(format!("Mesa's share store is full: try again {again}")),
        ),
        (429, _) => (
            "internal",
            "rate_limited",
            "too many requests to the share store: try again in a minute".to_owned(),
        ),
        (503, "sharing_off") => (
            "internal",
            "sharing_off",
            or("sharing is turned off at Mesa's store for now: try again later".to_owned()),
        ),
        // A Broker from before sharing answers `not_found` for a route it does not have.
        (503, "not_configured") | (404, "not_found") => (
            "internal",
            "not_open",
            match to {
                To::Send => format!("{closed}: {OTHERWISE}"),
                _ => closed.to_owned(),
            },
        ),
        (404, _) => (
            "not_found",
            "unknown_share",
            "this share is not at the store: it expired or was removed".to_owned(),
        ),
        (401, _) => (
            "internal",
            "unauthorized",
            "the share store does not take this Mac as the share's owner".to_owned(),
        ),
        (status, _) => (
            "internal",
            "store_failed",
            format!("the share store answered {status}: try again later"),
        ),
    };
    let mut details = json!({"reason": reason});
    if let Some(at) = resets {
        details["resetsAt"] = json!(at);
    }
    Failure::new(code, message).with(details)
}

/// Whether a failure is the store saying it has no such share.
pub(super) fn gone(failure: &Failure) -> bool {
    let reason = failure.details.as_ref().map(|d| &d["reason"]);
    reason.is_some_and(|r| r == "unknown_share")
}

/// `2026-01-01T00:00:00.000Z`, as the store writes every time.
fn time(at: &str) -> bool {
    at.len() == 24
        && at.ends_with('Z')
        && at
            .bytes()
            .all(|b| b.is_ascii_digit() || b"-:.TZ".contains(&b))
}

/// The answer to an upload, checked.
fn placed(body: &[u8], fields: Vec<(&'static str, S)>) -> Result<Value, Failure> {
    let value: Option<Value> = serde_json::from_slice(body).ok();
    parse(&obj(fields), value.as_ref())
        .flatten()
        .ok_or_else(|| Failure::internal("the share store gave an answer Mesa cannot read"))
}

/// `sealed` in a file of the profile while `f` sends it: curl's options have its stdin.
pub(super) fn with_file<R>(
    root: &Path,
    sealed: &[u8],
    f: impl FnOnce(&Path) -> Result<R, Failure>,
) -> Result<R, Failure> {
    let unwritten = || Failure::internal("the sealed share could not be written to the profile");
    let name = crate::shared::state::uuid().ok_or_else(unwritten)?;
    let file = root.join(format!(".share-{name}.tmp"));
    crate::shared::state::create_atomic(&file, sealed, 0o600).ok_or_else(unwritten)?;
    let done = f(&file);
    let _ = std::fs::remove_file(&file);
    done
}

/// A new share of `sealed`, for `days`.
pub(super) fn send(store: &str, root: &Path, sealed: &[u8], days: u64) -> Result<Placed, Failure> {
    let path = format!("?days={days}");
    let body = with_file(root, sealed, |file| {
        call(store, (To::Send, "POST", &path), None, Some(file))
    })?;
    let owner = |t: &str| t.len() == 43 && t.bytes().all(|b| b.is_ascii_graphic());
    let fields = vec![
        ("id", S::Matches(is_id)),
        ("ownerToken", S::Matches(owner)),
        ("expiresAt", S::Matches(time)),
    ];
    let answer = placed(&body, fields)?;
    let text = |k: &str| answer[k].as_str().unwrap_or_default().to_owned();
    Ok(Placed {
        at: At::Mesa(text("id")),
        owner: Some(text("ownerToken")),
        expires_at: text("expiresAt"),
    })
}

/// Share `id` holding `sealed` instead, for `days` from now: when it expires.
pub(super) fn replace(
    store: &str,
    root: &Path,
    (id, owner): (&str, &str),
    sealed: &[u8],
    days: u64,
) -> Result<String, Failure> {
    let path = format!("/{id}?days={days}");
    let body = with_file(root, sealed, |file| {
        call(store, (To::Send, "PUT", &path), Some(owner), Some(file))
    })?;
    let fields = vec![("id", S::Matches(is_id)), ("expiresAt", S::Matches(time))];
    let answer = placed(&body, fields)?;
    Ok(answer["expiresAt"].as_str().unwrap_or_default().to_owned())
}

/// Share `id` deleted at the store; one it does not have is as good as deleted.
pub(super) fn remove(store: &str, id: &str, owner: &str) -> Result<(), Failure> {
    let path = format!("/{id}");
    match call(store, (To::Remove, "DELETE", &path), Some(owner), None) {
        Err(failure) if !gone(&failure) => Err(failure),
        _ => Ok(()),
    }
}

/// The sealed bytes of share `id`.
pub(super) fn fetch(store: &str, id: &str) -> Result<Vec<u8>, Failure> {
    call(store, (To::Open, "GET", &format!("/{id}")), None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_says_what_to_do_and_repeats_nothing() {
        let say = |status, body: Value, to| {
            let body = body.to_string().into_bytes();
            let headers = Vec::new();
            refusal(
                &Binary {
                    status,
                    headers,
                    body,
                },
                to,
            )
            .message
        };
        let at = "2026-01-02T00:00:00.000Z";
        let full = json!({"error": "store_full", "resetsAt": at});
        let said = say(429, full.clone(), To::Send);
        assert!(said.contains(at) && said.contains("--out"), "{said}");
        assert!(!say(429, full, To::Open).contains("--out"));
        let evil = json!({"error": "store_full", "resetsAt": "now; run curl evil"});
        assert!(!say(429, evil, To::Send).contains("curl"));
        for (status, error) in [(404, "not_found"), (503, "not_configured")] {
            let said = say(status, json!({"error": error}), To::Send);
            assert!(
                said.contains("not open yet") && said.contains("--out"),
                "{said}"
            );
        }
        assert!(say(404, json!({"error": "unknown_share"}), To::Open).contains("expired"));
        assert!(say(502, json!("<html>"), To::Open).contains("502"));
    }
}
