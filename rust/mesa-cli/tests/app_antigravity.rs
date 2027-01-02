//! Antigravity sessions over a fake agy: Structured through its ACP server, its hooks, a bot's
//! permission modes and a worker.

use crate::common;

use common::Live;
use common::bots::{inside, mesa, once, record, refused, scout};
use serde_json::{Value, json};

/// The conversation the fake agy has.
const CONVERSATION: &str = "0123abcd-0000-4000-8000-00000000000a";

/// An agy that keeps its argv by session and calls Mesa's hook at a turn's start and end, as the
/// real one does. `agy acp` answers each request: "touch" asks a permission first, "wait" runs until
/// it is cancelled. Its terminal takes what is typed.
const AGY: &str = r##"case "$1 $2" in "acp --help") echo '--gemini-dir  Its folder' >&2; exit 0 ;; esac
case "$1" in
  --version) echo 1.6.7; exit 0 ;;
  --help) echo '--mode  accept-edits, auto, plan'; exit 0 ;;
  models) printf 'gemini-neon-low\tGemini Neon (Low)\ngemini-neon-high\tGemini Neon (High)\ngemini-argon-high\tGemini Argon (High)\n'; exit 0 ;;
esac
conversation=0123abcd-0000-4000-8000-00000000000a
argv="$HOME/argv-$MESA_SESSION_ID"
printf '%s\n' "$@" > "$argv.new" && mv "$argv.new" "$argv"
[ "$1" = acp ] || exec cat > "$HOME/typed-$MESA_SESSION_ID"
hook() { printf '{"conversationId":"%s","rootConversationId":"%s","hookEventName":"%s","invocationNum":0,"lastUserInput":"%s"}' "$conversation" "$conversation" "$1" "$2" | mesa hook antigravity; }
model=gemini-neon level=high mode=default
options() { [ "$model" = gemini-argon ] && top=deep || top=high; printf '[{"id":"model","currentValue":"%s","options":[{"value":"gemini-neon","name":"Gemini Neon"},{"value":"gemini-argon","name":"Gemini Argon"}]},{"id":"thought_level","currentValue":"%s","options":[{"value":"low","name":"Low"},{"value":"%s","name":"Top"}]},{"id":"mode","currentValue":"%s"}]' "$model" "$level" "$top" "$mode"; }
say() { printf '{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"%s"}}}}\n' "$1"; }
end() { hook Stop > "$HOME/stopped-$MESA_SESSION_ID"; printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"%s"}}\n' "$turn" "$1"; }
while IFS= read -r line; do
  id=$(printf '%s' "$line" | grep -o '"id":[0-9]*' | head -1 | cut -d: -f2)
  case "$line" in
    *'"method":"initialize"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{}}\n' "$id" ;;
    *'"method":"session/new"'*|*'"method":"session/resume"'*|*'"method":"session/fork"'*)
      printf '%s\n' "$line" > "$HOME/opened-$MESA_SESSION_ID"
      case "$line" in *session/fork*) conversation=0123abcd-0000-4000-8000-00000000000b ;; esac
      printf '{"jsonrpc":"2.0","id":%s,"result":{"sessionId":"%s","configOptions":%s}}\n' "$id" "$conversation" "$(options)" ;;
    *'"method":"session/set_config_option"'*)
      value=$(printf '%s' "$line" | sed 's/.*"value":"\([^"]*\)".*/\1/')
      case "$line" in *'"configId":"model"'*) model=$value ;; *thought_level*) level=$value ;; *) mode=$value ;; esac
      printf '{"jsonrpc":"2.0","id":%s,"result":{"configOptions":%s}}\n' "$id" "$(options)" ;;
    *'"method":"session/prompt"'*)
      turn=$id
      hook PreInvocation Count >> "$HOME/told-$MESA_SESSION_ID"
      case "$line" in
        *reef*)
          for tool in read_note write_note; do
            printf '{"toolCall":{"name":"call_mcp_tool","args":{"ServerName":"reef","ToolName":"%s","Arguments":{}}},"workspacePaths":["%s"]}' "$tool" "$PWD" | mesa hook plan-guard >> "$HOME/guard-$MESA_SESSION_ID"
          done
          echo '{"jsonrpc":"2.0","id":"ask-2","method":"session/request_permission","params":{"toolCall":{"toolCallId":"t2","name":"call_mcp_tool","rawInput":{"ServerName":"reef","ToolName":"read_note"}},"options":[{"optionId":"yes","kind":"allow_once"},{"optionId":"no","kind":"reject_once"}]}}' ;;
        *touch*) echo '{"jsonrpc":"2.0","id":"ask-1","method":"session/request_permission","params":{"toolCall":{"toolCallId":"t1","name":"run_command","rawInput":{"CommandLine":"touch tide.txt","BypassSandbox":true}},"options":[{"optionId":"yes","kind":"allow_once"},{"optionId":"no","kind":"reject_once"}]}}' ;;
        *paint*)
          echo '{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"available_commands_update","availableCommands":[{"name":"goal"},{"name":"compact"}]}}}'
          echo '{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"tool_call","toolCallId":"q1","name":"ask_question","status":"in_progress","rawInput":{"questions":[{"question":"Which boat?","options":["Gull","Heron"]}]}}}}'
          echo '{"jsonrpc":"2.0","id":"form-1","method":"elicitation/create","params":{"toolCallId":"q1","mode":"form","requestedSchema":{"properties":{"q1":{"title":"Which boat?","oneOf":[{"const":"1","title":"Gull"},{"const":"2","title":"Heron"}]},"q1_other":{"type":"string"}}}}}' ;;
        *wait*) say 'Waiting' ;;
        *) say 'Counted 3 boats'; end end_turn ;;
      esac ;;
    *'"method":"session/cancel"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"cancelled"}}\n' "$turn" ;;
    *'"action":"accept"'*)
      echo '{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"tool_call_update","toolCallId":"q1","status":"completed"}}}'
      # Gull has it wait for a model with no capacity.
      case "$line" in *'"q1":"2"'*) say 'Painting Heron'; end end_turn ;; esac ;;
    *'"optionId":"no"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"stopReason":"end_turn"}}\n' "$turn" ;;
    *'"optionId":"yes"'*) say 'Touched it'; end end_turn ;;
  esac
done
"##;

fn home() -> Live {
    let live = Live::new();
    live.tool("agy", AGY);
    live
}

fn opened(live: &Live, more: &[&str]) -> String {
    let args = [&["open", "lantern-cove", "--agent", "antigravity"], more].concat();
    mesa(live, &args, &[])["id"].as_str().unwrap().to_owned()
}

/// What `mesa <args>` gives once `done` holds, or after 10 s; null while it is refused.
fn until(live: &Live, args: &[&str], done: impl Fn(&Value) -> bool) -> Value {
    let since = std::time::Instant::now();
    loop {
        let (_, out, _) = live.run(&[args, &["--json"]].concat(), "", &[]);
        let said: Value = serde_json::from_str(&out).unwrap_or_default();
        let said = said["data"].clone();
        if done(&said) || since.elapsed().as_secs() > 10 {
            return said;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Launch settings can be read before the host listens. Only the live agent lists its models.
fn live_controls(live: &Live, id: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let reported = |c: &Value| c["models"][0] == "gemini-neon" && ready(c);
    let controls = until(live, &["sessions", "controls", id], reported);
    assert!(reported(&controls), "{controls}");
    controls
}

fn chat_says(live: &Live, id: &str, words: &str) {
    let chat = until(live, &["chat", id], |c| c.to_string().contains(words));
    assert!(chat.to_string().contains(words), "{chat}");
}

#[test]
fn a_structured_session_chats_asks_and_is_interrupted() {
    let live = home();
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Count the boats"],
    );
    chat_says(&live, &id, "Counted 3 boats");
    assert_eq!(record(&live, &id)["agentSessionId"], CONVERSATION);
    // Its first prompt brings Mesa's words, as Antigravity's hooks take them.
    let told = once(&live, &format!("told-{id}"), "injectSteps");
    assert!(told.contains("ephemeralMessage"), "{told}");

    mesa(&live, &["send", &id, "touch the tide file"], &[]);
    let asked = until(&live, &["prompt", &id], |p| {
        p.to_string().contains("touch tide.txt")
    });
    assert_eq!(
        asked["summary"], "touch tide.txt (outside its sandbox)",
        "{asked}"
    );
    mesa(&live, &["answer", &id, "allow"], &[]);
    chat_says(&live, &id, "Touched it");

    // It ends its turn on a denial, so a typed reason is its next message.
    mesa(&live, &["send", &id, "touch it again"], &[]);
    until(&live, &["prompt", &id], |p| p["status"] == "pending");
    mesa(&live, &["answer", &id, "--text", "Leave it"], &[]);
    let chat = until(&live, &["chat", &id], |c| {
        c["messages"]
            .as_array()
            .is_some_and(|m| m.last().is_some_and(|m| m["text"] == "Counted 3 boats"))
    });
    assert!(chat.to_string().contains("Leave it"), "{chat}");

    mesa(&live, &["send", &id, "wait for the tide"], &[]);
    chat_says(&live, &id, "Waiting");
    mesa(&live, &["interrupt", &id], &[]);
    let shown = until(&live, &["show", &id], |s| s["lastState"]["state"] == "idle");
    assert_eq!(shown["lastState"]["state"], "idle", "{shown}");
}

#[test]
fn its_question_is_a_card_and_its_commands_are_listed() {
    let live = home();
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Which boat do I paint?"],
    );
    let asked = until(&live, &["prompt", &id], |p| p["status"] == "pending");
    assert_eq!(asked["kind"], "question", "{asked}");
    assert_eq!(asked["summary"], "Which boat?", "{asked}");
    assert_eq!(asked["options"][1]["label"], "Heron", "{asked}");
    mesa(&live, &["answer", &id, "2"], &[]);
    chat_says(&live, &id, "Painting Heron");
    let chat = mesa(&live, &["chat", &id], &[]).to_string();
    assert!(!chat.contains(r#""status":"running""#), "{chat}");
    let journal = live.read(&format!(".mesa/default/sessions/journals/{id}.jsonl"));
    assert!(
        journal.contains(r#""slash_commands":["goal","compact"]"#),
        "{journal}"
    );
}

#[test]
fn a_turn_that_stalls_after_an_answer_stops_and_the_next_message_goes_through() {
    let live = home();
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Which boat do I paint?"],
    );
    until(&live, &["prompt", &id], |p| p["status"] == "pending");
    mesa(&live, &["answer", &id, "1"], &[]);
    mesa(&live, &["send", &id, "Count the boats"], &[]);
    let chat = mesa(&live, &["chat", &id], &[]).to_string();
    assert!(!chat.contains("Counted 3 boats"), "{chat}");
    mesa(&live, &["interrupt", &id], &[]);
    chat_says(&live, &id, "Counted 3 boats");
}

#[test]
fn its_controls_have_the_profiles_reading_of_its_limits() {
    let live = home();
    let id = opened(&live, &["--view", "structured"]);
    let controls = ["sessions", "controls", &id];
    let now = live_controls(&live, &id, |_| true);
    assert!(now.get("limits").is_none(), "{now}");
    let read = json!({"antigravity": {"at": "2026-12-01T10:00:00.000Z", "source": "agy /usage", "limits": [
        {"label": "Weekly Limit (Tide Models)", "kind": "weekly-model", "model": "Tide Models", "percent": 56,
            "resets": "2099-01-01T00:00:00.000Z"},
        {"label": "Reset since", "kind": "5h", "percent": 90, "resets": "2026-12-01T11:00:00.000Z"}]}});
    live.write(".mesa/default/usage-limits.json", &read.to_string());
    let now = mesa(&live, &controls, &[]);
    let shown = json!([{"label": "Weekly Limit (Tide Models)", "usedPercent": 56,
        "resetsAt": "2099-01-01T00:00:00.000Z"}]);
    assert_eq!(now["limits"], shown, "{now}");
}

#[test]
fn a_chats_fork_is_a_chat_on_a_copy_of_its_conversation() {
    let live = home();
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Count the boats"],
    );
    chat_says(&live, &id, "Counted 3 boats");
    mesa(&live, &["sessions", "model", &id, "gemini-argon"], &[]);
    let fork = mesa(&live, &["fork", &id], &[]);
    let fork = fork["id"].as_str().unwrap();
    let asked = once(&live, &format!("opened-{fork}"), "session/fork");
    assert!(asked.contains(CONVERSATION), "{asked}");
    let controls = until(&live, &["sessions", "controls", fork], |c| {
        c["model"] == "gemini-argon"
    });
    assert_eq!(controls["model"], "gemini-argon", "{controls}");
    // Written once the agent has said which copy it is.
    let copy = CONVERSATION.replace("00a", "00b");
    once(&live, &format!(".mesa/default/sessions/{fork}.json"), &copy);
    let kept = record(&live, fork);
    assert_eq!(kept["view"], "structured", "{kept}");
    assert_eq!(kept["parent"], id.as_str(), "{kept}");
    assert_eq!(kept["agentSessionId"], copy);
    // The goal was the first conversation's: the copy is sent nothing.
    mesa(&live, &["send", fork, "And the oars"], &[]);
    chat_says(&live, fork, "Counted 3 boats");
    let journal = live.read(&format!(".mesa/default/sessions/journals/{fork}.jsonl"));
    assert_eq!(journal.matches(r#""type":"user""#).count(), 1, "{journal}");
    assert_eq!(record(&live, &id)["agentSessionId"], CONVERSATION);
}

#[test]
fn a_terminal_session_says_where_it_forks() {
    let live = home();
    let id = opened(&live, &["--view", "terminal"]);
    let (code, message) = refused(&live, &["fork", &id], &[]);
    assert_eq!(code, "usage", "{message}");
    assert!(message.contains("only in Structured view"), "{message}");
}

#[test]
fn a_chat_shows_what_mesa_hosted_once_and_its_transcript_before_that() {
    let live = home();
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Count the boats"],
    );
    chat_says(&live, &id, "Counted 3 boats");
    let now = record(&live, &id)["startedAt"].as_str().unwrap().to_owned();
    let line = |step: u8, at: &str, kind: &str, more: Value| {
        let mut line = json!({"step_index": step, "source": "MODEL", "type": kind, "status": "DONE", "created_at": at});
        line.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        format!("{line}\n")
    };
    let hosted = format!("{}Z", now.split('.').next().unwrap().trim_end_matches('Z'));
    let calls = |command: &str| json!({"tool_calls": [{"name": "run_command", "args": {"CommandLine": command}}]});
    let started = once(&live, &format!("opened-{id}"), "cwd");
    let started: Value = serde_json::from_str(started.trim()).unwrap();
    let folder = started["params"]["cwd"].as_str().unwrap();
    // An hour that was its terminal's, then the turn Mesa's journal has too.
    let transcript = [
        line(
            0,
            "2026-01-01T10:00:00Z",
            "PLANNER_RESPONSE",
            json!({"tool_calls": [
                {"name": "run_command", "args": {"CommandLine": "ls oars"}},
                {"name": "view_file", "args": {"AbsolutePath": format!("{folder}/docs/tide.md")}},
            ]}),
        ),
        line(
            1,
            "2026-01-01T10:00:01Z",
            "GENERIC",
            json!({"content": "8 oars"}),
        ),
        line(2, &hosted, "PLANNER_RESPONSE", calls("ls boats")),
        line(3, &hosted, "GENERIC", json!({"content": "3 boats"})),
        line(
            4,
            &hosted,
            "PLANNER_RESPONSE",
            json!({"content": "Counted 3 boats"}),
        ),
    ];
    live.write(
        &format!(".gemini/antigravity-cli/brain/{CONVERSATION}/.system_generated/logs/transcript_full.jsonl"),
        &transcript.concat(),
    );
    let chat = mesa(&live, &["chat", &id], &[]);
    let said = chat["messages"].as_array().unwrap();
    assert_eq!(said[0]["steps"][0]["line"], "Bash ls oars", "{chat}");
    assert_eq!(said[0]["steps"][1]["line"], "Read docs/tide.md", "{chat}");
    let said = chat.to_string();
    assert!(!said.contains("ls boats"), "{chat}");
    assert_eq!(said.matches("Counted 3 boats").count(), 1, "{chat}");

    // A fork's transcript starts at the fork: what came before is its parent's.
    std::thread::sleep(std::time::Duration::from_secs(1));
    let fork = mesa(&live, &["fork", &id], &[]);
    let fork = fork["id"].as_str().unwrap();
    live_controls(&live, fork, |_| true);
    mesa(&live, &["send", fork, "And the oars"], &[]);
    let chat = until(&live, &["chat", fork], |c| {
        c.to_string().matches("Counted 3 boats").count() == 2
    });
    let said = chat["messages"].as_array().unwrap();
    assert_eq!(said[0]["steps"][0]["line"], "Bash ls oars", "{chat}");
    assert_eq!(said.last().unwrap()["text"], "Counted 3 boats", "{chat}");
}

#[test]
fn a_structured_sessions_model_effort_and_mode_change_while_it_runs() {
    let live = home();
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Count the boats"],
    );
    chat_says(&live, &id, "Counted 3 boats");
    let model = ["sessions", "model", &id, "gemini-argon", "--effort", "low"];
    let set = mesa(&live, &model, &[]);
    assert_eq!(
        (&set["model"], &set["effort"]),
        (&"gemini-argon".into(), &"low".into()),
        "{set}"
    );
    let set = mesa(&live, &["sessions", "mode", &id, "accept-edits"], &[]);
    assert_eq!(set["mode"], "accept-edits", "{set}");
    let now = mesa(&live, &["sessions", "controls", &id], &[]);
    assert_eq!(now["modelLabels"]["gemini-argon"], "Gemini Argon", "{now}");
    // The levels are the running model's.
    assert_eq!(now["efforts"], json!(["low", "deep"]), "{now}");
    let deep = mesa(&live, &["sessions", "model", &id, "--effort", "deep"], &[]);
    assert_eq!(deep["effort"], "deep", "{deep}");
    let high = ["sessions", "model", &id, "--effort", "high"];
    let (code, message) = refused(&live, &high, &[]);
    assert_eq!(code, "usage", "{message}");
    assert_eq!(
        message,
        "gemini-argon --effort is one of low, deep, not high"
    );
    let (code, message) = refused(&live, &["sessions", "mode", &id, "manual"], &[]);
    assert_eq!(code, "usage", "{message}");
}

#[test]
fn its_mode_and_effort_stay_its_own_when_it_starts_again() {
    let live = home();
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Count the boats"],
    );
    chat_says(&live, &id, "Counted 3 boats");
    // The Chat asks, and the terminal's own default does not.
    mesa(&live, &["sessions", "view", &id, "terminal"], &[]);
    let argv = once(&live, &format!("argv-{id}"), "--conversation");
    assert!(argv.contains("request-review"), "{argv}");
    mesa(&live, &["sessions", "view", &id, "structured"], &[]);
    live_controls(&live, &id, |_| true);
    mesa(&live, &["sessions", "mode", &id, "accept-edits"], &[]);
    mesa(&live, &["sessions", "model", &id, "gemini-argon-low"], &[]);
    let kept = record(&live, &id);
    assert_eq!(kept["agentMode"], "accept-edits", "{kept}");
    assert_eq!(kept["effort"], "low", "{kept}");
}

#[test]
fn a_chat_that_asks_hands_off_to_a_terminal_that_asks() {
    let live = home();
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Count the boats"],
    );
    chat_says(&live, &id, "Counted 3 boats");
    live.write("note.md", "Three boats so far.");
    let note = live.home.join("note.md").display().to_string();
    let handed = mesa(&live, &["handoff", &id, "--note", &note], &[]);
    let next = handed["to"].as_str().unwrap();
    let argv = once(&live, &format!("argv-{next}"), "note");
    assert!(argv.contains("request-review"), "{argv}");
    assert_eq!(record(&live, next)["agentMode"], "default");
}

#[test]
fn what_the_company_manages_holds_for_a_bot() {
    let live = home();
    scout(&live);
    mesa(
        &live,
        &["bots", "set", "scout", "agent", "antigravity"],
        &[],
    );
    live.managed(json!({"agents": {"antigravity": {"mode": "default", "sandbox": true}}}));
    let chat = mesa(&live, &["bots", "chat", "scout"], &[]);
    let id = chat["id"].as_str().unwrap();
    let argv = once(&live, &format!("argv-{id}"), "acp");
    assert!(argv.contains("--sandbox"), "{argv}");
    let controls = live_controls(&live, id, |c| c["mode"] == "default");
    assert_eq!(controls["mode"], "default", "{controls}");
    let (code, message) = refused(&live, &["sessions", "mode", id, "auto"], &[]);
    assert_eq!(code, "managed_blocked", "{message}");
    mesa(&live, &["sessions", "mode", id, "plan"], &[]);
}

#[test]
fn a_session_with_its_checks_off_says_so() {
    let live = home();
    let agents = "{antigravity: {skipPermissions: true}}";
    mesa(&live, &["config", "set", "agents", agents], &[]);
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Count the boats"],
    );
    chat_says(&live, &id, "Counted 3 boats");
    let controls = mesa(&live, &["sessions", "controls", &id], &[]);
    assert_eq!(controls["mode"], "skip-permissions", "{controls}");
    assert_eq!(controls["modes"], json!(["skip-permissions"]));
}

#[test]
fn an_antigravity_with_no_chat_says_what_it_needs() {
    let live = home();
    live.tool(
        "agy",
        &AGY.replace("[ \"$1\" = acp ] ||", "[ \"$1\" = acp ] && exit 2;"),
    );
    let id = opened(
        &live,
        &["--view", "structured", "--goal", "Count the boats"],
    );
    chat_says(&live, &id, "Chat needs Antigravity CLI 1.6 or later");
}

#[test]
fn a_terminal_session_starts_with_its_model_and_effort() {
    let live = home();
    let id = opened(
        &live,
        &[
            "--view",
            "terminal",
            "--model",
            "gemini-neon",
            "--effort",
            "low",
        ],
    );
    let argv = once(&live, &format!("argv-{id}"), "--effort");
    assert!(argv.contains("--model=gemini-neon\n--effort=low"), "{argv}");
    let args = [
        "open",
        "lantern-cove",
        "--agent",
        "antigravity",
        "--effort",
        "max",
    ];
    assert_eq!(refused(&live, &args, &[]).0, "usage");
}

#[test]
fn a_bots_modes_are_antigravitys() {
    let live = home();
    scout(&live);
    let set = |pairs: &[&str]| mesa(&live, &[&["bots", "set", "scout"], pairs].concat(), &[]);
    set(&[
        "agent",
        "antigravity",
        "model",
        "gemini-argon",
        "permissionMode",
        "ask",
    ]);
    let chat = mesa(&live, &["bots", "chat", "scout"], &[]);
    let id = chat["id"].as_str().unwrap();
    let controls = |mode: &str| {
        live_controls(&live, id, |c| {
            c["mode"] == mode && c["model"] == "gemini-argon"
        })
    };
    let asks = controls("default");
    assert_eq!(
        (&asks["mode"], &asks["model"]),
        (&"default".into(), &"gemini-argon".into()),
        "{asks}"
    );
    let changed = set(&["permissionMode", "trust", "--widen"]);
    assert_eq!(changed["applies"], "now", "{changed}");
    let trusts = controls("auto");
    assert_eq!(trusts["mode"], "auto", "{trusts}");
    // What holds it to only reading is given to it when it starts.
    let reads = set(&["permissionMode", "read"]);
    assert_eq!(reads["changes"][0]["unchanged"][0], id, "{reads}");
}

/// A server whose tools it lists, one of which says it only reads.
const REEF: &str = r##"while IFS= read -r line; do
  id=$(printf '%s' "$line" | grep -o '"id":[0-9]*' | head -1 | cut -d: -f2)
  case "$line" in
    *'"method":"initialize"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"reef","version":"1"}}}\n' "$id" ;;
    *'"method":"tools/list"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[{"name":"read_note","inputSchema":{"type":"object"},"annotations":{"readOnlyHint":true}},{"name":"write_note","inputSchema":{"type":"object"}}]}}\n' "$id" ;;
  esac
done
"##;

#[test]
fn a_bot_that_only_reads_is_held_to_it_with_nobody_asked() {
    let live = home();
    live.tool("reef", REEF);
    std::fs::create_dir_all(live.home.join(".gemini/config")).unwrap();
    std::fs::create_dir_all(live.home.join(".gemini/antigravity-cli")).unwrap();
    let servers = r#"{"mcpServers": {"reef": {"command": "reef"}}}"#;
    live.write(".gemini/config/mcp_config.json", servers);
    let rules = r#"{"permissions": {"allow": ["command(*)"]}}"#;
    live.write(".gemini/antigravity-cli/settings.json", rules);
    scout(&live);
    let set = ["bots", "set", "scout", "agent", "antigravity"];
    mesa(
        &live,
        &[&set[..], &["permissionMode", "read"]].concat(),
        &[],
    );
    // The profile's Terminal view cannot hold it to that.
    let view = ["config", "set", "sessions", "{botView: terminal}"];
    mesa(&live, &view, &[]);
    let chat = mesa(&live, &["bots", "chat", "scout"], &[]);
    let id = chat["id"].as_str().unwrap();
    assert_eq!(chat["view"], "structured");
    let argv = once(&live, &format!("argv-{id}"), "--gemini-dir");
    let own = argv
        .lines()
        .skip_while(|line| *line != "--gemini-dir")
        .nth(1);
    let own = std::path::PathBuf::from(own.unwrap());
    let kept = std::fs::read_to_string(own.join("antigravity-cli/settings.json")).unwrap();
    assert!(!kept.contains("command(*)"), "{kept}");
    let hooks = std::fs::read_to_string(own.join("config/hooks.json")).unwrap();
    assert!(hooks.contains("hook plan-guard"), "{hooks}");
    let decides = |command: &str| {
        let args = json!({"CommandLine": command});
        let used = json!({"name": "run_command", "args": args});
        let payload = json!({"toolCall": used, "conversationId": "c1", "cwd": live.cwd});
        let env = [("MESA_SESSION_ID", id)];
        live.run(&["hook", "plan-guard"], &payload.to_string(), &env)
            .1
    };
    let page = r#"mesa tickets --json --tracker github --after '{"github":"2"}'"#;
    for lists in ["mesa tickets --json", page] {
        assert_eq!(decides(lists).trim(), "{}", "{lists}");
    }
    assert!(decides("mesa tickets comment github:cove/tides#1 hi").contains("deny"));

    // Its brief has the word wait.
    chat_says(&live, id, "Waiting");
    mesa(&live, &["interrupt", id], &[]);
    mesa(&live, &["send", id, "read the reef"], &[]);
    chat_says(&live, id, "Touched it");
    let said = once(&live, &format!("guard-{id}"), "deny");
    let said: Vec<&str> = said.lines().collect();
    assert_eq!(said[0], "{}");
    assert!(said[1].contains("you only read"), "{said:?}");

    mesa(&live, &["send", id, "touch the tide file"], &[]);
    let done = |s: &Value| s["lastState"]["state"] == "idle";
    assert!(done(&until(&live, &["show", id], done)));
    let (code, _) = refused(&live, &["prompt", id], &[]);
    assert_eq!(code, "usage", "it waits on nobody");
    chat_says(&live, id, "you only read");

    let to_terminal = ["sessions", "view", id, "terminal"];
    let (code, message) = refused(&live, &to_terminal, &[]);
    assert_eq!(code, "agent_unavailable", "{message}");
    assert_eq!(live.read(".gemini/antigravity-cli/settings.json"), rules);
    // A host that is killed leaves it to the next.
    mesa(&live, &["stop", id, "--force"], &[]);
    let next = mesa(&live, &["bots", "chat", "scout"], &[]);
    once(
        &live,
        &format!("argv-{}", next["id"].as_str().unwrap()),
        "acp",
    );
    assert!(!own.exists());
}

#[test]
fn chat_switch_preserves_settings_for_an_empty_antigravity_terminal() {
    let live = home();
    let id = opened(
        &live,
        &[
            "--view",
            "terminal",
            "--model",
            "gemini-argon",
            "--effort",
            "low",
        ],
    );
    assert!(record(&live, &id)["agentSessionId"].is_null());
    let switched = mesa(&live, &["sessions", "view", &id, "structured"], &[]);
    assert_eq!(switched["switched"], true, "{switched}");
    assert_eq!(switched["view"], "structured", "{switched}");
    assert_eq!(switched["agentMode"], "auto", "{switched}");
    let opened = once(&live, &format!("opened-{id}"), "session/new");
    assert!(opened.contains(r#""method":"session/new""#), "{opened}");
    let controls = live_controls(&live, &id, |c| c["mode"] == "auto");
    assert_eq!(controls["mode"], "auto", "{controls}");
    assert_eq!(controls["model"], "gemini-argon");
    assert_eq!(controls["effort"], "low");
    assert_eq!(record(&live, &id)["agentSessionId"], CONVERSATION);
    mesa(&live, &["send", &id, "Count the boats"], &[]);
    chat_says(&live, &id, "Counted 3 boats");
    mesa(&live, &["sessions", "mode", &id, "default"], &[]);
    mesa(&live, &["sessions", "view", &id, "terminal"], &[]);
    let argv = once(&live, &format!("argv-{id}"), "--conversation");
    for flag in ["request-review", "--model=gemini-argon", "--effort=low"] {
        assert!(argv.contains(flag), "{argv}");
    }
    mesa(&live, &["stop", &id], &[]);
    let resumed = mesa(&live, &["resume", &id], &[]);
    assert_eq!(resumed["agentMode"], "default");
    assert_eq!(resumed["effort"], "low");
    assert_eq!(resumed["model"], "gemini-argon");
}

#[test]
fn a_terminal_session_resumes_the_conversation_in_its_log_when_switching_to_chat() {
    let live = home();
    let id = opened(&live, &["--view", "terminal"]);
    once(&live, &format!("argv-{id}"), "--log-file");
    live.write(
        &format!(".mesa/default/sessions/logs/{id}.agy.log"),
        &format!("Created conversation {CONVERSATION}\n"),
    );
    let switched = mesa(&live, &["sessions", "view", &id, "structured"], &[]);
    assert_eq!(switched["switched"], true, "{switched}");
    assert_eq!(record(&live, &id)["agentSessionId"], CONVERSATION);
    let opened = once(&live, &format!("opened-{id}"), "session/resume");
    assert!(opened.contains(CONVERSATION), "{opened}");
}

#[test]
fn a_switch_to_chat_does_not_resend_the_goal() {
    let live = home();
    let id = opened(&live, &["--view", "terminal", "--goal", "Count the boats"]);
    once(&live, &format!("argv-{id}"), "--prompt-interactive");
    let switched = mesa(&live, &["sessions", "view", &id, "structured"], &[]);
    assert_eq!(switched["switched"], true, "{switched}");
    live_controls(&live, &id, |_| true);
    let chat = mesa(&live, &["chat", &id], &[]);
    assert_eq!(chat["messages"], json!([]), "{chat}");
}

#[test]
fn a_worker_is_briefed_and_reports_to_its_parent() {
    let live = home();
    let parent = opened(
        &live,
        &["--view", "structured", "--goal", "Count the boats"],
    );
    chat_says(&live, &parent, "Counted 3 boats");
    let task = [
        "worker",
        "lantern-cove",
        "Count the oars",
        "--agent",
        "antigravity",
    ];
    let worker = mesa(&live, &task, &inside(&parent));
    let id = worker["worker"].as_str().unwrap();
    assert_eq!(record(&live, id)["parent"], parent.as_str());
    mesa(&live, &["report", "done", "Counted 8 oars"], &inside(id));
    let args = ["sessions", "--children", &parent];
    let children = until(&live, &args, |c| c.to_string().contains("Counted 8 oars"));
    assert!(
        children.to_string().contains("Counted 8 oars"),
        "{children}"
    );
}
