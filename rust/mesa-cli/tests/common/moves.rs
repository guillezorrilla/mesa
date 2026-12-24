//! The profile the cases of `mesa profile move` move from: four projects, of which lantern-cove and
//! tide-mill go to the profile work, and my-app and quiet-harbor stay.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use super::Live;

/// What a person runs, with no Mesa session around it.
pub const MOVE: [&str; 6] = [
    "profile",
    "move",
    "lantern-cove",
    "tide-mill",
    "--to",
    "work",
];
/// Words only the projects that stay have.
const STAYS: [&str; 5] = [
    "quiet-harbor",
    "my-app",
    "the harbor keeper sleeps",
    "Boat list",
    "01KDXB000000000000000000Q1",
];

pub fn note(live: &Live, path: &str, project: Option<&str>, body: &str) {
    let project = project
        .map(|p| format!("project: {p}\n"))
        .unwrap_or_default();
    let text = format!(
        "---\ncreated: 2026-01-02T10:15\nupdated: 2026-01-02T10:15\nsource: mesa\n{project}---\n{body}\n"
    );
    live.write(&format!("vault/{path}"), &text);
}

fn receipt(live: &Live, id: &str, project: &str, body: &str) {
    let text = format!(
        "---\ncreated: 2026-01-02T10:15\nupdated: 2026-01-02T10:15\nsource: mesa\ntype: action\nid: {id}\nprofile: default\nproject: {project}\nkind: decision\nstarted: 2026-01-02T10:15:00.000Z\nstatus: ok\ncommand: mesa vault save decision\n---\n{body}\n"
    );
    let path = format!("vault/receipts/2026/01/20260102T101500Z-action-{id}.md");
    live.write(&path, &text);
}

pub fn ended(live: &Live, id: &str, project: &str, more: Value) {
    let mut fields = json!({"project": project, "endedAt": "2026-01-01T11:00:00.000Z",
        "lastState": {"state": "done", "confidence": 1, "at": "2026-01-01T11:00:00.000Z", "source": "hook"}});
    for (key, value) in more.as_object().unwrap() {
        fields[key] = value.clone();
    }
    live.session(id, fields);
}

fn reading(session: &str) -> Value {
    json!({"id": format!("{session}-row"), "session": session, "agent": "claude",
        "nativeSessionId": "n", "model": "claude-opus-5-6", "at": "2026-01-01T10:30:00Z", "source": "claude-transcript",
        "tokens": {"input": 7, "output": 3, "cacheRead": 0, "cacheWrite": 0, "cacheWrite5m": null, "cacheWrite1h": null},
        "priceVersion": null, "estimatedCostUsd": null})
}

pub fn four_projects() -> Live {
    let live = Live::new();
    live.local_network();
    let mut registry = live.read(".mesa/default/registry.yaml");
    for name in ["tide-mill", "quiet-harbor"] {
        let dir = live.home.join("code").join(name);
        live.write(
            &format!("code/{name}/mesa.yaml"),
            &format!("name: {name}\n"),
        );
        registry += &format!("  - name: {name}\n    path: {}\n", dir.display());
    }
    live.write(".mesa/default/registry.yaml", &registry);

    note(
        &live,
        "wiki/decisions/Tide tables.md",
        Some("lantern-cove"),
        "See [[Lamp oil]] and ![[lamp.png]].",
    );
    note(
        &live,
        "wiki/Lamp oil.md",
        Some("tide-mill"),
        "Back to [[Tide tables|the tables]].",
    );
    live.write("vault/raw/lamp.png", "not really a picture");
    note(
        &live,
        "raw/Imported tides.md",
        Some("lantern-cove"),
        "Imported.",
    );
    note(
        &live,
        "wiki/Boat list.md",
        Some("quiet-harbor"),
        "the harbor keeper sleeps",
    );
    note(
        &live,
        "wiki/Both.md",
        Some("lantern-cove"),
        "Shared with quiet-harbor.",
    );
    note(
        &live,
        "wiki/Nobody.md",
        None,
        "Of lantern-cove, says no field.",
    );
    let index = live.read("vault/index.md");
    live.write("vault/index.md", &format!(
        "{index}\n- [[wiki/Lamp oil|Lamp oil]] - what burns\n- [[wiki/Boat list|Boat list]] - boats\n"
    ));

    receipt(
        &live,
        "01KDXB000000000000000000M1",
        "lantern-cove",
        "Chose the lamp",
    );
    receipt(
        &live,
        "01KDXB000000000000000000Q1",
        "quiet-harbor",
        "the harbor keeper sleeps",
    );

    ended(
        &live,
        "a1a1a1a1",
        "lantern-cove",
        json!({"goal": "Trim the lamp"}),
    );
    ended(
        &live,
        "b2b2b2b2",
        "tide-mill",
        json!({"goal": "Oil the mill", "archivedAt": "2026-01-03T10:00:00.000Z"}),
    );
    ended(
        &live,
        "c3c3c3c3",
        "lantern-cove",
        json!({"goal": "Compare with quiet-harbor"}),
    );
    ended(
        &live,
        "d4d4d4d4",
        "quiet-harbor",
        json!({"goal": "the harbor keeper sleeps"}),
    );
    ended(&live, "f6f6f6f6", "my-app", json!({}));
    live.session("e5e5e5e5", json!({"goal": "Still trimming"}));
    live.write(".mesa/default/sessions/logs/a1a1a1a1.log", "trimmed\n");
    let rows = ["a1a1a1a1", "d4d4d4d4"].map(reading);
    let usage = json!({"rows": rows, "sources": {}, "hooks": {}});
    live.write(".mesa/default/usage.json", &usage.to_string());

    for (name, text) in [
        ("trim", "Trim the lamp of lantern-cove"),
        ("boats", "List the boats of quiet-harbor"),
        ("review", "Review it"),
    ] {
        live.json(&["prompts", "save", name, text, "--json"], &[]);
    }
    for (name, project) in [
        ("nightly", "lantern-cove"),
        ("harbor-check", "quiet-harbor"),
    ] {
        let rule = format!(
            "{{name: {name}, project: {project}, when: cron, cron: '0 9 * * 1-5', run: refresh, guardrail: ask}}"
        );
        live.json(&["automations", "add", &rule, "--json"], &[]);
    }
    for (name, project) in [("scout", "lantern-cove"), ("mate", "quiet-harbor")] {
        let args = [
            "bots",
            "create",
            name,
            "--project",
            project,
            "--purpose",
            "Watch.",
            "--json",
        ];
        live.json(&args, &[]);
    }
    live
}

/// Every file under `dir` of the home, by its path there; without what a command only passes through.
pub fn tree(live: &Live, dir: &str) -> BTreeMap<String, String> {
    fn walk(root: &Path, dir: &Path, all: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                walk(root, &path, all);
            } else if !path.to_string_lossy().ends_with(".lock") {
                let bytes = std::fs::read(&path).unwrap_or_default();
                let shown = path.strip_prefix(root).unwrap().display().to_string();
                all.insert(shown, String::from_utf8_lossy(&bytes).into_owned());
            }
        }
    }
    let root = live.home.join(dir);
    let mut all = BTreeMap::new();
    walk(&root, &root, &mut all);
    all
}

/// The profile and its vault as they are now.
pub fn profile(live: &Live, name: &str, vault: &str) -> [BTreeMap<String, String>; 2] {
    let mut own = tree(live, &format!(".mesa/{name}"));
    // The journal of the moves is no part of what is moved.
    own.retain(|path, _| !path.starts_with("moves/"));
    [own, tree(live, vault)]
}

/// The `Unit::key`s under `key` of what `mesa profile move --json` said, sorted.
pub fn keys(data: &Value, key: &str) -> Vec<String> {
    let all = data[key].as_array().unwrap().iter();
    let mut all: Vec<String> = all.map(|u| u["key"].as_str().unwrap().to_owned()).collect();
    all.sort();
    all
}

/// The profile work with the vault `work-vault` and nothing in it.
pub fn target(live: &Live) {
    let vault = live.home.join("work-vault").display().to_string();
    let args = ["profile", "create", "work", "--vault", &vault, "--json"];
    live.json(&args, &[]);
}

/// `mesa profile move` of the two projects with `more`.
pub fn go(live: &Live, more: &[&str]) -> Value {
    live.json(&[&MOVE[..], &["--json"], more].concat(), &[])["data"].clone()
}

/// The same, into the new vault `work-vault`.
pub fn moved(live: &Live, more: &[&str]) -> Value {
    let vault = live.home.join("work-vault").display().to_string();
    go(live, &[&["--vault", &vault], more].concat())
}

/// What `mesa profile moves` lists.
pub fn moves(live: &Live) -> Value {
    live.json(&["profile", "moves", "--json"], &[])["data"].clone()
}

/// Nothing of the projects that stay is in the target.
pub fn holds_nothing_else(live: &Live) {
    for (path, text) in profile(live, "work", "work-vault").iter().flatten() {
        for word in STAYS {
            assert!(
                !path.contains(word) && !text.contains(word),
                "{word} is in {path}:\n{text}"
            );
        }
    }
}
