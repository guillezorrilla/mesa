//! The profile config as core's profile/config.ts loads it (`loadConfig`): `config.yaml` read
//! (shared/formats/yaml.rs) and parsed by `ConfigSchema`, defaults filled in, keys in the schema's order. The
//! parts this port leaves to the original are `Only` their empty value: a custom terminal palette,
//! an external editor, grid groups, Cloud Logs' source and views. A file
//! that does not load (missing aside), holds a key this Mesa does not know, or any such part is
//! `None`, and the original reads it.

use std::path::Path;

use serde_json::{Value, json};

use serde_json::Map;

use crate::cli::output::Failure;
use crate::sessions::share::bucket;
use crate::shared::formats::schema::*;

/// Where a bucket is, all five or none; its access key is never beside it.
pub(crate) fn bucket_shape() -> S {
    obj(bucket_fields())
}

fn bucket_fields() -> Vec<(&'static str, S)> {
    vec![
        ("kind", Enum(&["s3", "gcs"])),
        (
            "endpoint",
            Pattern(bucket::is_endpoint, "must be https:// and a host"),
        ),
        (
            "bucket",
            Pattern(bucket::is_name, "must be a bucket's name"),
        ),
        ("region", Pattern(bucket::is_region, "must be a region")),
        (
            "prefix",
            Pattern(bucket::is_prefix, "must be a folder ending in /"),
        ),
    ]
}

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
const DEFAULT_SHORTCUTS: [(&str, &str); 8] = [
    ("search", "Mod+K"),
    ("board", "Mod+1"),
    ("newSession", "Mod+N"),
    ("switchSession", "Mod+Shift+K"),
    ("toggleUnread", "Mod+Shift+U"),
    (BOT_KEYS, "Mod+Alt+1"),
    ("nextBot", "Mod+Alt+J"),
    ("previousBot", "Mod+Alt+K"),
];
/// The one shortcut that is nine: its modifiers with each of 1 to 9, kept as the one with 1.
const BOT_KEYS: &str = "goToBot";
const COMMIT_RECIPE: &str = "Write the git commit message for the staged changes below.\n\n- First line: what the change does, in the imperative, under 72 characters, with no trailing period.\n- Then, only when the first line is not enough, a blank line and a short body saying why, wrapped at 72 columns.\n- Match the style of the recent commits when they share one.\n\nBranch: {branch}\n\nRecent commits:\n{recentCommits}\n\nStaged files:\n{stagedFiles}\n\nStaged patch:\n{stagedPatch}";
const PULL_REQUEST_RECIPE: &str = "Write the title and body of a pull request for the branch below.\n\n- First line: the title alone, under 72 characters, saying what the change does.\n- Then a blank line and the body, for a reviewer who has not seen the branch: what changed and why, in short paragraphs or a list.\n- Name each change the commits make, and nothing the patch does not show.\n\nBranch: {branch}, into {base}\n\nCommits:\n{commits}\n\nPatch:\n{branchPatch}";

/// TERMINAL_COLOR_KEYS: a custom palette's 20 colors.
const COLOR_KEYS: [&str; 20] = [
    "background",
    "foreground",
    "cursor",
    "selectionBackground",
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "brightBlack",
    "brightRed",
    "brightGreen",
    "brightYellow",
    "brightBlue",
    "brightMagenta",
    "brightCyan",
    "brightWhite",
];

/// `ConfigSchema`: WithoutRemovedKeys piped into ConfigShape.
fn schema() -> S {
    Pipe(without_removed, Box::new(shape()))
}

/// `ConfigShape`.
fn shape() -> S {
    let boolean = |d: bool| def(Bool, json!(d));
    let pick = |options: &'static [&'static str], d: &str| def(Enum(options), json!(d));
    let texts = || def(list(text()), json!([]));
    let filled = || Text {
        trim: false,
        min: 1,
        max: usize::MAX,
    };
    let trimmed = || Text {
        trim: true,
        min: 1,
        max: usize::MAX,
    };
    let recipe = |d: &str| def(trimmed(), json!(d));
    let shortcut = |k: &str, d: &str| {
        let pattern = match k {
            BOT_KEYS => Pattern(
                |v| v.is_empty() || v.ends_with("+1") && valid_binding(v),
                "must be Mod plus 1, which stands for 1 to 9, or empty",
            ),
            _ => Pattern(
                valid_binding,
                "must be Mod plus a letter or digit, or empty",
            ),
        };
        def(pattern, json!(d))
    };
    let paths = || {
        def(
            list(Pattern(relative_path, "must be a repository-relative path")),
            json!([]),
        )
    };
    let argv = || def(Items(Box::new(filled()), 0, 32), json!([]));
    let price = || num(0.0, f64::MAX);
    let mut terminal_themes: Vec<&'static str> = TERMINAL_THEMES.to_vec();
    terminal_themes.push("custom");
    let terminal_themes: &'static [&'static str] = terminal_themes.leak();
    obj(vec![
        ("vault", AbsPath),
        (
            "vaultCapture",
            def(Pipe(on_off, Box::new(Bool)), json!(true)),
        ),
        ("defaultAgent", pick(AGENTS, "claude")),
        (
            "skills",
            def(list(text()), json!(["mesa", "mesa-handoff", "mesa-vault"])),
        ),
        (
            "decisions",
            pre(Pipe(
                without_backend,
                Box::new(obj(vec![
                    ("model", pick(&["jev", "clef", "none"], "none")),
                    ("threshold", def(num(0.0, 1.0), json!(0.7))),
                    ("experimental", boolean(true)),
                    ("cloudflareAccount", opt(trimmed())),
                ])),
            )),
        ),
        (
            "sessions",
            pre(obj(vec![
                ("log", boolean(true)),
                ("statusLineCost", boolean(false)),
                ("prEvents", boolean(true)),
                ("childReports", boolean(true)),
                ("reportHoldSeconds", def(int(0.0, f64::MAX), json!(120))),
                ("sleepAfterMinutes", def(int(0.0, f64::MAX), json!(0))),
                ("workerSleepMinutes", def(int(0.0, f64::MAX), json!(5))),
                ("guidelines", boolean(true)),
                ("keepAwake", pick(&["off", "on", "working"], "off")),
                ("coordinatorAllows", boolean(false)),
                ("continueAfterLimit", boolean(false)),
                ("botView", pick(&["structured", "terminal"], "structured")),
                ("autoName", boolean(true)),
            ])),
        ),
        (
            "usage",
            pre(obj(vec![
                ("dailyAlertUsd", def(price(), json!(0))),
                ("weeklyAlertUsd", def(price(), json!(0))),
                ("monthlyAlertUsd", def(price(), json!(0))),
                ("limitWarnAt", def(int(0.0, 100.0), json!(80))),
                (
                    "limits",
                    pre(obj(vec![("antigravity", pick(&["on", "off"], "on"))])),
                ),
                (
                    "polling",
                    pre(obj(vec![
                        ("claude", pick(&["on", "off"], "on")),
                        ("codex", pick(&["on", "off"], "on")),
                    ])),
                ),
                (
                    "prices",
                    def(
                        record(obj(vec![
                            ("input", price()),
                            ("output", price()),
                            ("cacheRead", price()),
                            ("cacheWrite", opt(price())),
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
            "sharing",
            pre(obj(vec![
                ("enabled", boolean(true)),
                ("store", pick(&["mesa", "own"], "mesa")),
                (
                    // Where the person's own store is; its access key is in the Keychain.
                    "bucket",
                    opt(obj(bucket_fields()
                        .into_iter()
                        .chain([(
                            // What its setup chose, to read later (mesa share store guide).
                            "made",
                            opt(obj(vec![
                                ("place", text()),
                                ("days", opt(int(1.0, 3650.0))),
                                ("key", text()),
                            ])),
                        )])
                        .collect())),
                ),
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
                ("botsTour", pick(&["pending", "dismissed"], "pending")),
                ("chatTip", pick(&["pending", "dismissed"], "pending")),
                ("slackTip", pick(&["pending", "dismissed"], "pending")),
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
                ("statusBar", boolean(true)),
                ("statusBarLayout", pick(&["detailed", "compact"], "compact")),
                ("statusBarPercent", pick(&["used", "remaining"], "used")),
                (
                    "statusBarHidden",
                    def(list(Enum(&["claude", "codex", "antigravity"])), json!([])),
                ),
            ])),
        ),
        (
            "terminal",
            pre(refine(
                obj(vec![
                    (
                        "app",
                        pick(&["Terminal", "iTerm", "Ghostty", "WezTerm"], "Terminal"),
                    ),
                    ("theme", pick(terminal_themes, "follow")),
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
                    (
                        "colors",
                        opt(obj(COLOR_KEYS
                            .iter()
                            .map(|k| (*k, opt(Pattern(is_color, "must be a #rrggbb color"))))
                            .collect())),
                    ),
                ]),
                vec![(
                    |t| {
                        t["theme"] != "custom"
                            || COLOR_KEYS
                                .iter()
                                .all(|k| t["colors"][k].as_str().is_some_and(|c| !c.is_empty()))
                    },
                    "the custom theme needs all 20 colors",
                    &["colors"],
                )],
            )),
        ),
        (
            "editor",
            pre(refine(
                obj(vec![
                    ("openIn", pick(&["mesa", "external"], "mesa")),
                    ("autosave", boolean(true)),
                    // Unset, the editor's font is the terminal's.
                    (
                        "fontFamily",
                        opt(Text {
                            trim: true,
                            min: 1,
                            max: 200,
                        }),
                    ),
                    ("fontSize", def(int(10.0, 24.0), json!(13))),
                    ("tabSize", def(int(2.0, 8.0), json!(2))),
                    ("wordWrap", boolean(true)),
                    ("markdown", pick(&["rendered", "source"], "rendered")),
                    ("vim", boolean(false)),
                    (
                        "external",
                        def(
                            refine(
                                Items(Box::new(filled()), 0, 16),
                                vec![(
                                    |argv| {
                                        argv.as_array()
                                            .is_some_and(|a| a.is_empty() || external_argv(a))
                                    },
                                    "must be an absolute executable argv with one {file} argument",
                                    &[],
                                )],
                            ),
                            json!([]),
                        ),
                    ),
                ]),
                vec![(
                    |e| {
                        e["openIn"] != "external"
                            || e["external"].as_array().is_some_and(|a| !a.is_empty())
                    },
                    "external needs an editor: set editor.external first",
                    &["openIn"],
                )],
            )),
        ),
        (
            "worktrees",
            pre(Pipe(
                with_carry_renamed,
                Box::new(refine(
                    obj(vec![
                        (
                            "location",
                            pick(&["profile", "sibling", "nested", "custom"], "profile"),
                        ),
                        ("customRoot", opt(AbsPath)),
                        ("base", opt(filled())),
                        ("fetch", boolean(false)),
                        ("sparseDirectories", paths()),
                        ("carry", paths()),
                        ("setup", argv()),
                        ("setupWhile", pick(&["block", "parallel"], "block")),
                        ("teardown", argv()),
                        ("deleteBranch", boolean(false)),
                        ("cleanupAfterDays", def(int(0.0, 3650.0), json!(0))),
                    ]),
                    vec![(
                        |w| {
                            w["location"] != "custom"
                                || w["customRoot"].as_str().is_some_and(|r| !r.is_empty())
                        },
                        "customRoot is required for custom location",
                        &[],
                    )],
                )),
            )),
        ),
        (
            "shortcuts",
            pre(Pipe(
                unbind_taken_defaults,
                Box::new(refine(
                    obj(DEFAULT_SHORTCUTS
                        .iter()
                        .map(|(k, d)| (*k, shortcut(k, d)))
                        .collect()),
                    vec![(unique_shortcuts, "shortcuts must be unique", &[])],
                )),
            )),
        ),
        (
            "sidebar",
            pre(obj(vec![
                (
                    "tabs",
                    opt(list(obj(vec![("id", text()), ("shown", Bool)]))),
                ),
                ("tabStyle", pick(&["labels", "compact", "icons"], "compact")),
                ("botsByProject", def(Bool, json!(false))),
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
        (
            "grid",
            pre(obj(vec![(
                "groups",
                def(
                    refine(
                        list(obj(vec![
                            (
                                "name",
                                Text {
                                    trim: true,
                                    min: 1,
                                    max: 60,
                                },
                            ),
                            ("project", opt(text())),
                            (
                                "sessions",
                                Items(
                                    Box::new(Pattern(
                                        session_key,
                                        "Invalid string: must match pattern /^[0-9a-z]{8}$/",
                                    )),
                                    1,
                                    usize::MAX,
                                ),
                            ),
                        ])),
                        vec![(unique_groups, "grid group names must be unique", &[])],
                    ),
                    json!([]),
                ),
            )])),
        ),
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
                ("allowedTools", def(list(filled()), json!([]))),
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
                        (
                            "mode",
                            opt(Enum(&crate::agents::permission_modes::ANTIGRAVITY_MODES)),
                        ),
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
                ("gcp", opt(crate::logs::cloud::config::gcp_schema())),
                (
                    "views",
                    def(
                        list(obj(crate::logs::cloud::config::view_fields(true))),
                        json!([]),
                    ),
                ),
                ("prodAsk", texts()),
                ("mask", boolean(true)),
                ("fixProjects", def(record(text()), json!({}))),
                (
                    "askModel",
                    def(
                        Pattern(
                            claude_model,
                            "a Claude model: opus, sonnet, haiku or claude-<id>",
                        ),
                        json!("claude-opus-5-5"),
                    ),
                ),
                ("recentProjects", texts()),
                ("starredProjects", texts()),
            ])),
        ),
        (
            "update",
            pre(obj(vec![("channel", opt(Enum(&["stable", "beta"])))])),
        ),
        ("slack", opt(crate::slack::settings::schema())),
        ("keys", def(record(text()), json!({}))),
    ])
}

/// WithoutRemovedKeys: an object without the sections Mesa no longer reads (`board`).
fn without_removed(value: Option<Value>) -> Option<Value> {
    let map: Map<String, Value> = match value {
        Some(Value::Object(map)) => map,
        Some(Value::Array(items)) => items
            .into_iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        other => return other,
    };
    let kept = crate::shared::formats::schema::js_keys(&map)
        .into_iter()
        .filter(|k| *k != "board")
        .map(|k| (k.clone(), map[k].clone()))
        .collect();
    Some(Value::Object(kept))
}

/// vaultCapture's preprocess: `on` and `off` as `mesa config set vault.capture` writes them.
fn on_off(value: Option<Value>) -> Option<Value> {
    match value.as_ref().and_then(Value::as_str) {
        Some("on") => Some(json!(true)),
        Some("off") => Some(json!(false)),
        _ => value,
    }
}

/// `withoutBackend`: a file's old `decisions.adapter` and `backend` left out.
fn without_backend(value: Option<Value>) -> Option<Value> {
    match value {
        Some(Value::Object(mut map)) => {
            map.remove("adapter");
            map.remove("backend");
            Some(Value::Object(map))
        }
        other => other,
    }
}

/// `withCarryRenamed`: `carryIgnoredDirectories` read as `carry` unless that is set too.
fn with_carry_renamed(value: Option<Value>) -> Option<Value> {
    match value {
        Some(Value::Object(mut map)) if map.contains_key("carryIgnoredDirectories") => {
            let old = map.remove("carryIgnoredDirectories");
            if !map.contains_key("carry") {
                map.insert("carry".into(), old.unwrap_or(Value::Null));
            }
            Some(Value::Object(map))
        }
        other => other,
    }
}

/// `unbindTakenDefaults`: an action added after the first four unbound when another holds its
/// default key.
fn unbind_taken_defaults(value: Option<Value>) -> Option<Value> {
    let Some(Value::Object(mut map)) = value else {
        return value;
    };
    let taken: Vec<String> = map
        .iter()
        .flat_map(|(k, v)| bound_keys(k, v.as_str().unwrap_or_default()))
        .collect();
    for (action, default) in &DEFAULT_SHORTCUTS[4..] {
        if !map.contains_key(*action)
            && bound_keys(action, default)
                .iter()
                .any(|key| taken.contains(key))
        {
            map.insert((*action).into(), json!(""));
        }
    }
    Some(Value::Object(map))
}

/// `boundKeys`: every key that `binding` of `action` takes.
fn bound_keys(action: &str, binding: &str) -> Vec<String> {
    match binding.strip_suffix('1') {
        _ if binding.is_empty() => Vec::new(),
        Some(held) if action == BOT_KEYS => (1..=9).map(|n| format!("{held}{n}")).collect(),
        _ => vec![binding.to_owned()],
    }
}

/// shortcuts' refine: the bound keys unique.
fn unique_shortcuts(keys: &Value) -> bool {
    let bound: Vec<String> = keys
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(k, v)| bound_keys(k, v.as_str().unwrap_or_default()))
        .collect();
    bound
        .iter()
        .enumerate()
        .all(|(i, v)| !bound[..i].contains(v))
}

/// grid groups' refine: names unique, lowercased.
fn unique_groups(groups: &Value) -> bool {
    let names: Vec<String> = groups
        .as_array()
        .into_iter()
        .flatten()
        .map(|g| g["name"].as_str().unwrap_or_default().to_lowercase())
        .collect();
    names
        .iter()
        .enumerate()
        .all(|(i, n)| !names[..i].contains(n))
}

/// files/external.ts `validExternalArgv`.
fn external_argv(argv: &[Value]) -> bool {
    let args: Vec<&str> = argv.iter().filter_map(Value::as_str).collect();
    if args.len() != argv.len() || args.len() < 2 || args.len() > 16 || !args[0].starts_with('/') {
        return false;
    }
    let clean = |a: &&str| !a.is_empty() && !a.contains(['\0', '\r', '\n']);
    let rest = args[1..].concat();
    args.iter().all(clean)
        && rest.matches("{file}").count() == 1
        && !rest
            .replace("{file}", "")
            .replace("{line}", "")
            .contains(['{', '}'])
}

/// git/path.ts `relativeFilePath` passes.
fn relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\0')
        && path
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != ".." && p.to_lowercase() != ".git")
}

/// `TERMINAL_COLOR`: `#rrggbb`.
fn is_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A grid group's session: `^[0-9a-z]{8}$`.
fn session_key(s: &str) -> bool {
    s.len() == 8
        && s.bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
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

/// The config in `file` as Mesa acts on it: `own` with the Managed config (profile/managed) over it,
/// or `managed_invalid` for one that cannot be used.
pub fn read(file: &Path) -> Result<Option<Value>, Failure> {
    own(file)?.map(super::managed::laid).transpose()
}

/// `readConfig`: the profile's own config in `file` (`None` when there is none, core's not_found) with
/// the keys this Mesa does not know left out, as `readKnownYaml` drops them, or parseWith's
/// invalid_config. readDocument's invalid_config for text that is not YAML, or readFileSync's error.
/// For what is written back to a profile; everything else reads `read`.
pub fn own(file: &Path) -> Result<Option<Value>, Failure> {
    if !file.exists() {
        return Ok(None);
    }
    let text = crate::shared::state::read_text(file)?;
    let mut raw = crate::shared::formats::yaml::read(file, &text)?;
    let issues = match check(&schema(), Some(&raw)) {
        Ok(config) => return Ok(config),
        Err(issues) => issues,
    };
    for issue in &issues {
        for key in &issue.keys {
            let mut path = issue.path.clone();
            path.push(key.clone());
            delete_in(&mut raw, &path);
        }
    }
    match check(&schema(), Some(&raw)) {
        Ok(config) => Ok(config),
        Err(issues) => Err(invalid_config(&file.display().to_string(), &issues)),
    }
}

/// `doc.deleteIn(path)`: a key or a list item gone, when the path reaches it.
fn delete_in(value: &mut Value, path: &[String]) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    let mut node = value;
    for key in parents {
        node = match node {
            Value::Object(map) => match map.get_mut(key) {
                Some(next) => next,
                None => return,
            },
            Value::Array(items) => match key.parse::<usize>().ok().and_then(|i| items.get_mut(i)) {
                Some(next) => next,
                None => return,
            },
            _ => return,
        };
    }
    match node {
        Value::Object(map) => drop(map.shift_remove(last)),
        Value::Array(items) => {
            if let Some(i) = last.parse::<usize>().ok().filter(|i| *i < items.len()) {
                items.remove(i);
            }
        }
        _ => {}
    }
}

/// `buildConfig`: a full config from partial `input`, the defaults filled in, or parseWith's
/// invalid_config naming `file`; `None` for an issue the original words.
pub fn built(file: &str, input: &Value) -> Option<Result<Value, Failure>> {
    Some(match check(&schema(), Some(input)) {
        Ok(config) => Ok(config?),
        Err(issues) => Err(crate::shared::formats::schema::invalid_config(
            file, &issues,
        )),
    })
}

/// The config in `file`: `Some(None)` when there is none, `None` when it does not load.
pub fn load(file: &Path) -> Option<Option<Value>> {
    read(file).ok()
}

/// The config `raw` (the file read as YAML) as `ConfigSchema` parses it, strictly; its issues
/// when it does not pass.
pub fn checked(raw: &Value) -> Result<Value, Vec<crate::shared::formats::schema::Issue>> {
    check(&schema(), Some(raw)).map(|config| config.unwrap_or(Value::Null))
}

/// The profile's config as `ctx.open()` loads it, or core's not_found or invalid_config as the
/// answer.
pub fn loaded(call: &crate::cli::dispatch::Call) -> Result<Value, std::process::ExitCode> {
    opened(call).map_err(|failure| failure.answer(call.json))
}

/// `loaded` for callers that still take an Option.
pub fn open(call: &crate::cli::dispatch::Call) -> Option<Result<Value, std::process::ExitCode>> {
    Some(loaded(call))
}

/// `loaded`'s config, or its failure unprinted.
pub fn opened(call: &crate::cli::dispatch::Call) -> Result<Value, Failure> {
    found(call, read)
}

/// `opened` without the Managed config, for a caller that writes what it reads into a profile or a
/// backup.
pub fn opened_own(call: &crate::cli::dispatch::Call) -> Result<Value, Failure> {
    found(call, own)
}

fn found(
    call: &crate::cli::dispatch::Call,
    read: fn(&Path) -> Result<Option<Value>, Failure>,
) -> Result<Value, Failure> {
    let file = crate::profile::context::path_of(call, "config");
    let file = Path::new(&file);
    match read(file) {
        Ok(Some(config)) => Ok(config),
        Ok(None) => Err(Failure::new("not_found", not_found(file))),
        Err(failure) => Err(failure),
    }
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

    const WRITTEN: &str = include_str!("../../fixtures/config.yaml");

    fn loaded(raw: Value) -> Option<Value> {
        check(&schema(), Some(&raw)).ok().flatten()
    }

    #[test]
    fn the_file_init_writes_loads_as_core_loads_it() {
        let config = crate::shared::formats::yaml::parse(WRITTEN).and_then(loaded);
        let expected: Value =
            serde_json::from_str(include_str!("../../fixtures/config.json")).unwrap_or_default();
        assert_eq!(config, Some(expected));
    }

    #[test]
    fn a_minimal_file_gets_every_default() {
        let config = loaded(json!({"vault": "/v", "onboarding": {"status": "active"}, "board": 1}));
        let mut expected: Value =
            serde_json::from_str(include_str!("../../fixtures/config.json")).unwrap_or_default();
        expected["vault"] = json!("/v");
        assert_eq!(config, Some(expected));
    }

    #[test]
    fn refusals_are_worded_as_zod_words_them() {
        let issues = |extra: Value| {
            let mut input = json!({"vault": "/v"});
            for (k, v) in extra.as_object().into_iter().flatten() {
                input[k] = v.clone();
            }
            check(&schema(), Some(&input))
                .err()
                .unwrap_or_default()
                .iter()
                .map(|i| format!("{}: {}", i.dotted(), i.message))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            issues(json!({"terminal": {"theme": "custom"}})),
            ["terminal.colors: the custom theme needs all 20 colors"]
        );
        assert_eq!(
            issues(json!({"shortcuts": {"search": "Mod+N"}})),
            ["shortcuts: shortcuts must be unique"]
        );
        assert_eq!(
            issues(json!({"shortcuts": {"goToBot": "Mod+Shift+1", "search": "Mod+Shift+5"}})),
            ["shortcuts: shortcuts must be unique"]
        );
        assert_eq!(
            issues(json!({"shortcuts": {"goToBot": "Mod+J"}})),
            ["shortcuts.goToBot: must be Mod plus 1, which stands for 1 to 9, or empty"]
        );
        // One bound before the bots had keys keeps its key, and the bots' are unset.
        assert!(issues(json!({"shortcuts": {"search": "Mod+Alt+5"}})).is_empty());
        assert_eq!(
            issues(json!({"decisions": {"threshold": 2}, "newSection": {}})),
            [
                "decisions.threshold: Too big: expected number to be <=1",
                "newSection: Unrecognized key: \"newSection\""
            ]
        );
        assert!(issues(json!({"worktrees": {"setup": ["make"]}})).is_empty());
    }
}
