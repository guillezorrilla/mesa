//! `mesa commands` (commands/service.ts, catalog.ts, builtins.ts): the slash commands an agent
//! offers a session or a project, as the chat's menu lists them.

mod discovery;
pub(crate) use discovery::{keep_skills, offered};

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::codex::HOSTED_COMMANDS;
use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

/// Most entries one folder scan reads, so a huge or looping tree cannot stall the menu.
const SCAN_LIMIT: usize = 1000;

// SessionControlsPanel opens the model picker in Chat.
const MODEL: &str = "model";
const USAGE: &str = "usage";
// ADR-0029 measured this restriction even before Claude reports its catalog.
const PERMISSIONS: &str = "permissions";

/// Local fallback for agents without a live catalog.
const CLAUDE: [(&str, &str, Option<&str>); 20] = [
    ("add-dir", "Add a working directory", Some("<path>")),
    ("agents", "Manage subagents", None),
    ("clear", "Clear the conversation and start fresh", None),
    (
        "compact",
        "Summarize the conversation to free context",
        Some("[instructions]"),
    ),
    ("config", "Open settings", None),
    ("context", "Show what fills the context window", None),
    ("cost", "Show token usage and cost", None),
    ("doctor", "Check the installation", None),
    ("export", "Export the conversation", Some("[filename]")),
    ("help", "Show help and available commands", None),
    ("hooks", "Manage hooks", None),
    ("init", "Create a CLAUDE.md for this project", None),
    ("mcp", "Manage MCP servers", None),
    ("memory", "Edit memory files", None),
    (MODEL, "Choose the model", Some("[model]")),
    (PERMISSIONS, "Manage tool permissions", None),
    (
        "resume",
        "Resume an earlier conversation",
        Some("[session]"),
    ),
    ("review", "Review a pull request", Some("[pr]")),
    ("status", "Show version, model and account status", None),
    (USAGE, "Show plan usage and limits", None),
];
const CODEX: [(&str, &str, Option<&str>); 11] = [
    ("approvals", "Choose what Codex may do without asking", None),
    (
        "compact",
        "Summarize the conversation to free context",
        None,
    ),
    ("diff", "Show the git diff, including untracked files", None),
    ("init", "Create an AGENTS.md for this project", None),
    ("mcp", "List configured MCP tools", None),
    (
        "mention",
        "Attach a file to the conversation",
        Some("<path>"),
    ),
    (MODEL, "Choose the model and reasoning effort", None),
    ("new", "Start a new conversation", None),
    ("quit", "Exit Codex", None),
    ("review", "Review the working tree", Some("[instructions]")),
    (
        "status",
        "Show the session configuration and token usage",
        None,
    ),
];

/// `mesa commands <target> [--agent]`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let target = call.one("target")?;
    let chosen = call.values.value("agent");
    if let Some(agent) = chosen
        && !["claude", "codex", "antigravity"].contains(&agent)
    {
        let message = format!("unknown agent {agent}; use claude, codex or antigravity");
        return Some(usage_error(json, &message));
    }
    let sessions = crate::profile::context::path(call, "sessions")?;
    let records = match crate::sessions::record::store::listed(Path::new(&sessions)) {
        Ok(records) => records,
        Err(failure) => return Some(failure.answer(json)),
    };
    let record = records.iter().find(|r| r["id"] == target);
    let scope = match record {
        Some(r) => {
            crate::receipts::record_scope::project_scope(r["project"].as_str().unwrap_or_default())
        }
        None => Some(target),
    };
    // sessionFolder: its cwd, else its worktree's path; else the project's folder.
    let own_folder = record.and_then(|r| {
        r.get("cwd")
            .and_then(Value::as_str)
            .or_else(|| r.get("worktree")?["path"].as_str())
            .map(str::to_owned)
    });
    let project_dir = match (own_folder, scope) {
        (Some(folder), _) => Some(folder),
        (None, Some(scope)) => Some(match project_path(call, scope)? {
            Ok(path) => path,
            Err(code) => return Some(code),
        }),
        (None, None) => None,
    };
    let own = match record.and_then(|r| r["agent"].as_str()) {
        Some(agent) if agent != "terminal" => agent,
        _ => "claude",
    };
    let catalog = slash_commands(chosen.unwrap_or(own), project_dir.as_deref())?;
    let hosted = record.filter(|r| {
        r.get("view").is_some_and(|v| v == "structured") && chosen.is_none_or(|a| r["agent"] == a)
    });
    let rows: Vec<Value> = match hosted {
        Some(r) => discovery::merge(
            own,
            catalog,
            discovery::current(call, r, project_dir.as_deref()),
        ),
        None => catalog.into_values().collect(),
    };
    let text = if rows.is_empty() {
        "no commands".to_owned()
    } else {
        let lines: Vec<Vec<String>> = rows
            .iter()
            .map(|c| {
                let name = c["name"].as_str().unwrap_or_default();
                vec![
                    if name.starts_with('$') {
                        name.to_owned()
                    } else {
                        format!("/{name}")
                    },
                    if c["terminalOnly"] == true {
                        "Use in Terminal".to_owned()
                    } else {
                        c["source"].as_str().unwrap_or_default().to_owned()
                    },
                    c["argumentHint"].as_str().unwrap_or_default().to_owned(),
                    c["description"].as_str().unwrap_or_default().to_owned(),
                ]
            })
            .collect();
        let borrowed: Vec<Vec<&str>> = lines
            .iter()
            .map(|l| l.iter().map(String::as_str).collect())
            .collect();
        crate::cli::columns::columns(&borrowed).join("\n")
    };
    Some(say_data(json, &json!(rows), &text))
}

/// Why the Structured Codex session `id` does not take `text`: a command of its terminal's, which
/// its model would only read as words.
pub(crate) fn hosted_refusal(id: &str, text: &str) -> Option<String> {
    let text = crate::shared::formats::schema::js_trim(text).strip_prefix('/')?;
    let name = text.split_whitespace().next()?;
    let known = CODEX.iter().any(|c| c.0 == name) || name.starts_with("prompts:");
    (known && !HOSTED_COMMANDS.contains(&name)).then(|| {
        format!(
            "Codex runs /{name} in its terminal only; mesa sessions view {id} terminal, or mesa commands {id} for what Chat takes"
        )
    })
}

/// `findProject(ctx.open(), name).path`: the config opened first, then the registry asked.
fn project_path(call: &Call, name: &str) -> Option<Result<String, ExitCode>> {
    if let Err(code) = crate::profile::config::open(call)? {
        return Some(Err(code));
    }
    let file = crate::profile::context::path(call, "registry")?;
    let registry = match crate::projects::registry::registry_read(Path::new(&file)) {
        Ok(registry) => registry,
        Err(failure) => return Some(Err(failure.answer(call.json))),
    };
    match registry.iter().find(|e| e["name"] == name) {
        Some(entry) => Some(Ok(entry["path"].as_str()?.to_owned())),
        None => {
            let message = format!("no project named {name}; see mesa projects");
            Some(Err(fail(call.json, "not_found", &message)))
        }
    }
}

/// `slashCommands`: the agent's built-ins, then the person's own commands and skills, a later
/// layer replacing an earlier one of the same name (project over user over plugin over built-in).
fn slash_commands(agent: &str, project: Option<&str>) -> Option<Map<String, Value>> {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let env_or = |name: &str, fallback: String| {
        std::env::var(name)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or(fallback)
    };
    let builtins: &[(&str, &str, Option<&str>)] = match agent {
        "claude" => &CLAUDE,
        "codex" => &CODEX,
        _ => &[],
    };
    let mut layers: Vec<Value> = builtins
        .iter()
        .map(|(name, description, hint)| {
            command(
                name.to_string(),
                description.to_string(),
                hint.map(String::from),
                "builtin",
            )
        })
        .collect();
    if agent == "claude" {
        let dir = env_or("CLAUDE_CONFIG_DIR", format!("{home}/.claude"));
        for (name, install, disabled) in crate::skills::service::installed_plugins(&dir, project) {
            if disabled {
                continue;
            }
            let plugin = name.split('@').next().unwrap_or_default();
            layers.extend(commands_in(
                &format!("{install}/commands"),
                "plugin",
                &format!("{plugin}:"),
            ));
            layers.extend(scan_skills(
                &format!("{install}/skills"),
                &format!("{plugin}:"),
            ));
        }
        layers.extend(commands_in(&format!("{dir}/commands"), "user", ""));
        layers.extend(scan_skills(&format!("{dir}/skills"), ""));
        if let Some(project) = project {
            let own = format!("{project}/.claude");
            layers.extend(commands_in(&format!("{own}/commands"), "project", ""));
            layers.extend(scan_skills(&format!("{own}/skills"), ""));
        }
    } else if agent == "codex" {
        let codex = env_or("CODEX_HOME", format!("{home}/.codex"));
        layers.extend(commands_in(&format!("{codex}/prompts"), "user", "prompts:"));
        layers.extend(scan_skills(&format!("{home}/.agents/skills"), "$"));
        if let Some(project) = project {
            layers.extend(scan_skills(&format!("{project}/.agents/skills"), "$"));
        }
    } else if agent == "antigravity" {
        for dir in crate::skills::service::antigravity_skill_dirs(&home, project) {
            layers.extend(scan_skills(&dir, ""));
        }
    }
    Some(
        layers
            .into_iter()
            .map(|c| (c["name"].as_str().unwrap().to_owned(), c))
            .collect(),
    )
}

fn command(name: String, description: String, hint: Option<String>, source: &str) -> Value {
    let mut c = Map::new();
    c.insert("name".into(), json!(name));
    c.insert("description".into(), json!(description));
    if let Some(hint) = hint.filter(|h| !h.is_empty()) {
        c.insert("argumentHint".into(), json!(hint));
    }
    c.insert("source".into(), json!(source));
    Value::Object(c)
}

/// `text`: a trimmed string, else empty.
fn text(v: &Value) -> String {
    v.as_str()
        .map(|s| crate::shared::formats::schema::js_trim(s).to_owned())
        .unwrap_or_default()
}

/// `describe`: the description and hint from frontmatter, else the body's first line that is not
/// a heading, and the frontmatter; none when the file does not read or its YAML throws.
fn describe(file: &str) -> Option<(String, Option<String>, Value)> {
    let bytes = std::fs::read(file).ok()?;
    let content = String::from_utf8_lossy(&bytes);
    let (frontmatter, body) = match crate::vault::reading::note::fences(&content) {
        None => (json!({}), &content[..]),
        Some((yaml, body)) => match crate::shared::formats::yaml::caught(yaml) {
            Ok(Value::Null) => (json!({}), body),
            Ok(value) => (crate::shared::formats::js_json::as_js(&value), body),
            _ => return None,
        },
    };
    let first = body
        .split('\n')
        .find(|l| !crate::shared::formats::schema::js_trim(l).is_empty() && !l.starts_with('#'))
        .unwrap_or_default();
    let mut description = text(&frontmatter["description"]);
    if description.is_empty() {
        description = crate::shared::formats::schema::js_trim(first).to_owned();
    }
    let hint = Some(text(&frontmatter["argument-hint"])).filter(|h| !h.is_empty());
    Some((description, hint, frontmatter))
}

/// A folder's entries sorted as readdirSync lists them, with whether each is a folder, a file or
/// a link; none when it does not list.
fn entries(dir: &str) -> Vec<(String, std::fs::FileType)> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<(String, std::fs::FileType)> = read
        .flatten()
        .filter_map(|e| {
            Some((
                e.file_name().to_string_lossy().into_owned(),
                e.file_type().ok()?,
            ))
        })
        .collect();
    found.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    found
}

/// `commandsIn`: every `.md` under `root` (links skipped, `ns:name` for subfolders) that reads.
fn commands_in(root: &str, source: &str, prefix: &str) -> Vec<Value> {
    let mut found = Vec::new();
    let mut pending = std::collections::VecDeque::from([String::new()]);
    let mut seen = 0;
    while seen < SCAN_LIMIT {
        let Some(sub) = pending.pop_front() else {
            break;
        };
        let dir = if sub.is_empty() {
            root.to_owned()
        } else {
            format!("{root}/{sub}")
        };
        for (name, kind) in entries(&dir) {
            seen += 1;
            if seen > SCAN_LIMIT {
                break;
            }
            if kind.is_symlink() {
                continue;
            }
            let rel = if sub.is_empty() {
                name.clone()
            } else {
                format!("{sub}/{name}")
            };
            if kind.is_dir() {
                pending.push_back(rel);
            } else if let Some(stem) = name.strip_suffix(".md").filter(|_| kind.is_file()) {
                let ns = if sub.is_empty() {
                    String::new()
                } else {
                    format!("{}:", sub.replace('/', ":"))
                };
                if let Some((description, hint, _)) = describe(&format!("{root}/{rel}")) {
                    found.push(command(
                        format!("{prefix}{ns}{stem}"),
                        description,
                        hint,
                        source,
                    ));
                }
            }
        }
    }
    found
}

/// `scanSkills`: each folder's SKILL.md under `root`, named by its frontmatter `name` else the
/// folder.
fn scan_skills(root: &str, prefix: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for (name, kind) in entries(root).into_iter().take(SCAN_LIMIT) {
        if !kind.is_dir() && !kind.is_symlink() {
            continue;
        }
        let Some((description, hint, frontmatter)) = describe(&format!("{root}/{name}/SKILL.md"))
        else {
            continue;
        };
        if frontmatter["user-invocable"] == false {
            continue;
        }
        let named = text(&frontmatter["name"]);
        let named = if named.is_empty() { name } else { named };
        out.push(command(
            format!("{prefix}{named}"),
            description,
            hint,
            "skill",
        ));
    }
    out
}
