//! The tools a server of an agent's own configuration lists, asked of it as the agent does.

use serde_json::{Value, json};

use crate::api::transport::Resolved;
use crate::api::{Request, Settings};

/// A server can be downloaded as it starts.
const TIMEOUT_MS: u64 = 30_000;

/// The tools of the server `set`, as an `mcp_config.json` has it; none when it does not answer, such as one that wants a
/// sign-in, whose keys only its agent has.
/// shortcut: the first page only, and no `cwd` or variables of the configuration; read them when a server needs one.
pub(crate) fn listed_tools(set: &Value) -> Option<Vec<Value>> {
    let words: Option<Vec<String>> = set["command"].as_str().map(|command| {
        let args = set["args"].as_array().into_iter().flatten();
        let args = args.filter_map(Value::as_str).map(str::to_owned);
        std::iter::once(command.to_owned()).chain(args).collect()
    });
    let address = ["serverUrl", "url", "httpUrl"];
    let address = address.iter().find_map(|key| set[*key].as_str());
    let (url, pairs) = match words {
        Some(_) => ("stdio:server", &set["env"]),
        None => (address?, &set["headers"]),
    };
    let row = |(key, value): (&String, &Value)| json!({"key": key, "value": value, "enabled": true, "description": ""});
    let mut rows: Vec<Value> = pairs.as_object().into_iter().flatten().map(row).collect();
    if words.is_none() {
        for (key, value) in [
            ("Content-Type", "application/json"),
            ("Accept", "application/json, text/event-stream"),
        ] {
            rows.push(row((&key.to_owned(), &json!(value))));
        }
    }
    let settings = Settings {
        follow_redirects: false,
        ..Settings::default()
    };
    let request = json!({
        "id": "tools", "name": "tools", "folder": "", "description": "", "body": "",
        "method": "POST", "url": url, "headers": rows,
        "client": {"kind": "MCP", "method": "tools/list"}, "settings": settings,
    });
    let request: Request = serde_json::from_value(request).ok()?;
    let Some(crate::api::protocol::Client::Mcp(config)) = &request.client else {
        return None;
    };
    let resolved = Resolved::new(&request, &[], &[]).ok()?;
    let mut tools = None;
    let sent = super::send(
        resolved,
        words.as_deref(),
        TIMEOUT_MS,
        config,
        &mut |event| {
            if event["method"] == "tools/list" && event["notice"] != true {
                tools = event["result"]["tools"].as_array().cloned();
            }
            Ok(())
        },
    );
    sent.ok().and(tools)
}
