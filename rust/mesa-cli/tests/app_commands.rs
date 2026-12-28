//! The app cases of `mesa commands` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn commands_bad_agent_json() {
    case(
        "commands-bad-agent-json",
        &["commands", "--agent", "gpt", "--json"],
        2,
    );
}

#[test]
fn commands_help() {
    case("commands-help", &["commands", "--help"], 0);
}

#[test]
fn commands_json() {
    case("commands-json", &["commands", "x", "--json"], 3);
}

#[test]
fn session_command_discovery() {
    use serde_json::{Value, json};

    let live = common::Live::new();
    let id = "tide1234";
    let journal = format!(".mesa/default/sessions/journals/{id}.jsonl");
    let session = |agent: &str, project: &str| {
        live.session(
            id,
            json!({"view":"structured", "agent":agent, "project":project}),
        );
    };
    let list = || live.json(&["commands", id, "--json"], &[])["data"].clone();
    let named = |rows: &Value, name: &str| {
        let mut matches = rows
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["name"] == name);
        let found = matches.next().cloned().unwrap_or_default();
        assert!(matches.next().is_none(), "duplicate {name}");
        found
    };
    let event = |e: Value| format!("{}\n", json!({"event":e}));
    session("claude", "lantern-cove");
    live.write(".claude/commands/bay/map.md", "User chart");
    live.write(".claude/plugins/installed_plugins.json", &json!({"plugins":{"harbor@store":[{"scope":"user","installPath":live.home.join("harbor")}]}}).to_string());
    live.write("harbor/commands/lights.md", "Plugin lights");
    live.write(
        "code/lantern-cove/.claude/commands/bay/map.md",
        "---\nargument-hint: '[port]'\n---\nLocal chart",
    );
    let init = |names: Value| {
        event(json!({"type":"system","subtype":"init","slash_commands":names,"skills":["tide"]}))
    };
    let first = init(json!(["/shoal", "shoal", "harbor:lights", "bay:map"]));
    live.write(&journal, &first);
    let rows = list();
    for name in ["model", "usage"] {
        let row = named(&rows, name);
        assert_eq!(row["name"], name);
        assert_ne!(row["terminalOnly"], true);
    }
    assert_eq!(named(&rows, "shoal")["source"], "builtin");
    assert!(named(&rows, "/shoal").is_null());
    assert_eq!(named(&rows, "harbor:lights")["source"], "plugin");
    assert_eq!(named(&rows, "tide")["source"], "skill");
    assert_eq!(named(&rows, "bay:map")["argumentHint"], "[port]");
    live.write(&journal, &(first + &init(json!(["shoal"]))));
    let rows = list();
    assert!(named(&rows, "harbor:lights").is_null());
    assert_eq!(named(&rows, "bay:map")["description"], "Local chart");
    session("claude", "my-app");
    live.write(&journal, "incomplete");
    let fallback = list();
    assert_eq!(named(&fallback, "permissions")["terminalOnly"], true);
    assert_eq!(named(&fallback, "bay:map")["description"], "User chart");

    session("antigravity", "my-app");
    let acp =
        |names: Value| event(json!({"type":"system","subtype":"init","availableCommands":names}));
    let first = acp(
        json!([{"name":"wake","description":"Trace","input":{"hint":"<boat>"}},{"name":"sail"}]),
    );
    live.write(&journal, &first);
    let rows = list();
    assert_eq!(named(&rows, "wake")["argumentHint"], "<boat>");
    assert_eq!(named(&rows, "sail")["name"], "sail");
    assert!(named(&rows, "bay:map").is_null());
    live.write(&journal, &(first + &acp(json!([]))));
    assert_eq!(list(), json!([]));

    session("codex", "my-app");
    let skills =
        |items: Value| event(json!({"id":"skills/list#3","result":{"data":[{"skills":items}]}}));
    let first = skills(
        json!([{"name":"beacon","description":"Mark"},{"name":"dock"},{"name":"fog","enabled":false}]),
    );
    live.write(&journal, &first);
    let rows = list();
    assert_eq!(named(&rows, "$beacon")["description"], "Mark");
    assert_eq!(named(&rows, "$dock")["source"], "skill");
    assert!(named(&rows, "$fog").is_null());
    assert_eq!(named(&rows, "diff")["terminalOnly"], true);
    assert!(named(&rows, "review")["terminalOnly"].is_null());
    live.write(&journal, &(first + &skills(json!([{"name":"dock"}]))));
    assert!(named(&list(), "$beacon").is_null());
}

/// Before Claude's first turn there is no init in the journal. Only discovery requests are legal.
#[test]
fn session_command_discovery_before_a_prompt() {
    let live = common::Live::new();
    let id = "harbor42";
    live.session(id, serde_json::json!({"view":"structured","agentSessionId":"01234567-0000-4000-8000-000000000000"}));
    live.tool("claude", r#"
if [ "$1" = agents ]; then echo '[]'; exit 0; fi
[ "$1" = -p ] || exit 1
echo ready > "$HOME/started"
while IFS= read -r line; do
  case "$line" in
    *'"type":"control_request"'*'"subtype":"initialize"'*)
      request=$(printf '%s' "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/')
      case "$(cat "$HOME/catalog")" in
        *superseded*) mv "$HOME/moved" "$HOME/.mesa/default/sessions/harbor42.json" ;;
        *days*) echo '{"type":"system","subtype":"init","slash_commands":["stale"],"skills":["wake"]}' ;;
      esac
      printf '{"type":"control_response","response":{"subtype":"success","request_id":"%s","response":{"commands":%s}}}\n' "$request" "$(cat "$HOME/catalog")" ;;
    *) echo unexpected > "$HOME/unexpected"; exit 1 ;;
  esac
done
"#);
    let mut host = live
        .command(&["host", id])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let ready = common::bots::once(&live, "started", "ready");
    let ask = |catalog: &str| {
        live.write("catalog", catalog);
        live.said(&["commands", id, "--json"], "", &[])["data"].clone()
    };
    let first = ask(
        r#"[{"name":"wake","argumentHint":"[hours]","aliases":["rise","port:chart"]},{"name":"port:chart","source":"plugin"}]"#,
    );
    live.write(
        "code/lantern-cove/.claude/skills/hidden/SKILL.md",
        "Excluded skill",
    );
    // Claude's SessionStart hook can move the conversation while the host stays up.
    live.write(
        "moved",
        &live
            .read(".mesa/default/sessions/harbor42.json")
            .replace("000000000000", "000000000001"),
    );
    let _ = ask(r#"[{"name":"superseded"}]"#);
    let moved = ask("null");
    let second = ask(r#"[{"name":"wake","argumentHint":"[days]"}]"#);
    let missing = ask("null");
    let _ = host.kill();
    let _ = host.wait();
    let disconnected = live.json(&["commands", id, "--json"], &[]);
    assert!(!moved.to_string().contains("port:chart"));
    assert!(!moved.to_string().contains("superseded"));
    assert_eq!(second[0]["source"], "skill");
    assert_eq!(disconnected["data"], second);
    assert_eq!(missing, second);
    assert!(!second.to_string().contains("hidden"));
    assert!(ready.contains("ready"));
    assert!(!missing.to_string().contains("stale"));
    assert!(!live.home.join("unexpected").exists());
    assert_eq!(first[0]["argumentHint"], "[hours]");
    assert_eq!(first[1]["name"], "port:chart");
    assert_eq!(first[1]["source"], "plugin");
    assert_eq!(first[2]["name"], "rise");
    assert_eq!(first[2]["argumentHint"], "[hours]");
    assert_eq!(second[0]["argumentHint"], "[days]");
    assert!(!second.to_string().contains("port:chart"));
}
