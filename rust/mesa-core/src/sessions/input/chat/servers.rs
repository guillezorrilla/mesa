//! Only server names and disable flags leave the agent configuration.
use crate::agents::apps::{self, Origin};
use crate::cli::{dispatch::Call, output::Failure};
use crate::sessions::{
    host::{mode_kept, session},
    start::launch,
};
use serde_json::{Map, Value, json};

pub(super) fn configured(
    call: &Call,
    agent: &str,
    record: &Map<String, Value>,
) -> Result<Value, Failure> {
    let dir = record
        .get("project")
        .and_then(Value::as_str)
        .and_then(|name| launch::project_dir(call, name)?.ok().flatten());
    let folder = launch::folder_of(record, dir.as_deref()).ok();
    let folders: Vec<&str> = folder.as_deref().into_iter().collect();
    let found = apps::listed(agent, &folders)?;
    if let Some(problem) = found.problem {
        return Err(problem);
    }
    let source = |origin: Origin| match origin {
        Origin::User => Some("User"),
        Origin::Local => Some("Local"),
        Origin::Project => Some("Project"),
        Origin::Connector | Origin::Plugin => None,
    };
    let configured = found.apps.iter().filter_map(|app| {
        Some(json!({"name": app.name, "source": source(app.origin)?, "disabled": app.disabled}))
    });
    let mut rows: Vec<Value> = configured.collect();
    if agent == "claude" {
        let file = session::journal_file(call, call.arg("session"));
        let text = session::read_journal(&file)
            .ok_or_else(|| Failure::internal("Cannot read the session journal"))?;
        let since = mode_kept::started_at(record);
        let init = text
            .lines()
            .rev()
            .filter(|line| line.contains("\"init\""))
            .find_map(|line| {
                let mut row = serde_json::from_str::<Value>(line).ok()?;
                let event = &row["event"];
                (row["at"].as_str()? >= since
                    && event["type"] == "system"
                    && event["subtype"] == "init")
                    .then(|| row["event"].take())
            });
        if let Some(servers) = init
            .as_ref()
            .and_then(|event| event["mcp_servers"].as_array())
        {
            for server in servers {
                let Some(name) = server["name"].as_str() else {
                    continue;
                };
                // A server error can include secrets. Expose only the known status.
                let status = match server["status"].as_str() {
                    Some("connected") => "Connected",
                    Some("failed") => "Failed",
                    Some("pending") => "Pending",
                    Some("needs-auth") => "Sign-in required",
                    Some("disabled") => "Disabled",
                    _ => continue,
                };
                rows.push(json!({"source":"Session","name":name,"status":status,"disabled":status=="Disabled"}));
            }
        }
    }
    Ok(Value::Array(rows))
}
