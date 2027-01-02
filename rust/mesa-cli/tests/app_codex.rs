//! Structured Codex sessions over a fake Codex's app-server: what it asks a person, its model, effort
//! and plan mode, images and slash commands; and what its shell is told of the session.

use crate::common;

use common::Live;
use common::bots::{mesa, once, record, refused, scout};
use serde_json::{Value, json};

/// A Codex that keeps its argv and every line its app-server is sent, by session. A turn asks what its
/// message names, and ends once that is answered.
const CODEX: &str = r##"case "$1" in --version) echo 'codex-cli 0.179.0'; exit 0 ;; esac
# A reader waiting for the first flag must see the rest of the arguments too.
printf '%s\n' "$@" > "$HOME/new-argv-$$"
mv "$HOME/new-argv-$$" "$HOME/argv-$MESA_SESSION_ID"
[ "$1" = app-server ] || exec cat > "$HOME/typed-$MESA_SESSION_ID"
item() { printf '{"method":"item/completed","params":{"item":%s}}\n' "$1"; }
say() { item "{\"type\":\"agentMessage\",\"id\":\"m$n\",\"text\":\"$1\"}"; }
end() { echo '{"method":"turn/completed","params":{"turn":{"id":"t1","status":"completed"}}}'; }
ask() { printf '{"id":%s,"method":"%s","params":%s}\n' "$1" "$2" "$3"; }
reads() {
  ask 8 item/tool/call '{"tool":"mesa_read","arguments":{"command":"mesa projects --json"}}'
  ask 9 item/tool/call '{"tool":"mesa_read","arguments":{"command":"mesa vault save note"}}'
  ask 10 item/tool/call '{"tool":"mesa_read","arguments":{"command":"mesa tickets --json"}}'
  ask 11 item/tool/call '{"tool":"mesa_read","arguments":{"command":"mesa tickets comment github:cove/tides#1 hi"}}'
}
n=0
while IFS= read -r line; do
  n=$((n+1))
  printf '%s\n' "$line" >> "$HOME/sent-$MESA_SESSION_ID"
  id=$(printf '%s' "$line" | sed -n 's/^{"id":"\([^"]*\)".*/\1/p')
  case "$id" in
    initialize*) printf '{"id":"%s","result":{}}\n' "$id" ;;
    thread/start*|thread/resume*|thread/fork*) printf '{"id":"%s","result":{"thread":{"id":"01a27c19-5f92-7100-adb6-05484cabc3f9"},"model":"gpt-9-tern","reasoningEffort":"low","approvalPolicy":"on-request","sandbox":{"type":"workspaceWrite"}}}\n' "$id" ;;
    model/list*) printf '{"id":"%s","result":{"data":[{"id":"gpt-9-tern","displayName":"Tern","isDefault":true,"defaultReasoningEffort":"low","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"max"}]},{"id":"gpt-9-gull","displayName":"Gull","defaultReasoningEffort":"high","supportedReasoningEfforts":[{"reasoningEffort":"high"}]}]}}\n' "$id" ;;
    account/rateLimits/read*) printf '{"id":"%s","result":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":70,"windowDurationMins":300}}}}\n' "$id" ;;
    review/start*) echo '{"method":"turn/started","params":{"turn":{"id":"t1"}}}'; say 'Reviewed the harbour'; end ;;
    turn/start*)
      echo '{"method":"turn/started","params":{"turn":{"id":"t1"}}}'
      case "$line" in
        *compact-now*) item '{"type":"contextCompaction","id":"cmp"}'; end ;;
        *touch*) ask 0 item/commandExecution/requestApproval '{"itemId":"c1","command":"touch tide.txt","availableDecisions":["accept",{"acceptWithExecpolicyAmendment":{"execpolicy_amendment":["touch","tide.txt"]}},"cancel"]}' ;;
        *plain*) ask 1 item/commandExecution/requestApproval '{"itemId":"c2","command":"rm tide.txt","availableDecisions":["accept","decline"]}' ;;
        *boat*) ask 2 item/tool/requestUserInput '{"itemId":"q1","questions":[{"id":"boat","header":"Boat","question":"Which boat?","options":[{"label":"Tern","description":"Small"},{"label":"Plover","description":"Fast"}]}]}' ;;
        *berth*) item '{"type":"agentMessage","id":"async-1","text":"Which berth?","delivery":"async","questions":[{"title":"Which berth?","options":["North","South"]}]}'; end ;;
        *access*) ask 4 item/permissions/requestApproval '{"itemId":"p1","reason":"Read the tides","permissions":{"network":{"enabled":true}}}' ;;
        *crew*) ask 5 item/tool/requestUserInput '{"itemId":"q2","questions":[{"id":"cook","header":"Cook","question":"Who cooks?","options":[{"label":"Ana"},{"label":"Bo"}]},{"id":"mate","header":"Mate","question":"Who steers?","options":[{"label":"Cy"},{"label":"Di"}]}]}' ;;
        *cargo*) item '{"type":"agentMessage","id":"async-2","text":"Cargo?","delivery":"async","questions":[{"title":"Which cargo?","options":["Salt","Rope"]},{"title":"Which hold?","options":["Fore","Aft"]}]}'; end ;;
        *clash*)
          log="$HOME/.mesa/default/sessions/events/$MESA_SESSION_ID.jsonl"
          mkdir -p "$(dirname "$log")"
          printf '{"at":"%s","agent":"codex","event":"PermissionRequest","mesaSessionId":"%s","agentSessionId":"t","payload":{"tool_name":"Bash"}}\n' "$(date -u +%Y-%m-%dT%H:%M:%S.000Z)" "$MESA_SESSION_ID" >> "$log"
          ask 6 item/commandExecution/requestApproval '{"itemId":"c3","command":"rm oars.txt"}'
          ask 7 item/tool/requestUserInput '{"itemId":"q3","questions":[{"id":"oar","header":"Oar","question":"Which oar?","options":[{"label":"Left"},{"label":"Right"}]}]}' ;;
        *harbourlist*) reads ;;
        *strange*) ask 3 item/tool/call '{}' ;;
        *) say "Counted 3 boats"; end ;;
      esac ;;
    # A message can come before the turn in front of it ends.
    turn/steer*) case "$line" in *harbourlist*) reads ;; *) say 'Heard it'; end ;; esac ;;
    '') case "$line" in
        '{"id":'*)
          asked=$(printf '%s' "$line" | sed -n 's/^{"id":\([0-9]*\).*/\1/p')
          printf '{"method":"serverRequest/resolved","params":{"requestId":%s}}\n' "$asked"
          [ "$asked" = 7 ] || { say "Answered"; end; } ;;
      esac ;;
  esac
done
"##;

fn home() -> Live {
    let live = Live::new();
    live.tool("codex", CODEX);
    live
}

fn opened(live: &Live, view: &str) -> String {
    let args = [
        "open",
        "lantern-cove",
        "--agent",
        "codex",
        "--view",
        view,
        "--goal",
        "Count them",
    ];
    let id = mesa(live, &args, &[])["id"].as_str().unwrap().to_owned();
    if view == "structured" {
        until(live, &["chat", &id], |c| {
            c.to_string().contains("Counted 3")
        });
    }
    id
}

/// What `mesa <args>` gives once `done` holds; the last it gave after 10 s, which fails.
fn until(live: &Live, args: &[&str], done: impl Fn(&Value) -> bool) -> Value {
    let since = std::time::Instant::now();
    loop {
        let (_, out, _) = live.run(&[args, &["--json"]].concat(), "", &[]);
        let said: Value = serde_json::from_str(&out).unwrap_or_default();
        let said = said["data"].clone();
        if done(&said) {
            return said;
        }
        assert!(since.elapsed().as_secs() < 10, "{args:?}: {said}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

fn asked(live: &Live, id: &str, summary: &str) -> Value {
    until(live, &["prompt", id], |p| p["summary"] == summary)
}

/// The lines the app-server of session `id` was sent, once one holds `words`.
fn sent(live: &Live, id: &str, words: &str) -> Vec<Value> {
    let lines = once(live, &format!("sent-{id}"), words);
    let lines = lines.lines().filter_map(|l| serde_json::from_str(l).ok());
    lines.collect()
}

fn last_turn(live: &Live, id: &str, words: &str) -> Value {
    let lines = sent(live, id, words);
    let turn = lines.iter().rfind(|l| l["method"] == "turn/start");
    turn.unwrap()["params"].clone()
}

#[test]
fn it_allows_always_only_what_codex_remembers_and_hears_why_not() {
    let live = home();
    let id = opened(&live, "structured");
    mesa(&live, &["send", &id, "touch the file"], &[]);
    let prompt = asked(&live, &id, "touch tide.txt");
    let always = &prompt["options"][1];
    assert_eq!(always["id"], "always", "{prompt}");
    let what = always["description"].as_str().unwrap();
    assert!(what.contains("in every session"), "{what}");
    mesa(&live, &["answer", &id, "always"], &[]);
    let lines = sent(&live, &id, "\"decision\"");
    let reply = lines.iter().find(|l| l["id"] == 0).unwrap();
    let rule = &reply["result"]["decision"]["acceptWithExecpolicyAmendment"];
    assert_eq!(rule["execpolicy_amendment"], json!(["touch", "tide.txt"]));

    until(&live, &["prompt", &id], |p| p["status"] != "pending");
    mesa(&live, &["send", &id, "a plain one"], &[]);
    let prompt = asked(&live, &id, "rm tide.txt");
    let ids: Vec<&Value> = prompt["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| &o["id"])
        .collect();
    assert_eq!(ids, ["allow", "deny"], "{prompt}");
    mesa(
        &live,
        &["answer", &id, "deny", "--text", "Keep the tide"],
        &[],
    );
    let lines = sent(&live, &id, "Keep the tide");
    let reply = lines.iter().find(|l| l["id"] == 1).unwrap();
    assert_eq!(reply["result"]["decision"], "decline");
}

#[test]
fn its_questions_are_cards_and_a_request_mesa_does_not_know_is_refused() {
    let live = home();
    let id = opened(&live, "structured");
    mesa(&live, &["send", &id, "ask me the boat"], &[]);
    let prompt = asked(&live, &id, "Which boat?");
    assert_eq!(prompt["kind"], "question");
    assert_eq!(prompt["options"][1]["label"], "Plover");
    mesa(&live, &["answer", &id, "2"], &[]);
    let lines = sent(&live, &id, "\"answers\"");
    let reply = lines.iter().find(|l| l["id"] == 2).unwrap();
    assert_eq!(
        reply["result"]["answers"]["boat"]["answers"],
        json!(["Plover"])
    );

    until(&live, &["prompt", &id], |p| p["status"] != "pending");
    mesa(&live, &["send", &id, "and the berth"], &[]);
    asked(&live, &id, "Which berth?");
    mesa(&live, &["answer", &id, "1"], &[]);
    let turn = last_turn(&live, &id, "North");
    assert_eq!(turn["input"][0]["text"], "North");
    let (code, _) = refused(&live, &["answer", &id, "1"], &[]);
    assert_ne!(code, "", "it is answered once");

    mesa(&live, &["send", &id, "a strange one"], &[]);
    let lines = sent(&live, &id, "\"error\"");
    let reply = lines.iter().find(|l| l["id"] == 3).unwrap();
    assert_eq!(reply["error"]["code"], -32601);
    until(&live, &["chat", &id], |c| {
        c.to_string()
            .contains("Mesa does not answer Codex's request")
    });
}

#[test]
fn a_bot_that_only_reads_has_mesas_own_reads_run_for_it() {
    let live = home();
    // The host runs Mesa by its path, which a case looks up among its tools.
    let mesa_itself = format!("exec '{}' \"$@\"", env!("CARGO_BIN_EXE_mesa"));
    live.tool("mesa", &mesa_itself);
    scout(&live);
    let set = [
        "bots",
        "set",
        "scout",
        "agent",
        "codex",
        "permissionMode",
        "read",
    ];
    mesa(&live, &set, &[]);
    let chat = mesa(
        &live,
        &["bots", "chats", "start", "scout", "harbourlist"],
        &[],
    );
    let id = chat["session"].as_str().unwrap();
    let lines = sent(&live, id, "contentItems");
    let start = lines
        .iter()
        .find(|l| l["method"] == "thread/start")
        .unwrap();
    assert_eq!(start["params"]["dynamicTools"][0]["name"], "mesa_read");
    let since = std::time::Instant::now();
    let lines = loop {
        let lines = sent(&live, id, "contentItems");
        if [8, 9, 10, 11]
            .iter()
            .all(|n| lines.iter().any(|l| l["id"] == *n))
            || since.elapsed().as_secs() > 10
        {
            break lines;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let answer = |n: i64| {
        let found = lines.iter().find(|l| l["id"] == n);
        &found.unwrap_or_else(|| panic!("no answer to {n}: {lines:?}"))["result"]
    };
    assert_eq!(answer(8)["success"], true, "{lines:?}");
    assert!(answer(8).to_string().contains("lantern-cove"));
    assert_eq!(answer(9)["success"], false);
    assert_eq!(answer(10)["success"], true, "{lines:?}");
    assert!(answer(10).to_string().contains("github"), "{lines:?}");
    assert_eq!(answer(11)["success"], false);
}

/// The state the board shows for session `id`, once it is `state`.
fn reads(live: &Live, id: &str, state: &str) {
    until(live, &["show", id], |s| s["lastState"]["state"] == state);
}

#[test]
fn what_no_codex_hook_says_it_waits_on_needs_you_until_answered() {
    let live = home();
    let id = opened(&live, "structured");
    let waits = |what: &str| {
        let inbox = mesa(&live, &["notifications"], &[]).to_string();
        assert!(inbox.contains(what), "{inbox}");
    };
    mesa(&live, &["send", &id, "ask for access"], &[]);
    reads(&live, &id, "waiting-permission");
    waits("Session needs permission");
    mesa(&live, &["answer", &id, "allow"], &[]);
    reads(&live, &id, "working");

    mesa(&live, &["send", &id, "and the berth"], &[]);
    reads(&live, &id, "waiting-question");
    waits("Question needs an answer");
    mesa(&live, &["answer", &id, "1"], &[]);
    reads(&live, &id, "working");

    // Its own hook says a command waits.
    let logged = || {
        let log = live.read(&format!(".mesa/default/sessions/events/{id}.jsonl"));
        log.matches("PermissionRequest").count()
    };
    let before = logged();
    mesa(&live, &["send", &id, "touch the file"], &[]);
    asked(&live, &id, "touch tide.txt");
    assert_eq!(logged(), before);
}

#[test]
fn chat_switch_preserves_settings_and_the_active_codex_request() {
    let live = home();
    let id = opened(&live, "structured");
    mesa(&live, &["send", &id, "a clash of two"], &[]);
    asked(&live, &id, "Which oar?");
    reads(&live, &id, "waiting-question");
    mesa(&live, &["answer", &id, "1"], &[]);
    once(&live, &format!("sent-{id}"), "\"Left\"");
    asked(&live, &id, "rm oars.txt");
    reads(&live, &id, "waiting-permission");
    mesa(&live, &["answer", &id, "allow"], &[]);
    reads(&live, &id, "working");
    refused(&live, &["answer", &id, "allow"], &[]);
}

#[test]
fn an_interrupt_takes_back_what_it_asked_in_a_message() {
    let live = home();
    let id = opened(&live, "structured");
    mesa(&live, &["send", &id, "and the berth"], &[]);
    reads(&live, &id, "waiting-question");
    mesa(&live, &["interrupt", &id], &[]);
    reads(&live, &id, "idle");
    let prompt = live.run(&["prompt", &id, "--json"], "", &[]).1;
    assert!(!prompt.contains("Which berth?"), "{prompt}");
}

/// Codex's own file of the conversation the fake opens, which a fork needs.
fn rollout(live: &Live) {
    let day = live.home.join(".codex/sessions/2026/12/01");
    std::fs::create_dir_all(&day).unwrap();
    let name = "rollout-2026-12-01T10-00-00-01a27c19-5f92-7100-adb6-05484cabc3f9.jsonl";
    std::fs::write(day.join(name), "").unwrap();
}

#[test]
fn a_resume_and_a_fork_go_on_in_its_plan_mode_and_preset() {
    let live = home();
    rollout(&live);
    let id = opened(&live, "structured");
    for mode in ["read-only", "plan"] {
        mesa(&live, &["sessions", "mode", &id, mode], &[]);
    }
    let fork = mesa(&live, &["fork", &id], &[]);
    mesa(&live, &["stop", &id], &[]);
    let resumed = mesa(&live, &["resume", &id], &[]);
    for new in [fork, resumed] {
        let new = new["id"].as_str().unwrap();
        until(&live, &["sessions", "controls", new], |c| {
            c["mode"] == "plan" && c["defaultMode"] == "auto"
        });
        mesa(&live, &["send", new, "Go on with it"], &[]);
        let turn = last_turn(&live, new, "Go on with it");
        assert_eq!(turn["collaborationMode"]["mode"], "plan", "{turn}");
        assert_eq!(turn["sandboxPolicy"]["type"], "readOnly", "{turn}");
    }
}

#[test]
fn several_questions_are_asked_one_by_one_and_answered_together() {
    let live = home();
    let id = opened(&live, "structured");
    mesa(&live, &["send", &id, "pick the crew"], &[]);
    let first = asked(&live, &id, "Who cooks?")["id"].clone();
    // The app names the question it answers.
    let cook = ["answer", &id, "2", "--prompt", first.as_str().unwrap()];
    mesa(&live, &cook, &[]);
    asked(&live, &id, "Who steers?");
    let (_, why) = refused(&live, &cook, &[]);
    assert!(why.contains("now waits on another prompt"), "{why}");
    let early = live.read(&format!("sent-{id}"));
    assert!(!early.contains("\"answers\""), "{early}");
    reads(&live, &id, "waiting-question");
    mesa(&live, &["answer", &id, "--text", "Whoever is awake"], &[]);
    let lines = sent(&live, &id, "\"answers\"");
    let reply = lines.iter().find(|l| l["id"] == 5).unwrap();
    assert_eq!(
        reply["result"]["answers"],
        json!({"cook": {"answers": ["Bo"]}, "mate": {"answers": ["Whoever is awake"]}})
    );

    reads(&live, &id, "working");
    mesa(&live, &["send", &id, "load the cargo"], &[]);
    asked(&live, &id, "Which cargo?");
    mesa(&live, &["answer", &id, "1"], &[]);
    asked(&live, &id, "Which hold?");
    mesa(&live, &["answer", &id, "2"], &[]);
    let turn = last_turn(&live, &id, "Aft");
    let said = "Which cargo?: Salt\nWhich hold?: Aft";
    assert_eq!(turn["input"][0]["text"], said);
}

#[test]
fn its_model_effort_plan_and_limits_are_codexs_own() {
    let live = home();
    let id = opened(&live, "structured");
    let controls = until(&live, &["sessions", "controls", &id], |c| {
        !c["limits"].is_null()
    });
    assert_eq!(controls["efforts"], json!(["low", "max"]), "{controls}");
    assert_eq!(controls["effort"], "low", "its model's own");
    assert_eq!(controls["modelEfforts"]["gpt-9-gull"], json!(["high"]));
    assert_eq!(
        controls["limits"],
        json!([{"label": "5-hour limit", "usedPercent": 70}])
    );
    let set = |more: &[&str]| mesa(&live, &[&["sessions", "model", &id], more].concat(), &[]);
    let refuse = |more: &[&str]| refused(&live, &[&["sessions", "model", &id], more].concat(), &[]);
    let (code, why) = refuse(&["gpt-9-heron"]);
    assert_eq!(code, "usage");
    assert!(why.contains("gpt-9-tern, gpt-9-gull"), "{why}");
    assert!(refuse(&["--effort", "high"]).1.contains("low, max"));
    set(&["--effort", "max"]);
    // The other one does not take it, and starts with its own.
    let now = set(&["gpt-9-gull"]);
    assert_eq!(now["effort"], "high", "{now}");

    let set = mesa(&live, &["sessions", "mode", &id, "plan"], &[]);
    assert_eq!(set["mode"], "plan", "{set}");
    mesa(&live, &["send", &id, "plan the harbour"], &[]);
    let turn = last_turn(&live, &id, "plan the harbour");
    let settings =
        json!({"model": "gpt-9-gull", "reasoning_effort": "high", "developer_instructions": null});
    assert_eq!(
        turn["collaborationMode"],
        json!({"mode": "plan", "settings": settings})
    );
    assert_eq!(turn["approvalPolicy"], Value::Null);
    mesa(&live, &["sessions", "mode", &id, "auto"], &[]);
    mesa(&live, &["send", &id, "now build it"], &[]);
    let turn = last_turn(&live, &id, "now build it");
    assert_eq!(turn["collaborationMode"]["mode"], "default");
    assert_eq!(turn["sandboxPolicy"]["type"], "workspaceWrite");
}

#[test]
fn it_takes_images_and_the_commands_it_has() {
    let live = home();
    let id = opened(&live, "structured");
    let image = live.home.join("tide.png");
    std::fs::write(&image, [137, 80, 78, 71, 13, 10, 26, 10, 0]).unwrap();
    let path = image.display().to_string();
    let seen = mesa(&live, &["image", "preview", &id, &path], &[]);
    let (revision, profile) = (
        seen["revision"].as_str().unwrap(),
        seen["profile"].as_str().unwrap(),
    );
    let send = [
        "image",
        "send",
        &id,
        &path,
        "--revision",
        revision,
        "--profile",
        profile,
        "--note",
        "What tide?",
    ];
    mesa(&live, &send, &[]);
    let turn = last_turn(&live, &id, "localImage");
    assert_eq!(
        turn["input"][0],
        json!({"type": "localImage", "path": path})
    );
    assert_eq!(turn["input"][1]["text"], "What tide?");

    let rows = mesa(&live, &["commands", &id], &[]);
    let builtin = rows
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["source"] == "builtin" && r["terminalOnly"] != true);
    let names: Vec<&Value> = builtin.map(|r| &r["name"]).collect();
    assert_eq!(names, ["compact", "model", "review"]);
    assert!(
        rows.as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"] == "status" && r["terminalOnly"] == true)
    );
    let (code, why) = refused(&live, &["send", &id, "/status"], &[]);
    assert_eq!(code, "usage");
    assert!(why.contains("in its terminal only"), "{why}");
    mesa(&live, &["send", &id, "/review"], &[]);
    let lines = sent(&live, &id, "review/start");
    let review = lines
        .iter()
        .find(|l| l["method"] == "review/start")
        .unwrap();
    assert_eq!(review["params"]["target"]["type"], "uncommittedChanges");
}

#[test]
fn its_shell_knows_the_session_in_either_view() {
    let live = home();
    let config = "[shell_environment_policy]\ninclude_only = [\"PATH\"]\n";
    std::fs::create_dir_all(live.home.join(".codex")).unwrap();
    std::fs::write(live.home.join(".codex/config.toml"), config).unwrap();
    for view in ["structured", "terminal"] {
        let id = opened(&live, view);
        let argv = once(&live, &format!("argv-{id}"), "MESA_PROFILE");
        let set = format!("shell_environment_policy.set.MESA_SESSION_ID=\"{id}\"");
        assert!(argv.contains(&set), "{argv}");
        let only =
            r#"shell_environment_policy.include_only=["PATH","MESA_SESSION_ID","MESA_PROFILE"]"#;
        assert!(argv.contains(only), "{argv}");
        if view == "terminal" {
            assert_eq!(record(&live, &id)["view"], Value::Null);
            let (code, why) = refused(&live, &["image", "preview", &id, "tide.png"], &[]);
            assert_eq!(code, "usage");
            assert!(why.contains("in Chat only"), "{why}");
        }
    }
}

#[test]
fn chat_switch_preserves_settings_and_the_empty_codex_thread_id_until_terminal() {
    let live = home();
    let id = opened(&live, "terminal");
    assert!(record(&live, &id)["agentSessionId"].is_null());
    let switched = mesa(&live, &["sessions", "view", &id, "structured"], &[]);
    assert_eq!(switched["switched"], true, "{switched}");
    assert_eq!(switched["view"], "structured", "{switched}");
    let lines = sent(&live, &id, "thread/start");
    assert!(lines.iter().any(|l| l["method"] == "thread/start"));
    let controls = until(&live, &["sessions", "controls", &id], |c| {
        c["model"] == "gpt-9-tern"
    });
    assert_eq!(controls["model"], "gpt-9-tern", "{controls}");
    assert_eq!(
        record(&live, &id)["agentSessionId"],
        "01a27c19-5f92-7100-adb6-05484cabc3f9"
    );

    // No rollout was written yet: switching back to Terminal drops the unpersisted id and starts fresh.
    let back = mesa(&live, &["sessions", "view", &id, "terminal"], &[]);
    assert_eq!(back["switched"], true, "{back}");
    assert_eq!(back["view"], "terminal", "{back}");
    assert!(record(&live, &id)["agentSessionId"].is_null());
    let argv = once(&live, &format!("argv-{id}"), "--no-daemon");
    assert!(!argv.contains("\nresume\n"), "{argv}");
}

#[test]
fn chat_switch_preserves_settings_from_an_unpolled_codex_rollout() {
    let live = home();
    let id = opened(&live, "terminal");
    once(&live, &format!("argv-{id}"), "--no-daemon");
    let thread = "01a27c19-5f92-7100-adb6-05484cabc3f9";
    let cwd = live.home.join("code/lantern-cove").display().to_string();
    let started = record(&live, &id)["startedAt"].as_str().unwrap().to_owned();
    let meta = json!({
        "type": "session_meta",
        "payload": {"id": thread, "timestamp": started, "originator": "codex-tui", "cwd": cwd}
    });
    let turn = json!({"timestamp": started, "type": "turn_context", "payload": {
        "model": "gpt-9-gull", "effort": "high", "approval_policy": "on-request",
        "sandbox_policy": {"type": "read-only"}
    }});
    live.write(
        &format!(".codex/sessions/2026/01/01/rollout-2026-01-01T10-00-00-{thread}.jsonl"),
        &format!("{meta}\n{turn}\n"),
    );
    let switched = mesa(&live, &["sessions", "view", &id, "structured"], &[]);
    assert_eq!(switched["switched"], true, "{switched}");
    assert_eq!(record(&live, &id)["agentSessionId"], thread);
    let lines = sent(&live, &id, "thread/resume");
    let resumed = lines.iter().find(|l| l["method"] == "thread/resume");
    assert_eq!(resumed.unwrap()["params"]["threadId"], thread);
    let controls = until(&live, &["sessions", "controls", &id], |c| {
        c["models"][0] == "gpt-9-tern"
    });
    assert_eq!(controls["mode"], "read-only", "{controls}");
    assert_eq!(controls["model"], "gpt-9-gull");
    assert_eq!(controls["effort"], "high");
}

#[test]
fn chat_switch_preserves_settings() {
    let live = home();
    let opened = mesa(
        &live,
        &[
            "open",
            "lantern-cove",
            "--agent",
            "codex",
            "--view",
            "terminal",
        ],
        &[],
    );
    let id = opened["id"].as_str().unwrap();
    mesa(&live, &["sessions", "view", id, "structured"], &[]);
    until(&live, &["sessions", "controls", id], |c| {
        c["models"][0] == "gpt-9-tern"
    });
    mesa(
        &live,
        &["sessions", "model", id, "gpt-9-gull", "--effort", "high"],
        &[],
    );
    mesa(&live, &["sessions", "mode", id, "full-access"], &[]);
    let back = mesa(&live, &["sessions", "view", id, "terminal"], &[]);
    assert_eq!(back["agentMode"], "full-access", "{back}");
    assert!(back["agentSessionId"].is_null());
    let terminal = |id: &str| {
        let argv = once(&live, &format!("argv-{id}"), "--no-daemon");
        for flag in [
            "--sandbox=danger-full-access",
            "--ask-for-approval=never",
            "gpt-9-gull",
            "model_reasoning_effort=high",
        ] {
            assert!(argv.contains(flag), "{argv}");
        }
        assert!(!argv.contains("\nresume\n"), "{argv}");
    };
    terminal(id);
    mesa(&live, &["stop", id], &[]);
    let resumed = mesa(&live, &["resume", id], &[]);
    let id = resumed["id"].as_str().unwrap();
    terminal(id);
    mesa(&live, &["sessions", "view", id, "structured"], &[]);
    let check = |id: &str| {
        let c = until(&live, &["sessions", "controls", id], |c| {
            c["models"][0] == "gpt-9-tern"
        });
        assert_eq!(c["mode"], "full-access", "{c}");
        assert_eq!(c["model"], "gpt-9-gull", "{c}");
        assert_eq!(c["effort"], "high", "{c}");
        mesa(&live, &["send", id, "Count them"], &[]);
        let turn = last_turn(&live, id, "Count them");
        assert_eq!(turn["sandboxPolicy"]["type"], "dangerFullAccess", "{turn}");
        assert_eq!(turn["approvalPolicy"], "never");
        assert_eq!(turn["model"], "gpt-9-gull");
        assert_eq!(turn["effort"], "high");
    };
    check(id);
    rollout(&live);
    mesa(&live, &["stop", id], &[]);
    let resumed = mesa(&live, &["resume", id], &[]);
    let id = resumed["id"].as_str().unwrap();
    check(id);
    // Let the host finish writing the turn before the fixture marks the session asleep.
    reads(&live, id, "idle");
    let mut sleeping = record(&live, id);
    sleeping["sleeping"] = json!({"at": "2026-01-01T11:00:00.000Z"});
    live.session(id, sleeping);
    let woke = mesa(&live, &["wake", id], &[]);
    assert_eq!(woke["agentMode"], "full-access");
    until(&live, &["sessions", "controls", id], |c| {
        c["models"][0] == "gpt-9-tern"
    });
    mesa(&live, &["send", id, "After waking"], &[]);
    let turn = last_turn(&live, id, "After waking");
    assert_eq!(turn["sandboxPolicy"]["type"], "dangerFullAccess", "{turn}");
    assert_eq!(turn["effort"], "high");
    assert_eq!(turn["model"], "gpt-9-gull");
}

#[test]
fn chat_switch_preserves_settings_under_managed_restrictions() {
    let live = home();
    live.window("sleep 60");
    let id = "c0deca11";
    live.session(
        id,
        json!({
            "agent": "codex", "view": "structured", "agentMode": "full-access",
            "agentSessionId": "01a27c19-5f92-7100-adb6-05484cabc3f9",
            "tmux": {"socket": "mesa", "session": "mesa", "window": format!("codex-{id}")},
            "sleeping": {"at": "2026-01-01T11:00:00.000Z"}
        }),
    );
    live.managed(json!({"agents":{"codex":{"sandbox":"read-only","approvalPolicy":"on-request","bypass":false}}}));
    mesa(&live, &["wake", id], &[]);
    let argv = once(&live, &format!("argv-{id}"), "app-server");
    assert!(argv.contains("sandbox_mode=\"read-only\""), "{argv}");
    assert!(!argv.contains("danger"), "{argv}");
    mesa(&live, &["send", id, "Count them"], &[]);
    let turn = last_turn(&live, id, "Count them");
    assert!(
        turn["sandboxPolicy"].is_null() || turn["sandboxPolicy"]["type"] == "readOnly",
        "{turn}"
    );
}

#[test]
fn compaction_refreshes_decisions_pinned_after_start() {
    use common::bots::inside;
    let live = home();
    let parent = "ab12cd34";
    live.session(parent, json!({}));
    let task = mesa(
        &live,
        &["tasks", "create", "Count the fleet"],
        &inside(parent),
    );
    let id = task["id"].as_str().unwrap();
    let worker = mesa(
        &live,
        &[
            "worker",
            "lantern-cove",
            "--task",
            id,
            "--agent",
            "codex",
            "--view",
            "structured",
        ],
        &inside(parent),
    );
    let sid = worker["worker"].as_str().unwrap();
    until(&live, &["chat", sid], |c| {
        c.to_string().contains("Counted 3")
    });
    let prompt = || {
        let event = json!({"hook_event_name":"UserPromptSubmit","session_id":record(&live,sid)["agentSessionId"],"prompt":"Count again"});
        let (status, out, err) = live.run(&["hook", "codex"], &event.to_string(), &inside(sid));
        assert_eq!(status, Some(0), "{err}");
        out
    };
    assert!(!prompt().contains("Include dinghies"));
    let path = "wiki/decisions/count.md";
    live.write(
        &format!("vault/{path}"),
        "---\ntype: decision\nproject: lantern-cove\n---\nInclude dinghies",
    );
    mesa(&live, &["tasks", "pins", id, "--pin", path], &[]);
    mesa(&live, &["send", sid, "compact-now"], &[]);
    let file = format!(".mesa/default/sessions/{sid}.json");
    assert!(once(&live, &file, "pinRefresh").contains("pinRefresh"));
    assert!(record(&live, sid)["pinContext"].is_null());
    let tasks = ".mesa/default/tasks.json";
    let kept = live.read(tasks);
    live.write(tasks, "{");
    assert!(!prompt().contains("Include dinghies"));
    assert_eq!(record(&live, sid)["pinRefresh"], true);
    live.write(tasks, &kept);
    let reply: Value = serde_json::from_str(&prompt()).unwrap();
    assert_eq!(
        reply["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .matches("Include dinghies")
            .count(),
        1
    );
    assert!(!prompt().contains("Include dinghies"));
}
