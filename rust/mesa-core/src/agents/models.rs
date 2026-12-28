//! `mesa agents models`: the models Claude Code, Codex and Antigravity offer now, as each says itself, for every
//! picker. The one owner of that list: one line per family, the newest of it, with the agent's own
//! words on it. Claude Code answers `initialize` with its list, before any turn; Codex keeps its
//! account's catalogue in `models_cache.json` and ships one in its binary; `agy models`
//! prints Antigravity's, listed only where it is installed. Mesa asks no model API.

use std::io::Write;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::shared::programs::line_process::LineProcess;

/// How long an agent may take to list its models, its start included.
const LIST_S: u64 = 10;

/// Claude Code's aliases, for one that does not answer: each is always the newest of its family,
/// so no version here goes stale.
const CLAUDE_FAMILIES: [(&str, &str, &str); 4] = [
    ("opus", "Opus", "For complex work and everyday tasks"),
    ("fable", "Fable", "For your toughest challenges"),
    ("sonnet", "Sonnet", "Most efficient for simpler tasks"),
    ("haiku", "Haiku", "Fastest for quick answers"),
];

/// A model as a picker shows it: `id` is what the agent is started with, `resolved` the model that
/// is now, `family` what groups its versions.
pub(crate) struct Offered {
    pub(crate) id: String,
    pub(crate) resolved: String,
    family: String,
    pub(crate) name: String,
    hint: String,
    context: Option<f64>,
}

impl Offered {
    fn to_json(&self) -> Value {
        let mut row = json!({"id": self.id, "name": self.name});
        if self.resolved != self.id {
            row["resolved"] = json!(self.resolved);
        }
        if !self.hint.is_empty() {
            row["hint"] = json!(self.hint);
        }
        if let Some(tokens) = self.context {
            row["context"] = crate::shared::formats::js_json::number(tokens);
        }
        row
    }
}

fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    row[key].as_str().unwrap_or_default().trim()
}

/// The first of each family, in the agent's order: it lists the newest first.
fn newest(rows: Vec<Offered>) -> Vec<Offered> {
    let mut out: Vec<Offered> = Vec::new();
    for row in rows {
        if !out.iter().any(|o| o.family == row.family) {
            out.push(row);
        }
    }
    out
}

/// `claude-opus-5-6` as its family and name, `opus` and `Opus 5.6`; none for another id.
fn claude_name(id: &str) -> Option<(String, String)> {
    let mut parts = id.strip_prefix("claude-")?.split('-');
    let family = parts
        .next()
        .filter(|f| f.starts_with(|c: char| c.is_ascii_alphabetic()))?;
    // A date after the version is no part of it.
    let version: Vec<&str> = parts
        .take_while(|p| p.len() < 3 && p.bytes().all(|b| b.is_ascii_digit()))
        .collect();
    let label = format!("{}{}", family[..1].to_uppercase(), &family[1..]);
    let name = format!("{label} {}", version.join("."));
    Some((family.to_owned(), name.trim_end().to_owned()))
}

/// Claude Code's list and the model it calls the default. Its `[1m]` rows are the same model.
fn claude_rows(models: &[Value]) -> (Vec<Offered>, Option<String>) {
    let plain = |id: &str| id.strip_suffix("[1m]").unwrap_or(id).to_owned();
    let mut default = None;
    let mut rows = Vec::new();
    for m in models {
        let id = plain(text(m, "value"));
        let resolved = match text(m, "resolvedModel") {
            "" => id.clone(),
            model => plain(model),
        };
        if id == "default" {
            default = Some(resolved);
            continue;
        }
        if id.is_empty() {
            continue;
        }
        let shown = text(m, "displayName");
        let (family, named) =
            claude_name(&resolved).unwrap_or_else(|| (id.clone(), shown.to_owned()));
        // An older Claude Code names the family alone, and the version and price in the description.
        let name = match shown {
            "" => named,
            shown if named.starts_with(&format!("{shown} ")) => named,
            shown => shown.to_owned(),
        };
        let hint = text(m, "description")
            .split(" · ")
            .find(|part| *part != name && !part.starts_with('$'))
            .unwrap_or_default()
            .to_owned();
        rows.push(Offered {
            context: crate::sessions::board::readings::native_window(&resolved),
            name: if name.is_empty() { id.clone() } else { name },
            id,
            resolved,
            family,
            hint,
        });
    }
    (newest(rows), default)
}

/// What Claude Code answers `initialize` with, no turn sent: its models. None when it does not
/// start, is too old, or takes too long.
fn ask_claude(home: &Path) -> Option<Vec<Value>> {
    crate::profile::managed::agents::starts("claude").ok()?;
    let mut command = Command::new("claude");
    command
        // Safe mode: the person's hooks, plugins and MCP servers do not start for a list.
        .args(["-p", "--safe-mode", "--no-session-persistence"])
        .args(["--input-format", "stream-json"])
        .args(["--output-format", "stream-json", "--verbose"])
        .current_dir(home)
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    let mut claude = LineProcess::start(&mut command, LIST_S).ok()?;
    let ask = json!({"type": "control_request", "request_id": "models",
        "request": {"subtype": "initialize"}});
    writeln!(claude.stdin()?, "{ask}").ok()?;
    while let Ok(line) = claude.next_line() {
        let Ok(said) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if said["type"] == "control_response" {
            let models = said["response"]["response"]["models"].as_array()?;
            return Some(models.clone());
        }
    }
    None
}

/// Codex's catalogue: what it shows in its own picker, but for a model it says to move on from.
fn codex_rows(catalogue: &Value) -> Vec<Offered> {
    let mut models: Vec<&Value> = catalogue["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| {
            m["visibility"] == "list" && m["upgrade"].is_null() && !text(m, "slug").is_empty()
        })
        .collect();
    models.sort_by_key(|m| m["priority"].as_i64().unwrap_or(i64::MAX));
    newest(
        models
            .into_iter()
            .map(|m| {
                let id = text(m, "slug").to_owned();
                // `gpt-6.2-sol` is a Sol; `gpt-7` and `gpt-6.2` are versions of one.
                let family = match id.rsplit_once('-') {
                    Some((_, word)) if word.bytes().all(|b| b.is_ascii_alphabetic()) => word,
                    _ => id.split(|c: char| c.is_ascii_digit()).next().unwrap_or(&id),
                };
                let name = match text(m, "display_name") {
                    "" => &id,
                    name => name,
                };
                Offered {
                    family: family.to_owned(),
                    name: name.to_owned(),
                    hint: text(m, "description").trim_end_matches('.').to_owned(),
                    context: m["context_window"].as_f64(),
                    resolved: id.clone(),
                    id,
                }
            })
            .collect(),
    )
}

/// The account's own catalogue, which Codex refreshes as it runs, else the one in its binary.
fn codex_models(codex: &Path) -> Vec<Offered> {
    let read = |text: &str| codex_rows(&serde_json::from_str(text).unwrap_or_default());
    let cached = std::fs::read_to_string(codex.join("models_cache.json")).unwrap_or_default();
    let rows = read(&cached);
    if !rows.is_empty() || crate::profile::managed::agents::starts("codex").is_err() {
        return rows;
    }
    crate::shared::process::run("codex", &["debug", "models", "--bundled"], LIST_S)
        .filter(|ran| ran.ok)
        .map(|ran| read(&ran.stdout))
        .unwrap_or_default()
}

/// The cheapest listed model in Codex's local `models_cache.json` (`mini`, `nano`, `luna`,
/// `spark`, `flash`, or described as fast/affordable), or none to leave Codex on its own default.
pub(crate) fn cheap_codex(home: &Path) -> Option<String> {
    let codex = crate::hooks::codex::home(home);
    let cached = std::fs::read_to_string(codex.join("models_cache.json")).ok()?;
    cheap_codex_in(&serde_json::from_str(&cached).ok()?)
}

fn cheap_codex_in(catalogue: &Value) -> Option<String> {
    codex_rows(catalogue)
        .into_iter()
        .find(|row| {
            let slug_fast = row
                .id
                .to_ascii_lowercase()
                .split('-')
                .any(|part| matches!(part, "mini" | "nano" | "luna" | "spark" | "flash"));
            let hint = row.hint.to_ascii_lowercase();
            slug_fast || hint.contains("affordable") || hint.contains("fast")
        })
        .map(|row| row.id)
}

/// Antigravity's list, a line for each model at each thinking level: `<id>-<level>`, a tab, and
/// `<name> (<Level>)`. The level is the session's effort, so a model is one line here.
fn antigravity_rows(printed: &str) -> Vec<Offered> {
    let rows = printed.lines().filter_map(|line| {
        let (id, shown) = line.split_once('\t')?;
        let (id, _) = crate::agents::antigravity::lines::model_and_effort(id.trim());
        Some(Offered {
            id: id.to_owned(),
            resolved: id.to_owned(),
            family: id.to_owned(),
            name: base_name(shown).to_owned(),
            hint: String::new(),
            context: id
                .starts_with("gemini")
                .then_some(crate::agents::antigravity::lines::WINDOW),
        })
    });
    newest(rows.collect())
}

/// `Gemini Helium (High)` without its thinking level.
fn base_name(shown: &str) -> &str {
    shown.split(" (").next().unwrap_or(shown).trim()
}

/// Antigravity's models and the one its settings name, by its shown name; none when it is not on
/// this Mac, or the company does not allow it.
fn antigravity_models(home: &Path) -> Option<(Vec<Offered>, Option<String>)> {
    let (program, _) = crate::agents::command::binary("antigravity")?;
    if !crate::shared::programs::which::on_path(program)
        || crate::profile::managed::agents::starts("antigravity").is_err()
    {
        return None;
    }
    let rows = crate::shared::process::run(program, &["models"], LIST_S)
        .filter(|ran| ran.ok)
        .map(|ran| antigravity_rows(&ran.stdout))
        .unwrap_or_default();
    let settings = std::fs::read_to_string(crate::agents::antigravity::settings_path(home));
    let settings: Value = serde_json::from_str(&settings.unwrap_or_default()).unwrap_or_default();
    let set = base_name(text(&settings, "model"));
    let default = rows
        .iter()
        .find(|o| o.name == set || o.id == set)
        .or(rows.first())
        .map(|o| o.id.clone());
    Some((rows, default))
}

/// An agent's list as the app reads it; `default`, the model a session with none of its own runs: a
/// row's id, or an older model's own.
fn listed(rows: &[Offered], default: Option<&str>) -> Value {
    let models: Vec<Value> = rows.iter().map(Offered::to_json).collect();
    let mut list = json!({"models": models});
    if let Some(set) = default.map(|d| d.strip_suffix("[1m]").unwrap_or(d)) {
        let row = rows.iter().find(|o| o.id == set || o.resolved == set);
        list["default"] = json!(row.map_or(set, |o| &o.id));
    }
    list
}

fn claude_models(home: &Path) -> (Vec<Offered>, Option<String>) {
    ask_claude(home)
        .map(|models| claude_rows(&models))
        .filter(|(rows, _)| !rows.is_empty())
        .unwrap_or_else(|| {
            let row = |(id, name, hint): (&str, &str, &str)| Offered {
                id: id.into(),
                resolved: id.into(),
                family: id.into(),
                name: name.into(),
                hint: hint.into(),
                context: None,
            };
            (CLAUDE_FAMILIES.map(row).into(), None)
        })
}

/// A Terminal picker only needs its own agent's catalogue.
pub(crate) fn choices(agent: &str) -> Vec<Offered> {
    let home = crate::profile::context::home();
    let home = Path::new(&home);
    match agent {
        "claude" => claude_models(home).0,
        "codex" => codex_models(&crate::hooks::codex::home(home)),
        "antigravity" => antigravity_models(home).unwrap_or_default().0,
        _ => Vec::new(),
    }
}

/// `mesa agents models`.
pub fn answer(call: &Call) -> ExitCode {
    let home = crate::profile::context::home();
    let home = Path::new(&home);
    // Beside the others: it asks its own service, which takes a second or two.
    let own = home.to_owned();
    let antigravity = std::thread::spawn(move || antigravity_models(&own));

    let (claude, recommended) = claude_models(home);
    let set = crate::agents::claude::config_values::values(&["model".into()], home, home);
    let set = set["model"].as_str().filter(|m| *m != "default");
    // The person's own setting, else what the agent recommends.
    // shortcut: a project's own .claude/settings.json model is not read; take a project when a picker shows a wrong default.
    let claude_default = set.map(str::to_owned).or(recommended);

    let codex_home = crate::hooks::codex::home(home);
    let codex = codex_models(&codex_home);
    let set = std::fs::read_to_string(codex_home.join("config.toml"))
        .ok()
        .and_then(|text| crate::shared::formats::toml::parse(&text))
        .and_then(|config| config["model"].as_str().map(str::to_owned));
    let codex_default = set.or(codex.first().map(|o| o.id.clone()));

    let mut data = Map::new();
    let mut lines = Vec::new();
    let mut lists = vec![
        ("claude", claude, claude_default),
        ("codex", codex, codex_default),
    ];
    if let Some((rows, default)) = antigravity.join().ok().flatten() {
        lists.push(("antigravity", rows, default));
    }
    for (agent, rows, default) in &lists {
        let list = listed(rows, default.as_deref());
        lines.push(format!("{}:", crate::agents::command::label(agent)));
        lines.extend(rows.iter().map(|o| {
            let mark = if list["default"] == o.id {
                " (default)"
            } else {
                ""
            };
            format!("  {}  {}{mark}  {}", o.id, o.name, o.hint)
                .trim_end()
                .to_owned()
        }));
        if rows.is_empty() {
            lines.push("  no list to read".into());
        }
        data.insert((*agent).into(), list);
    }
    say_data(call.json, &Value::Object(data), &lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(rows: &[Offered]) -> Vec<&str> {
        rows.iter().map(|o| o.id.as_str()).collect()
    }

    #[test]
    fn claude_is_one_line_a_family_with_the_older_and_1m_rows_folded_in() {
        let (rows, default) = claude_rows(&[
            json!({"value": "default", "resolvedModel": "claude-opus-9-1", "displayName": "Default (recommended)"}),
            json!({"value": "opus", "resolvedModel": "claude-opus-9-1", "displayName": "Opus",
                "description": "Opus 9.1 · For hard work · $4/$20 per Mtok"}),
            json!({"value": "opus[1m]", "resolvedModel": "claude-opus-9-1[1m]", "displayName": "Opus (1M context)"}),
            json!({"value": "claude-opus-8-5", "resolvedModel": "claude-opus-8-5", "displayName": "Opus 8.5", "overflow": true}),
            json!({"value": "harbour/pilot", "displayName": "Pilot", "description": "Invented"}),
            json!({"value": "haiku", "resolvedModel": "claude-haiku-4-5-20251001", "displayName": "Haiku 4.5"}),
        ]);
        assert_eq!(ids(&rows), ["opus", "harbour/pilot", "haiku"]);
        assert_eq!(default.as_deref(), Some("claude-opus-9-1"));
        assert_eq!(
            (rows[0].name.as_str(), rows[0].hint.as_str()),
            ("Opus 9.1", "For hard work")
        );
        assert_eq!(rows[0].context, Some(1_000_000.0));
        assert_eq!(rows[1].name, "Pilot");
        assert_eq!(
            (rows[2].name.as_str(), rows[2].context),
            ("Haiku 4.5", Some(200_000.0))
        );
        assert_eq!(listed(&rows, default.as_deref())["default"], "opus");
        assert_eq!(listed(&rows, Some("opus[1m]"))["default"], "opus");
        assert_eq!(
            listed(&rows, Some("claude-opus-8-5"))["default"],
            "claude-opus-8-5"
        );
    }

    #[test]
    fn antigravity_is_one_line_a_model_whatever_its_thinking_levels() {
        let rows = antigravity_rows(
            "Fetching available models...\ngemini-gull-high\tGemini Gull (High)\ngemini-gull-low\tGemini Gull (Low)\ngemini-4-tern-xhigh\tGemini 4 Tern (Extra)\n",
        );
        assert_eq!(ids(&rows), ["gemini-gull", "gemini-4-tern"]);
        assert_eq!(rows[1].name, "Gemini 4 Tern");
        assert!(antigravity_rows("Not signed in").is_empty());
    }

    #[test]
    fn codex_is_the_first_of_each_family_it_shows() {
        let model = |slug: &str, priority: i64| {
            json!({"slug": slug, "priority": priority,
            "visibility": "list", "display_name": slug.to_uppercase(), "description": "Quick.",
            "context_window": 272000, "upgrade": null})
        };
        let mut hidden = model("gpt-9-gull", 0);
        hidden["visibility"] = json!("hide");
        let mut left = model("gpt-7", 9);
        left["upgrade"] = json!({"model": "gpt-9-tern"});
        let models = [
            model("gpt-8-tern", 3),
            model("gpt-9-tern", 1),
            hidden,
            left,
            model("gpt-9", 2),
            model("gpt-8.4", 4),
        ];
        let rows = codex_rows(&json!({"models": models}));
        assert_eq!(ids(&rows), ["gpt-9-tern", "gpt-9"]);
        assert_eq!(
            (rows[0].hint.as_str(), rows[0].context),
            ("Quick", Some(272_000.0))
        );
        assert!(codex_rows(&json!({"unexpected": 1})).is_empty());
    }

    #[test]
    fn cheap_codex_picks_the_fast_or_affordable_model_from_the_cache() {
        let workhorse_only = json!({"models": [
            {"slug": "gpt-6.1-sol", "priority": 1, "visibility": "list", "description": "Latest workhorse.", "upgrade": null}
        ]});
        assert_eq!(cheap_codex_in(&workhorse_only), None);
        let cache = json!({"models": [
            {"slug": "gpt-6.1-sol", "priority": 1, "visibility": "list", "description": "Latest workhorse.", "upgrade": null},
            {"slug": "gpt-6-luna", "priority": 4, "visibility": "list", "description": "Fast and affordable model for easier tasks.", "upgrade": null}
        ]});
        assert_eq!(cheap_codex_in(&cache).as_deref(), Some("gpt-6-luna"));
    }
}
