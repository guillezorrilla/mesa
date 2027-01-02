//! One thing a `mesa bots` command does to each of several it names, every one on its own, so one that
//! fails holds up no other and the answer says which.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// `of` done for the one `call` names by its `key`, answered as itself, or `each` of several.
pub(super) fn one_or_each(
    call: &Call,
    key: &str,
    of: impl Fn(&str) -> Result<(Value, String), Failure>,
) -> Result<ExitCode, Failure> {
    if !call.rest("more").is_empty() {
        return each(call, key, of);
    }
    let (data, text) = of(call.arg(key))?;
    Ok(say_data(call.json, &data, &text))
}

/// `of` done for every `key` (a bot's name, a chat's session, an item's id) `call` names, each with its own result;
/// exits 2 when one failed.
pub(super) fn each(
    call: &Call,
    key: &str,
    of: impl Fn(&str) -> Result<(Value, String), Failure>,
) -> Result<ExitCode, Failure> {
    let mut names: Vec<&str> = Vec::new();
    let more = call.rest("more").iter().map(String::as_str);
    for name in std::iter::once(call.arg(key)).chain(more) {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            names.push(name);
        }
    }
    let mut items = Vec::new();
    let mut lines = Vec::new();
    for name in names {
        match of(name) {
            Ok((result, said)) => {
                lines.push(format!("{name}: {said}"));
                items.push(json!({key: name, "ok": true, "result": result}));
            }
            Err(failure) => {
                lines.push(format!("{name}: {}", failure.message));
                let error = json!({"code": failure.code, "message": failure.message});
                items.push(json!({key: name, "ok": false, "error": error}));
            }
        }
    }
    let failed = items.iter().any(|i| i["ok"] == false);
    let code = say_data(call.json, &json!({"items": items}), &lines.join("\n"));
    Ok(if failed { ExitCode::from(2) } else { code })
}
