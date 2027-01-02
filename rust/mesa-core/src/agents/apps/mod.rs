//! The apps an agent has in a folder, its connectors and MCP servers, and what its start is given to
//! keep one from it. They are read from the agent's own files: no server is started or asked, and
//! only names leave this module.

mod antigravity;
mod claude;
mod codex;

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;

/// Where an agent has an app from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Origin {
    Connector,
    User,
    /// Claude Code's, of one project and this person alone.
    Local,
    Project,
    Plugin,
}

impl Origin {
    pub fn word(self) -> &'static str {
        match self {
            Origin::Connector => "connector",
            Origin::User => "user",
            Origin::Local => "local",
            Origin::Project => "project",
            Origin::Plugin => "plugin",
        }
    }
}

pub(crate) struct App {
    /// As its agent names it.
    pub name: String,
    pub origin: Origin,
    /// None when the agent's files do not say.
    pub signed_in: Option<bool>,
    /// The agent's own settings keep it off.
    pub disabled: bool,
    /// Codex's: the connector's or the plugin's id.
    id: Option<String>,
    /// Codex's: a server at an address, not a command.
    remote: bool,
    /// Codex's: the settings that undo what it was told to let the app do unasked.
    approved: Vec<String>,
}

/// What an agent has, and why a file of its did not read.
#[derive(Default)]
pub(crate) struct Listed {
    pub apps: Vec<App>,
    pub problem: Option<Failure>,
}

impl Listed {
    /// Refused when a file did not read, as it could name an app to turn off.
    fn whole(self) -> Result<Self, Failure> {
        let Some(problem) = self.problem else {
            return Ok(self);
        };
        let message = format!("its apps cannot be turned off: {}", problem.message);
        Err(Failure::new(problem.code, message))
    }

    /// What `parse` makes of the file, null with none; one that does not read is the problem.
    fn read(&mut self, file: &Path, parse: impl FnOnce(&str) -> Option<Value>) -> Value {
        let parsed = match std::fs::read_to_string(file) {
            Ok(text) => {
                parse(&text).ok_or_else(|| Failure::usage("Could not parse MCP configuration"))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Value::Null,
            Err(_) => Err(Failure::internal("Cannot read MCP configuration")),
        };
        parsed.unwrap_or_else(|failure| {
            self.problem.get_or_insert(failure);
            Value::Null
        })
    }

    fn json(&mut self, file: &Path) -> Value {
        // Antigravity's own is empty until a server is added.
        self.read(file, |text| match text.trim().is_empty() {
            true => Some(Value::Null),
            false => serde_json::from_str(text).ok(),
        })
    }

    fn servers(&mut self, servers: &Value, origin: Origin) {
        for (name, set) in servers.as_object().into_iter().flatten() {
            self.apps.push(App {
                name: name.clone(),
                origin,
                signed_in: None,
                disabled: set["enabled"] == false || set["disabled"] == true,
                id: None,
                remote: set.get("url").is_some(),
                approved: codex::approved(set),
            });
        }
    }
}

/// The apps of `agent` in `folders`: the one it works in, and its project's when that is another.
pub(crate) fn listed(agent: &str, folders: &[&str]) -> Result<Listed, Failure> {
    match agent {
        "claude" => Ok(claude::listed(folders, false)),
        "codex" => Ok(codex::listed(folders)),
        "antigravity" => Ok(antigravity::listed(folders)),
        _ => Err(Failure::usage("No MCP configuration for this agent")),
    }
}

/// Each of `folders` and every folder above it, once.
pub(crate) fn upward<'a>(folders: &[&'a str]) -> Vec<&'a Path> {
    let mut all: Vec<&Path> = Vec::new();
    for dir in folders
        .iter()
        .flat_map(|folder| Path::new(*folder).ancestors())
    {
        if !all.contains(&dir) {
            all.push(dir);
        }
    }
    all
}

/// The servers of the plugin in `install`: its `.mcp.json`, and what its manifest names.
fn plugin_servers(install: &Path, manifest: &str) -> Map<String, Value> {
    use crate::shared::state::read_object;
    let of_file = |file: PathBuf| {
        let mut all = read_object(&file);
        match all.remove("mcpServers") {
            Some(Value::Object(servers)) => servers,
            _ => all,
        }
    };
    let mut servers = of_file(install.join(".mcp.json"));
    let named = read_object(&install.join(manifest)).remove("mcpServers");
    let named = match named {
        Some(Value::Array(all)) => all,
        other => other.into_iter().collect(),
    };
    for one in named {
        match one {
            Value::String(path) => servers.extend(of_file(install.join(path))),
            Value::Object(own) => servers.extend(own),
            _ => {}
        }
    }
    servers
}

/// The app's own name in `name`, without what an agent puts before it.
pub(crate) fn label(name: &str) -> &str {
    let plugin = name.strip_prefix("plugin:").and_then(|n| n.split_once(':'));
    let bare = name
        .strip_prefix(claude::CONNECTOR)
        .or(plugin.map(|(_, n)| n));
    bare.unwrap_or(name)
}

/// What two agents' names of one app have in common: `claude.ai Tide Desk` and `tide-desk`.
pub(crate) fn key(name: &str) -> String {
    let plain: String = label(name)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    if plain.is_empty() {
        return name.to_owned();
    }
    plain.to_lowercase()
}

/// One of `appsOff`, as a bot's and a session's record keep it.
pub(crate) fn kept(app: &App) -> Value {
    let mut off = json!({"name": app.name});
    if let Some(id) = app.id.as_ref().filter(|_| app.origin == Origin::Connector) {
        off["connector"] = json!(id);
    }
    off
}

/// Why `app` cannot be kept from a session of `agent`, when its others can.
pub(crate) fn fixed(agent: &str, app: &App) -> Option<String> {
    (agent == "antigravity").then(|| antigravity::fixed(app))?
}

/// What an agent's start is given so that it has none of some apps.
#[derive(Default, Debug)]
pub(crate) struct Denied {
    /// Claude Code's `deniedMcpServers`.
    pub claude: Option<Value>,
    /// Codex's words, `-c` and a setting by turns.
    pub codex: Vec<String>,
}

impl Denied {
    /// `command`, which starts with `program`, with Codex's words after it. Refused when it does not,
    /// as its agent would have the apps.
    pub fn on_codex(&self, command: String, program: &str) -> Result<String, Failure> {
        if self.codex.is_empty() {
            return Ok(command);
        }
        let words = self
            .codex
            .iter()
            .map(|w| crate::shared::process::shell_word(w));
        let words = words.collect::<Vec<_>>().join(" ");
        command
            .split_once(program)
            .map(|(before, rest)| format!("{before}{program}{words} {rest}"))
            .ok_or_else(|| Failure::internal("the bot's apps could not be turned off"))
    }
}

/// What keeps the apps `off`, an `appsOff`, from `agent` started in `folders`, and from one that only reads
/// (`only_reads`) what Codex was once told to let an app do unasked; refused when nothing does.
/// Antigravity's is its own folder, which only its host gives it. Nothing is read with neither.
pub(crate) fn denied(
    agent: &str,
    folders: &[&str],
    off: Option<&Value>,
    only_reads: bool,
) -> Result<Denied, Failure> {
    let off = off.and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    if off.is_empty() && !(only_reads && agent == "codex") {
        return Ok(Denied::default());
    }
    match agent {
        "claude" => Ok(Denied {
            claude: Some(claude::denied(folders, off)),
            ..Denied::default()
        }),
        "codex" => Ok(Denied {
            codex: codex::denied(folders, off, only_reads)?,
            ..Denied::default()
        }),
        "antigravity" => antigravity::checked(folders, off).map(|()| Denied::default()),
        "terminal" => Ok(Denied::default()),
        _ => Err(Failure::new(
            "agent_unavailable",
            "this agent's apps cannot be turned off",
        )),
    }
}

fn names(off: &[Value]) -> impl Iterator<Item = &str> {
    off.iter().filter_map(|app| app["name"].as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_app_has_one_key_whatever_its_agent_calls_it() {
        for name in ["claude.ai Tide Desk", "plugin:cove:tide-desk", "tide_desk"] {
            assert_eq!(key(name), "tidedesk", "{name}");
        }
        assert_eq!(label("plugin:cove:tide-desk"), "tide-desk");
        assert_ne!(key("--"), key("__"));
    }

    #[test]
    fn nothing_is_given_with_nothing_off() {
        for none in [None, Some(&json!([]))] {
            let given = denied("codex", &["/"], none, false).unwrap();
            assert!(given.claude.is_none() && given.codex.is_empty());
        }
        assert!(
            denied(
                "other",
                &["/"],
                Some(&json!([{"name": "tide-desk"}])),
                false
            )
            .is_err()
        );
    }

    #[test]
    fn a_codex_line_that_is_not_codexs_is_refused() {
        let denied = Denied {
            codex: vec!["-c".into(), "a={b=1}".into()],
            ..Denied::default()
        };
        let line = denied
            .on_codex("codex --no-daemon hi".into(), "codex ")
            .unwrap();
        assert_eq!(line, "codex '-c' 'a={b=1}' --no-daemon hi");
        assert!(denied.on_codex("other hi".into(), "codex ").is_err());
    }
}
