//! What the cases of the Audit log share: a profile that holds what no line may, and a reader of lines
//! that checks their chain as a company would.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use super::Live;

/// Words from a prompt, a title, a note, a transcript, keys and a share link: none is ever in a line.
const NEVER: [&str; 12] = [
    "the lantern room is flooded",
    "Tide tables for Ada",
    "a private rationale",
    "vault note body",
    "what the agent replied",
    "lanternsecretvalue",
    "ghp_",
    "sk-ant-",
    "KKKKKKKKKK",
    "Ada's window",
    "fire the keeper",
    "last output words",
];

pub fn receipt(live: &Live, id: &str, profile: &str, fields: &str) {
    let text = format!(
        "---\ncreated: 2026-01-02T10:15\nupdated: 2026-01-02T10:15\nsource: mesa\ntype: action\nid: {id}\nprofile: {profile}\nstarted: 2026-01-02T10:15:00.000Z\nstatus: ok\n{fields}---\nTide tables for Ada, vault note body\n"
    );
    live.write(
        &format!("vault/receipts/2026/01/20260102T101500Z-action-{id}.md"),
        &text,
    );
}

/// `profile`'s folder beside the default one, over the same vault.
pub fn profile(live: &Live, name: &str) {
    for file in ["config.yaml", "registry.yaml"] {
        let text = live.read(&format!(".mesa/default/{file}"));
        live.write(&format!(".mesa/{name}/{file}"), &text);
    }
}

/// Records of `profile` with what no line may hold in every field that could: `tag` begins their ids.
pub fn records(live: &Live, profile: &str, tag: char) {
    let github = format!("ghp_{}", "a1".repeat(18));
    let link = format!("https://mesaai.dev/s/{}#{}", "a".repeat(22), "K".repeat(43));
    let config = live.read(&format!(".mesa/{profile}/config.yaml"));
    let config = config.replace("keys: {}", "keys:\n  typesafe: lanternsecretvalue");
    live.write(&format!(".mesa/{profile}/config.yaml"), &config);
    let id = |n: u32| format!("01KDXB000000000000000000{}{n}", tag.to_ascii_uppercase());
    receipt(
        live,
        &id(1),
        profile,
        &format!(
            "kind: decision\nproject: lantern-cove\ncommand: mesa vault save decision --title \"Tide tables for Ada\" --rationale \"a private rationale {github}\"\ndecisions:\n  - question: fire the keeper\n    kind: Choice\n    answer: fire the keeper\n    probabilities:\n      fire the keeper: 0.8\n      wait: 0.2\n    confidence: 0.8\n    backend: adapter\ninputs:\n  title: Tide tables for Ada\n  rationale: a private rationale\noutputs:\n  target: wiki/decisions/Tide tables for Ada.md\n"
        ),
    );
    receipt(
        live,
        &id(2),
        profile,
        &format!(
            "kind: guardrail\nproject: lantern-cove\nagent: codex\ncommand: mesa open lantern-cove --agent codex --goal \"the lantern room is flooded {link}\"\ndecisions:\n  - question: guardrail\n    kind: Choice\n    answer: block\n    probabilities:\n      block: 0.9\n      allow: 0.1\n    confidence: 0.9\n    backend: rules\noutputs:\n  dangerousFlags: --dangerously-skip-permissions the lantern room is flooded\n  error:\n    code: guardrail_blocked\n    message: the lantern room is flooded\n"
        ),
    );
    let session = json!({
        "id": format!("{tag}b12cd34"), "kind": "interactive", "project": "lantern-cove", "agent": "claude",
        "tmux": {"socket": "mesa", "session": "mesa", "window": "@1"},
        "goal": "the lantern room is flooded", "name": "Ada's window", "agentName": "Tide tables for Ada",
        "lastOutput": "last output words", "model": "claude-opus-5-6", "effort": "high",
        "permissionMode": "edits", "view": "structured", "progress": {"text": "what the agent replied", "at": "2026-01-01T10:00:00.000Z"},
        "worktree": {"path": live.home.join(format!("code/{github}")), "branch": format!("feat/{github}")},
        "startedAt": "2026-01-01T10:00:00.000Z", "endedAt": "2026-01-01T11:00:00.000Z",
        "lastState": {"state": "done", "confidence": 1, "at": "2026-01-01T11:00:00.000Z", "source": "hook"},
        "events": [],
    });
    live.write(
        &format!(".mesa/{profile}/sessions/{tag}b12cd34.json"),
        &session.to_string(),
    );
    let row = json!({"id": format!("{tag}-row"), "session": format!("{tag}b12cd34"), "agent": "claude",
        "nativeSessionId": "n", "model": "claude-opus-5-6", "at": "2026-01-01T10:30:00Z", "source": "claude-transcript",
        "tokens": {"input": 7, "output": 3, "cacheRead": 0, "cacheWrite": 0, "cacheWrite5m": null, "cacheWrite1h": null},
        "priceVersion": null, "estimatedCostUsd": null});
    live.write(
        &format!(".mesa/{profile}/usage.json"),
        &json!({"rows": [row], "sources": {}, "hooks": {}}).to_string(),
    );
    live.write(
        ".claude/projects/tide/n.jsonl",
        "{\"text\": \"what the agent replied\"}\n",
    );
}

/// `profile`'s log exported to the folder `out` of the case.
pub fn export(live: &Live, profile: &str) -> Value {
    let to = live.root.join("out").display().to_string();
    let args = [
        "--profile",
        profile,
        "audit",
        "export",
        "--to",
        &to,
        "--json",
    ];
    live.json(&args, &[])["data"].clone()
}

/// Every line in the files under `dir`, by file name.
pub fn text_in(dir: &Path) -> String {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map(|all| all.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    let read = |path: &std::path::PathBuf| match path.is_dir() {
        true => text_in(path),
        false => std::fs::read_to_string(path).unwrap(),
    };
    files.iter().map(read).collect()
}

/// `text`'s lines, each checked against the one before it in its log.
pub fn lines(text: &str) -> Vec<Value> {
    let mut last: BTreeMap<String, (u64, String)> = BTreeMap::new();
    let mut found = Vec::new();
    for line in text.lines() {
        let read: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
        let log = read["log"].as_str().unwrap().to_owned();
        let (seq, prev) = last.get(&log).cloned().unwrap_or_default();
        assert_eq!(read["seq"], seq + 1, "{line}");
        assert_eq!(read["prev"], prev.as_str(), "{line}");
        let hash = ring::digest::digest(&ring::digest::SHA256, line.as_bytes());
        let hash: String = hash.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        last.insert(log, (seq + 1, hash));
        found.push(read);
    }
    found
}

/// The kinds and actions of `lines`, sorted.
pub fn actions(lines: &[Value]) -> Vec<&str> {
    let mut all: Vec<&str> = lines
        .iter()
        .map(|l| l["action"].as_str().unwrap())
        .collect();
    all.sort_unstable();
    all
}

pub fn holds_nothing_private(text: &str) {
    for word in NEVER {
        assert!(!text.contains(word), "{word:?} is in the log:\n{text}");
    }
}
