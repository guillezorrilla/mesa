//! A Mac with something of everything `mesa machines move` copies, holds back or asks about, and a
//! machine with Mesa and nothing else.

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use super::Live;
use super::machines::Two;
use super::moves::four_projects;

/// A project no shell may read as a command.
pub const ODD: &str = "two words; touch x";
/// In a remote's address, a chat and a new file.
pub const PASSWORD: &str = "pass-word-1234";
pub const CLAUDE: &str = "aaaaaaaa-0000-4000-8000-000000000001";
pub const KELP: &str = "aaaaaaaa-0000-4000-8000-000000000002";
pub const AGY: &str = "bbbbbbbb-0000-4000-8000-000000000001";
pub const AGY_ODD: &str = "bbbbbbbb-0000-4000-8000-000000000002";
pub const CODEX: &str = "cccccccc-0000-4000-8000-000000000001";

/// A key by its shape alone, put together here so no scanner takes it for one.
pub fn key() -> String {
    format!("ghp_{}", "a1".repeat(18))
}

pub fn sqlite(file: &Path, sql: &str) -> String {
    let ran = Command::new("/usr/bin/sqlite3")
        .arg(file)
        .arg(sql)
        .output()
        .unwrap();
    assert!(ran.status.success(), "{ran:?}");
    String::from_utf8(ran.stdout).unwrap().trim().to_owned()
}

/// The record of an Antigravity 1.6.3 conversation in `folder`: its address twice in the first field, a
/// message, and once after it.
fn record(folder: &str) -> String {
    let field = |key: u8, value: &[u8]| {
        let mut out = vec![key << 3 | 2];
        let mut len = value.len();
        while len > 127 {
            out.push((len & 127 | 128) as u8);
            len >>= 7;
        }
        out.push(len as u8);
        out.extend(value);
        out
    };
    let address = format!("file://{folder}").into_bytes();
    let workspace = [field(1, &address), field(2, &address), field(4, b"main")].concat();
    let all = [field(1, &workspace), field(7, &address)].concat();
    all.iter().map(|b| format!("{b:02x}")).collect()
}

fn conversation(live: &Live, id: &str, blob: &str) {
    let dir = live.home.join(".gemini/antigravity-cli/conversations");
    std::fs::create_dir_all(&dir).unwrap();
    let sql = format!(
        "create table trajectory_metadata_blob (id text primary key, data blob); insert into trajectory_metadata_blob values ('main', x'{blob}');"
    );
    sqlite(&dir.join(format!("{id}.db")), &sql);
    let log =
        format!(".gemini/antigravity-cli/brain/{id}/.system_generated/logs/transcript_full.jsonl");
    live.write(&log, "{}\n");
}

/// Where Claude Code keeps the chats of `folder`.
pub fn chats(folder: &Path) -> String {
    let name: String = folder
        .to_str()
        .unwrap()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!(".claude/projects/{name}")
}

pub fn ended(live: &Live, id: &str, project: &str, more: Value) {
    let mut fields = json!({"project": project, "endedAt": "2026-01-01T11:00:00.000Z",
        "lastState": {"state": "done", "confidence": 1, "at": "2026-01-01T11:00:00.000Z", "source": "hook"}});
    for (key, value) in more.as_object().unwrap() {
        fields[key] = value.clone();
    }
    live.session(id, fields);
}

pub fn odd(live: &Live) -> PathBuf {
    live.home.join("code").join(ODD)
}

pub fn worktree(live: &Live) -> PathBuf {
    live.home.join(".mesa/default/worktrees/odd/session-kelp")
}

/// The Mac: the four projects of `mesa profile move`'s cases and `ODD`, a git project with a worktree.
pub fn mac() -> Live {
    let live = four_projects();
    let odd = odd(&live);
    let file = |path: &str, text: &str| live.write(&format!("code/{ODD}/{path}"), text);
    file("notes.txt", "first line\n");
    file("mesa.yaml", "name: odd\n");
    file(".gitignore", "node_modules\n.env\n");
    file("run.sh", "#!/bin/sh\n");
    std::fs::set_permissions(odd.join("run.sh"), PermissionsExt::from_mode(0o755)).unwrap();
    live.git(&odd, &["init", "-q", "--initial-branch=main"]);
    live.git(&odd, &["add", "."]);
    live.git(&odd, &["commit", "-qm", "First"]);
    let remote = format!("https://otter:{PASSWORD}@code.example/tide/pool.git");
    live.git(&odd, &["remote", "add", "origin", &remote]);
    let tree = worktree(&live);
    std::fs::create_dir_all(tree.parent().unwrap()).unwrap();
    let args = [
        "worktree",
        "add",
        "-q",
        "-b",
        "session/kelp",
        tree.to_str().unwrap(),
    ];
    live.git(&odd, &args);
    std::fs::write(tree.join("kelp.txt"), "not committed\n").unwrap();
    file("notes.txt", "first line\nnot committed\n");
    file("new; touch y.txt", "new\n");
    file(".env", &format!("PASSWORD={PASSWORD}\n"));
    file(
        "config/settings.json",
        &format!("{{\"token\": \"{}\"}}\n", key()),
    );
    file("node_modules/a/index.js", "made again\n");
    symlink("notes.txt", odd.join("inside")).unwrap();
    symlink("../../outside.txt", odd.join("out")).unwrap();
    live.write("outside.txt", "of no project\n");
    let registry = live.read(".mesa/default/registry.yaml");
    let entry = format!("  - name: odd\n    path: \"{}\"\n", odd.display());
    live.write(".mesa/default/registry.yaml", &(registry + &entry));

    ended(
        &live,
        "aa000001",
        "odd",
        json!({"goal": "Lantern", "agentSessionId": CLAUDE}),
    );
    let chat = format!(
        "{{\"cwd\":\"{}\",\"text\":\"a key {}\"}}\n",
        odd.display(),
        key()
    );
    live.write(&format!("{}/{CLAUDE}.jsonl", chats(&odd)), &chat);
    live.write(
        &format!("{}/{CLAUDE}/subagents/agent-1.jsonl", chats(&odd)),
        "{}\n",
    );
    let own = json!({"path": tree, "branch": "session/kelp"});
    ended(
        &live,
        "aa000002",
        "odd",
        json!({"goal": "Kelp", "agentSessionId": KELP, "worktree": own}),
    );
    live.write(&format!("{}/{KELP}.jsonl", chats(&tree)), "{}\n");
    let agy = json!({"goal": "Reef", "agent": "antigravity", "agentSessionId": AGY});
    ended(&live, "bb000001", "odd", agy);
    conversation(&live, AGY, &record(odd.to_str().unwrap()));
    let agy = json!({"goal": "Shoal", "agent": "antigravity", "agentSessionId": AGY_ODD});
    ended(&live, "bb000002", "odd", agy);
    conversation(&live, AGY_ODD, "7b7d");
    let codex = json!({"goal": "Buoy", "agent": "codex", "agentSessionId": CODEX});
    ended(&live, "cc000001", "odd", codex);
    let rollout = format!(".codex/sessions/2026/01/01/rollout-2026-01-01T10-00-00-{CODEX}.jsonl");
    live.write(&rollout, "{}\n");

    live.json(&["config", "set", "terminal.fontSize", "15", "--json"], &[]);
    let editor = "[{name: Reef, command: /Applications/Reef.app/reef}]";
    live.run(&["config", "set", "editor.external", editor], "", &[]);
    live.write(
        ".claude/skills/tide-table/SKILL.md",
        "---\nname: tide-table\ndescription: Tides\n---\n",
    );
    live
}

pub fn two() -> Two {
    Two::bare(mac())
}

/// `mesa machines move tide` with `more`, as JSON.
pub fn go(two: &Two, more: &[&str]) -> Value {
    let args = [&["machines", "move", "tide", "--yes", "--json"], more].concat();
    two.mac.json(&args, &[])["data"].clone()
}

pub fn why<'a>(data: &'a Value, key: &str, unit: &str) -> &'a str {
    let all = data[key].as_array().unwrap();
    let found = all.iter().find(|u| u["key"] == unit);
    found.unwrap_or_else(|| panic!("no {unit} in {key}: {all:#?}"))["why"]
        .as_str()
        .unwrap()
}
