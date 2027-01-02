//! What the MCP servers of one Antigravity launch say of their tools: it knows which only read and does not tell.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

/// Shorter than the hook that asks waits for its host.
const WAIT: Duration = Duration::from_secs(4);

#[derive(Default)]
pub(crate) struct Servers {
    /// Each as Antigravity names it.
    all: Map<String, Value>,
    /// What each said of its tools, null while it is asked.
    said: Arc<Mutex<HashMap<String, Value>>>,
}

impl Servers {
    /// Of two with one name, Mesa cannot tell which answers, so neither is asked.
    pub fn add(&mut self, servers: Map<String, Value>) {
        for (name, set) in servers {
            let twice = self.all.contains_key(&name);
            self.all.insert(name, if twice { Value::Null } else { set });
        }
    }

    /// Those of the plugin in `folder`.
    pub fn of_plugin(&mut self, folder: &Path, servers: Map<String, Value>) {
        let plugin = folder.file_name().unwrap_or_default().to_string_lossy();
        let named = servers
            .into_iter()
            .map(|(name, set)| (format!("{plugin}_{name}"), set));
        self.add(named.collect());
    }

    /// What those that `tool` can be of, as `connector` names one, say of their tools, as Claude Code's
    /// `mcp_status`: Antigravity knows which only read and does not tell. One that is slow to start is not in it
    /// yet, and is the next time.
    pub fn connectors(&self, tool: &str) -> Value {
        let named = self.all.iter();
        let named: Vec<_> = named
            .filter(|(name, _)| tool.starts_with(&connector(name, "")))
            .collect();
        for (name, set) in &named {
            self.ask(name, set);
        }
        let until = Instant::now() + WAIT;
        let waits = || {
            named
                .iter()
                .any(|(name, _)| heard(&self.said).get(*name) == Some(&Value::Null))
        };
        while waits() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        let said = heard(&self.said);
        let servers = named
            .iter()
            .map(|(name, _)| json!({"name": name, "tools": said.get(*name)}));
        json!({"mcpServers": servers.collect::<Vec<_>>()})
    }

    fn ask(&self, name: &str, set: &Value) {
        if heard(&self.said).contains_key(name) {
            return;
        }
        heard(&self.said).insert(name.to_owned(), Value::Null);
        let (said, name, set) = (self.said.clone(), name.to_owned(), set.clone());
        std::thread::spawn(move || {
            let reads = |t: &Value| json!({"readOnly": t["annotations"]["readOnlyHint"] == true});
            let tools = crate::api::protocol::listed_tools(&set).map(|tools| {
                let tools = tools
                    .iter()
                    .map(|t| json!({"name": t["name"], "annotations": reads(t)}));
                tools.collect::<Value>()
            });
            match tools {
                Some(tools) => heard(&said).insert(name, tools),
                None => heard(&said).remove(&name),
            }
        });
    }
}

fn heard(said: &Mutex<HashMap<String, Value>>) -> MutexGuard<'_, HashMap<String, Value>> {
    said.lock().unwrap_or_else(|e| e.into_inner())
}

/// The tool `tool` of `server`, as Claude Code names one.
pub(crate) fn connector(server: &str, tool: &str) -> String {
    use crate::agents::claude::connectors::in_tool;
    format!("mcp__{}__{}", in_tool(server), in_tool(tool))
}
