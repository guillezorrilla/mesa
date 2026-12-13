//! The profile config as core's profile/config.ts loads it (`loadConfig`): `config.yaml` read
//! (yaml.rs) and parsed by `ConfigSchema`, defaults filled in, keys in the schema's order. The
//! parts this port leaves to the original are `Only` their empty value: a custom terminal palette,
//! worktree paths and scripts, an external editor, grid groups, Cloud Logs' source and views. A file
//! that does not load (missing aside), holds a key this Mesa does not know, or any such part is
//! `None`, and the original reads it.

use std::path::Path;

use serde_json::{Value, json};

use crate::schema::*;

pub const AGENTS: &[&str] = &["claude", "codex", "antigravity"];
const NOTIFY: &[&str] = &["off", "silent", "sound"];
pub const TERMINAL_THEMES: &[&str] = &[
    "follow",
    "mesa-dark",
    "mesa-light",
    "tokyo-night",
    "dracula",
    "catppuccin-mocha",
    "catppuccin-latte",
    "one-dark",
    "solarized-dark",
    "solarized-light",
    "gruvbox-dark",
    "gruvbox-light",
    "monokai",
    "dark",
    "light",
];
const DEFAULT_SHORTCUTS: [(&str, &str); 5] = [
    ("search", "Mod+K"),
    ("board", "Mod+1"),
    ("newSession", "Mod+N"),
    ("switchSession", "Mod+Shift+K"),
    ("toggleUnread", "Mod+Shift+U"),
];
const COMMIT_RECIPE: &str = "Write the git commit message for the staged changes below.\n\n- First line: what the change does, in the imperative, under 72 characters, with no trailing period.\n- Then, only when the first line is not enough, a blank line and a short body saying why, wrapped at 72 columns.\n- Match the style of the recent commits when they share one.\n\nBranch: {branch}\n\nRecent commits:\n{recentCommits}\n\nStaged files:\n{stagedFiles}\n\nStaged patch:\n{stagedPatch}";
const PULL_REQUEST_RECIPE: &str = "Write the title and body of a pull request for the branch below.\n\n- First line: the title alone, under 72 characters, saying what the change does.\n- Then a blank line and the body, for a reviewer who has not seen the branch: what changed and why, in short paragraphs or a list.\n- Name each change the commits make, and nothing the patch does not show.\n\nBranch: {branch}, into {base}\n\nCommits:\n{commits}\n\nPatch:\n{branchPatch}";

/// `ConfigSchema`.
fn schema() -> S {
    let boolean = |d: bool| def(Bool, json!(d));
    let pick = |options: &'static [&'static str], d: &str| def(Enum(options), json!(d));
    let texts = || def(list(text()), json!([]));
    let recipe = |d: &str| {
        def(
            Text {
                trim: true,
                min: 1,
                max: usize::MAX,
            },
            json!(d),
        )
    };
    let shortcut = |d: &str| def(Matches(valid_binding), json!(d));
    obj(vec![
        ("vault", AbsPath),
        ("vaultCapture", boolean(true)),
        ("defaultAgent", pick(AGENTS, "claude")),
        (
            "skills",
            def(list(text()), json!(["mesa", "mesa-handoff", "mesa-vault"])),
        ),
        (
            "decisions",
            pre(obj(vec![
                ("model", pick(&["jev", "clef", "none"], "none")),
                ("threshold", def(num(0.0, 1.0), json!(0.7))),
                ("experimental", boolean(true)),
                (
                    "cloudflareAccount",
                    opt(Text {
                        trim: true,
                        min: 1,
                        max: usize::MAX,
                    }),
                ),
            ])),
        ),
        (
            "sessions",
            pre(obj(vec![
                ("log", boolean(true)),
                ("statusLineCost", boolean(false)),
                ("prEvents", boolean(false)),
                ("childReports", boolean(true)),
                ("reportHoldSeconds", def(int(0.0, f64::MAX), json!(120))),
                ("sleepAfterMinutes", def(int(0.0, f64::MAX), json!(0))),
                ("guidelines", boolean(true)),
                ("keepAwake", pick(&["off", "on", "working"], "off")),
            ])),
        ),
        (
            "usage",
            pre(obj(vec![
                ("dailyAlertUsd", def(num(0.0, f64::MAX), json!(0))),
                ("weeklyAlertUsd", def(num(0.0, f64::MAX), json!(0))),
                ("monthlyAlertUsd", def(num(0.0, f64::MAX), json!(0))),
                (
                    "prices",
                    def(
                        record(obj(vec![
                            ("input", num(0.0, f64::MAX)),
                            ("output", num(0.0, f64::MAX)),
                            ("cacheRead", num(0.0, f64::MAX)),
                            ("cacheWrite", opt(num(0.0, f64::MAX))),
                        ])),
                        json!({}),
                    ),
                ),
            ])),
        ),
        (
            "notifications",
            pre(obj(vec![
                ("quiet", boolean(false)),
                ("visualAlert", boolean(true)),
                ("inputRequired", pick(NOTIFY, "sound")),
                ("finished", pick(NOTIFY, "sound")),
                ("subagent", pick(NOTIFY, "silent")),
                ("doctor", pick(NOTIFY, "silent")),
                ("automation", pick(NOTIFY, "silent")),
            ])),
        ),
        (
            "phone",
            pre(obj(vec![
                ("push", pick(&["away", "always", "never"], "away")),
                ("awayAfter", def(int(1.0, 240.0), json!(5))),
                ("finished", boolean(true)),
            ])),
        ),
        (
            "application",
            pre(obj(vec![
                ("warnBeforeQuit", boolean(true)),
                ("backupOnClose", boolean(false)),
            ])),
        ),
        (
            "onboarding",
            pre(obj(vec![
                ("status", pick(&["active", "complete"], "complete")),
                ("step", def(int(0.0, 3.0), json!(0))),
                (
                    "discovery",
                    pick(&["pending", "started", "complete", "dismissed"], "pending"),
                ),
                ("decisionTip", pick(&["pending", "dismissed"], "pending")),
                ("phoneBeta", pick(&["pending", "dismissed"], "pending")),
            ])),
        ),
        (
            "appearance",
            pre(obj(vec![
                ("theme", pick(&["system", "dark", "light"], "system")),
                ("font", pick(&["plex", "system"], "plex")),
                ("fontSize", def(int(12.0, 20.0), json!(16))),
                ("diffFontSize", def(int(10.0, 20.0), json!(13))),
                ("fileTreeFontSize", def(int(10.0, 20.0), json!(14))),
                ("density", pick(&["comfortable", "compact"], "comfortable")),
                (
                    "colorVision",
                    pick(&["normal", "red-green", "blue-yellow"], "normal"),
                ),
            ])),
        ),
        (
            "terminal",
            pre(obj(vec![
                (
                    "app",
                    pick(&["Terminal", "iTerm", "Ghostty", "WezTerm"], "Terminal"),
                ),
                // `custom` needs its palette, left to the original.
                ("theme", pick(TERMINAL_THEMES, "follow")),
                ("fontSize", def(int(10.0, 24.0), json!(13))),
                (
                    "fontFamily",
                    def(
                        Text {
                            trim: true,
                            min: 1,
                            max: 200,
                        },
                        json!("\"IBM Plex Mono\", ui-monospace, monospace"),
                    ),
                ),
                ("optionAsMeta", boolean(false)),
                ("naturalSelection", boolean(false)),
                ("scrollSpeed", def(int(1.0, 20.0), json!(3))),
                ("extraSubmitKey", pick(&["none", "cmd-enter"], "none")),
                (
                    "newlineKey",
                    pick(&["native", "shift-enter"], "shift-enter"),
                ),
                ("wezTermNewTab", boolean(false)),
                ("messageActions", boolean(true)),
                (
                    "sessionView",
                    pick(&["terminal", "chat", "structured"], "terminal"),
                ),
                ("webLinks", pick(&["mesa", "default"], "mesa")),
            ])),
        ),
        (
            "editor",
            pre(obj(vec![
                ("fontSize", def(int(10.0, 24.0), json!(13))),
                ("tabSize", def(int(2.0, 8.0), json!(2))),
                ("wordWrap", boolean(false)),
                ("vim", boolean(false)),
                ("external", empty_list()),
            ])),
        ),
        (
            "worktrees",
            pre(obj(vec![
                // `custom` needs its root, left to the original.
                (
                    "location",
                    pick(&["profile", "sibling", "nested"], "profile"),
                ),
                (
                    "base",
                    opt(Text {
                        trim: false,
                        min: 1,
                        max: usize::MAX,
                    }),
                ),
                ("fetch", boolean(false)),
                ("sparseDirectories", empty_list()),
                ("carry", empty_list()),
                ("setup", empty_list()),
                ("setupWhile", pick(&["block", "parallel"], "block")),
                ("teardown", empty_list()),
                ("deleteBranch", boolean(false)),
            ])),
        ),
        (
            "shortcuts",
            pre(obj(DEFAULT_SHORTCUTS
                .iter()
                .map(|(k, d)| (*k, shortcut(d)))
                .collect())),
        ),
        (
            "sidebar",
            pre(obj(vec![
                (
                    "tabs",
                    opt(list(obj(vec![("id", text()), ("shown", Bool)]))),
                ),
                ("tabStyle", pick(&["labels", "compact", "icons"], "compact")),
            ])),
        ),
        (
            "projects",
            pre(obj(vec![(
                "sort",
                pick(
                    &[
                        "name",
                        "recent",
                        "last-session",
                        "active-sessions",
                        "most-visited",
                    ],
                    "name",
                ),
            )])),
        ),
        ("grid", pre(obj(vec![("groups", empty_list())]))),
        (
            "run",
            pre(obj(vec![
                (
                    "permissionMode",
                    pick(
                        &[
                            "acceptEdits",
                            "auto",
                            "bypassPermissions",
                            "manual",
                            "dontAsk",
                            "plan",
                        ],
                        "acceptEdits",
                    ),
                ),
                (
                    "allowedTools",
                    def(
                        list(Text {
                            trim: false,
                            min: 1,
                            max: usize::MAX,
                        }),
                        json!([]),
                    ),
                ),
            ])),
        ),
        (
            "agents",
            pre(obj(vec![
                ("claude", pre(obj(vec![("skipPermissions", opt(Bool))]))),
                (
                    "codex",
                    pre(obj(vec![
                        ("approvalPolicy", opt(Enum(&["on-request", "never"]))),
                        (
                            "sandbox",
                            opt(Enum(&[
                                "read-only",
                                "workspace-write",
                                "danger-full-access",
                            ])),
                        ),
                        ("bypass", opt(Bool)),
                    ])),
                ),
                (
                    "antigravity",
                    pre(obj(vec![
                        ("skipPermissions", opt(Bool)),
                        ("mode", opt(Enum(&["accept-edits", "plan"]))),
                        ("sandbox", opt(Bool)),
                    ])),
                ),
            ])),
        ),
        (
            "git",
            pre(obj(vec![
                ("commitMessageRecipe", recipe(COMMIT_RECIPE)),
                ("pullRequestRecipe", recipe(PULL_REQUEST_RECIPE)),
            ])),
        ),
        (
            "logs",
            pre(obj(vec![
                ("panel", boolean(true)),
                ("cloudTab", boolean(true)),
                ("gcp", opt(crate::gcp_config::gcp_schema())),
                (
                    "views",
                    def(list(obj(crate::gcp_config::view_fields(true))), json!([])),
                ),
                ("prodAsk", texts()),
                ("mask", boolean(true)),
                ("fixProjects", def(record(text()), json!({}))),
                (
                    "askModel",
                    def(Matches(claude_model), json!("claude-opus-5-5")),
                ),
                ("recentProjects", texts()),
                ("starredProjects", texts()),
            ])),
        ),
        (
            "update",
            pre(obj(vec![("channel", opt(Enum(&["stable", "beta"])))])),
        ),
        ("keys", def(record(text()), json!({}))),
    ])
}

/// `validBinding` in profile/shortcuts.ts.
fn valid_binding(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("Mod+") else {
        return value.is_empty();
    };
    let rest = rest.strip_prefix("Shift+").unwrap_or(rest);
    let rest = rest.strip_prefix("Alt+").unwrap_or(rest);
    rest.len() == 1
        && rest
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && !["Mod+Q", "Mod+W", "Mod+R", "Mod+H", "Mod+M"].contains(&value)
}

/// `CLAUDE_MODEL` in agents/names.ts.
fn claude_model(value: &str) -> bool {
    ["opus", "sonnet", "haiku"].contains(&value)
        || value.strip_prefix("claude-").is_some_and(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// The preprocessing before the shape: a removed section (`board`), vault capture's on and off, the decisions backend
/// (withoutBackend), the old name of worktrees.carry (withCarryRenamed) and the shortcuts added
/// later whose default another action holds (unbindTakenDefaults).
fn preprocess(mut input: Value) -> Option<Value> {
    let config = input.as_object_mut()?;
    config.remove("board");
    // vaultCapture's preprocess: `on` and `off` as `mesa config set vault.capture` writes them.
    if let Some(capture) = config.get_mut("vaultCapture")
        && let Some(on) = match capture.as_str() {
            Some("on") => Some(true),
            Some("off") => Some(false),
            _ => None,
        }
    {
        *capture = json!(on);
    }
    if let Some(Value::Object(decisions)) = config.get_mut("decisions") {
        decisions.remove("adapter");
        decisions.remove("backend");
    }
    if let Some(Value::Object(worktrees)) = config.get_mut("worktrees")
        && let Some(old) = worktrees.remove("carryIgnoredDirectories")
        && !worktrees.contains_key("carry")
    {
        worktrees.insert("carry".into(), old);
    }
    if let Some(Value::Object(keys)) = config.get_mut("shortcuts")
        && !keys.contains_key("toggleUnread")
        && keys.values().any(|v| v == "Mod+Shift+U")
    {
        keys.insert("toggleUnread".into(), json!(""));
    }
    Some(input)
}

/// The config in `file`: `Some(None)` when there is none (core's not_found), `None` for the
/// original to load.
pub fn load(file: &Path) -> Option<Option<Value>> {
    if !file.exists() {
        return Some(None);
    }
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    validate(crate::yaml::parse(&text)?).map(Some)
}

/// The fields `ConfigSchema` knows at its top.
pub fn fields() -> Vec<&'static str> {
    match schema() {
        Object(fields) => fields.into_iter().map(|(name, _)| name).collect(),
        _ => Vec::new(),
    }
}

/// The config `raw` (the file read as YAML) as `ConfigSchema` parses it; `None` when it does not
/// pass or the original must judge it.
pub fn validate(raw: Value) -> Option<Value> {
    let config = parse(&schema(), Some(&preprocess(raw)?))??;
    // The refinements: unique shortcuts, and no custom location or theme left to check.
    let bound: Vec<&Value> = config["shortcuts"]
        .as_object()?
        .values()
        .filter(|v| *v != "")
        .collect();
    let unique = bound
        .iter()
        .enumerate()
        .all(|(i, v)| !bound[..i].contains(v));
    unique.then_some(config)
}

/// `loadConfig`'s not_found for a profile with no config.
/// The profile's config as `ctx.open()` loads it, or core's not_found as the answer when it has
/// none; `None` when the original must judge it.
pub fn open(call: &crate::dispatch::Call) -> Option<Result<Value, std::process::ExitCode>> {
    let file = crate::profile::path(call, "config")?;
    let file = Path::new(&file);
    Some(match load(file)? {
        Some(config) => Ok(config),
        None => Err(crate::output::fail(
            call.json,
            "not_found",
            &not_found(file),
        )),
    })
}

pub fn not_found(file: &Path) -> String {
    format!("{} not found; run mesa init --vault <path>", file.display())
}

/// context.ts `secrets`: each key's value and what its `env:` reference resolves to.
pub fn secrets(config: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for value in config["keys"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(_, v)| v)
    {
        let Some(value) = value.as_str() else {
            continue;
        };
        out.push(value.to_owned());
        match value.strip_prefix("env:") {
            Some(name) => out.extend(std::env::var(name).ok()),
            None => out.push(value.to_owned()),
        }
    }
    out
}

/// `redactConfig`: every key value `***`.
pub fn redacted(mut config: Value) -> Value {
    if let Some(Value::Object(keys)) = config.get_mut("keys") {
        for value in keys.values_mut() {
            *value = json!("***");
        }
    }
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    const WRITTEN: &str = include_str!("../fixtures/config.yaml");

    #[test]
    fn the_file_init_writes_loads_as_core_loads_it() {
        let config = crate::yaml::parse(WRITTEN).and_then(preprocess);
        let loaded = config.and_then(|c| parse(&schema(), Some(&c)).flatten());
        let expected: Value =
            serde_json::from_str(include_str!("../fixtures/config.json")).unwrap_or_default();
        assert_eq!(loaded, Some(expected));
    }

    #[test]
    fn a_minimal_file_gets_every_default() {
        let loaded = preprocess(json!({"vault": "/v", "onboarding": {"status": "active"}}))
            .and_then(|c| parse(&schema(), Some(&c)).flatten());
        let mut expected: Value =
            serde_json::from_str(include_str!("../fixtures/config.json")).unwrap_or_default();
        expected["vault"] = json!("/v");
        assert_eq!(loaded, Some(expected));
    }

    #[test]
    fn what_the_original_reads_is_refused() {
        for extra in [
            json!({"terminal": {"theme": "custom"}}),
            json!({"worktrees": {"setup": ["make"]}}),
            json!({"shortcuts": {"search": "Mod+N"}}),
            json!({"newSection": {}}),
            json!({"decisions": {"threshold": 2}}),
        ] {
            let mut input = json!({"vault": "/v"});
            for (k, v) in extra.as_object().into_iter().flatten() {
                input[k] = v.clone();
            }
            let loaded = preprocess(input).and_then(|c| parse(&schema(), Some(&c)).flatten());
            let unique = loaded.as_ref().is_some_and(|c| {
                let bound: Vec<&Value> = c["shortcuts"]
                    .as_object()
                    .into_iter()
                    .flat_map(|o| o.values())
                    .filter(|v| *v != "")
                    .collect();
                bound
                    .iter()
                    .enumerate()
                    .all(|(i, v)| !bound[..i].contains(v))
            });
            assert!(!unique, "{extra}");
        }
    }
}
