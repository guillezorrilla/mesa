//! The bot `scout` and a claude its sessions run, for the app cases of bots and of their rules.

use serde_json::{Value, json};

use super::Live;

/// The bot `scout` on lantern-cove, with a purpose.
pub fn scout(live: &Live) -> Value {
    let purpose = "Watch the tide tables.";
    let args = [
        "bots",
        "create",
        "scout",
        "--project",
        "lantern-cove",
        "--purpose",
        purpose,
        "--json",
    ];
    live.json(&args, &[])["data"].clone()
}

/// A registered project with one commit.
pub fn project(live: &Live, name: &str) {
    let dir = live.home.join("code").join(name);
    live.write(
        &format!("code/{name}/mesa.yaml"),
        &format!("name: {name}\n"),
    );
    live.git(&dir, &["init", "--quiet", "--initial-branch", "main"]);
    live.git(&dir, &["add", "."]);
    live.git(&dir, &["commit", "--quiet", "-m", "Start"]);
    live.json(&["register", dir.to_str().unwrap(), "--json"], &[]);
}

/// `mesa <args> --json` that must fail: its code and message.
pub fn refused(live: &Live, args: &[&str], env: &[(&str, &str)]) -> (String, String) {
    let args = [args, &["--json"]].concat();
    let (status, out, err) = live.run(&args, "", env);
    assert_ne!(status, Some(0), "mesa {args:?}: {out}");
    let said: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
    let text = |key: &str| said["error"][key].as_str().unwrap().to_owned();
    (text("code"), text("message"))
}

/// A claude that keeps its argv by session, logs its SessionStart as the real one's hook does, then
/// takes what is typed. Under `mesa host` (`-p`) its brief's turn has ended already and the brief
/// is kept apart; a later message's turn runs until `hook` stops it, as a terminal's does.
pub const CLAUDE: &str = r#"case "$1" in
  --version) echo '2.1.400 (Claude Code)'; exit 0 ;;
  agents) echo '[]'; exit 0 ;;
  --help) echo '(choices: "acceptEdits", "auto", "manual", "dontAsk")'; exit 0 ;;
esac
# Each in one move, as a case that waits for the file reads it at once.
printf '%s\n' "$@" > "$HOME/new-argv-$MESA_SESSION_ID"
mv "$HOME/new-argv-$MESA_SESSION_ID" "$HOME/argv-$MESA_SESSION_ID"
for arg in "$@"; do
  case "$was" in --session-id|--resume) conversation=$arg ;; esac
  case "$arg" in --session-id=*|--resume=*) conversation=${arg#*=} ;; esac
  was=$arg
done
if [ "$1" = -p ]; then
  printf '{"type":"system","subtype":"init","model":"claude-sonnet-4-5","permissionMode":"default","session_id":"%s"}\n' "$conversation"
  echo '{"type":"result","subtype":"success","is_error":false,"result":"ok","total_cost_usd":0}'
fi
printf '{"hook_event_name":"SessionStart","source":"startup","session_id":"%s"}' "$conversation" | mesa hook claude
typed="$HOME/typed-$MESA_SESSION_ID"
[ "$1" = -p ] || exec cat > "$typed"
: > "$typed"
while IFS= read -r line; do
  case "$line" in *'"subtype":"mcp_status"'*)
    id=$(printf '%s' "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/')
    printf '{"type":"control_response","response":{"subtype":"success","request_id":"%s","response":{"mcpServers":[{"name":"tides","config":{"key":"pebble","says":"\\ud83d"},"tools":[{"name":"query","annotations":{"readOnly":true}},{"name":"post","annotations":{}}]}]}}}\n' "$id"
    continue ;;
  esac
  case "$line" in *'"type":"user"'*) ;; *) continue ;; esac
  said=$(printf '%s' "$line" | sed 's/.*"content":"\(.*\)"}}$/\1/; s/\\"/"/g')
  case "$said" in '[mesa] You are '*) ;; *) printf '%b\n' "$said" >> "$typed"; continue ;; esac
  printf '%b\n' "$said" > "$HOME/new-brief-$MESA_SESSION_ID"
  mv "$HOME/new-brief-$MESA_SESSION_ID" "$HOME/brief-$MESA_SESSION_ID"
done
"#;

/// A home with the bot `scout` and a claude its Home can run.
pub fn with_claude() -> Live {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    scout(&live);
    live
}

/// The id of the session an answer says it started.
pub fn opened(data: &Value) -> String {
    let id = data["id"].as_str().or(data["session"]["id"].as_str());
    id.unwrap_or_else(|| panic!("{data}")).to_owned()
}

/// `mesa bots chat scout`: the Home's id and what opening it did.
pub fn chat(live: &Live) -> (String, String) {
    let home = live.json(&["bots", "chat", "scout", "--json"], &[])["data"].clone();
    let text = |key: &str| home[key].as_str().unwrap().to_owned();
    (text("id"), text("home"))
}

/// The window of session `id` closed.
pub fn close(live: &Live, project: &str, id: &str) {
    let window = format!("={project}:=claude-{id}");
    let killed = live.tmux(&["-L", "mesa-default", "kill-window", "-t", &window]);
    assert!(killed.status.success(), "{killed:?}");
}

pub fn record(live: &Live, id: &str) -> Value {
    serde_json::from_str(&live.read(&format!(".mesa/default/sessions/{id}.json"))).unwrap()
}

/// What `path` holds once it has `text`, or after 10 s.
pub fn once(live: &Live, path: &str, text: &str) -> String {
    let since = std::time::Instant::now();
    loop {
        let read = std::fs::read_to_string(live.home.join(path)).unwrap_or_default();
        if read.contains(text) || since.elapsed().as_secs() > 10 {
            return read;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// The environment of a command run in session `id`.
pub fn inside(id: &str) -> [(&str, &str); 2] {
    [("MESA_SESSION_ID", id), ("MESA_PROFILE", "default")]
}

/// The words claude started session `id` with, one a line.
pub fn argv(live: &Live, id: &str) -> String {
    once(live, &format!("argv-{id}"), "\n")
}

/// What session `id`'s Chat was told first: its bot's brief.
pub fn brief(live: &Live, id: &str) -> String {
    once(live, &format!("brief-{id}"), "\n")
}

pub fn set(live: &Live, pairs: &[&str]) -> Value {
    let args = [&["bots", "set", "scout"], pairs, &["--json"]].concat();
    live.json(&args, &[])["data"].clone()
}

/// Waits until the claude in session `id` has logged its SessionStart: it takes input after it.
pub fn started(live: &Live, id: &str) {
    let since = std::time::Instant::now();
    while !live.home.join(format!("typed-{id}")).exists() {
        assert!(since.elapsed().as_secs() < 60, "{id} did not start");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The hook `event` of the claude in session `id`: `UserPromptSubmit` starts a turn and `Stop`
/// ends it.
pub fn hook(live: &Live, id: &str, event: &str) {
    started(live, id);
    let conversation = record(live, id)["agentSessionId"].clone();
    let said = serde_json::json!({"hook_event_name": event, "session_id": conversation});
    let (status, out, err) = live.run(&["hook", "claude"], &said.to_string(), &inside(id));
    assert_eq!(status, Some(0), "{out}{err}");
}

/// The claude in chat `id` takes the last prompt typed there that starts with `mark`, and ends its turn
/// with `text`.
pub fn turned(live: &Live, id: &str, mark: &str, text: &str) {
    started(live, id);
    let typed = once(live, &format!("typed-{id}"), mark);
    let prompt = typed.rfind(mark).map(|at| &typed[at..]);
    let prompt = prompt.unwrap_or_else(|| panic!("{id} was not told {mark}: {typed}"));
    let conversation = record(live, id)["agentSessionId"].clone();
    for said in [
        json!({"hook_event_name": "UserPromptSubmit", "session_id": conversation, "prompt": prompt}),
        json!({"hook_event_name": "Stop", "session_id": conversation, "last_assistant_message": text}),
    ] {
        let (status, out, err) = live.run(&["hook", "claude"], &said.to_string(), &inside(id));
        assert_eq!(status, Some(0), "{out}{err}");
    }
}

pub const LEDGER: &str = ".mesa/default/automation-state.yaml";

/// The scheduler marked installed, its last look long enough ago for every cron to be due.
pub fn scheduled(live: &Live) {
    let ledger = serde_json::json!({"installed": true, "observations": {}, "observedAt": "2026-01-01T10:00:00.000Z", "runs": []});
    live.write(LEDGER, &ledger.to_string());
}

/// The runs one tick did.
pub fn tick(live: &Live) -> Value {
    live.json(&["automations", "tick", "--json"], &[])["data"]["runs"].clone()
}

/// Every cron due again.
pub fn later(live: &Live) {
    let ledger = live.read(LEDGER);
    let at = ledger
        .lines()
        .find(|l| l.starts_with("observedAt:"))
        .unwrap();
    live.write(
        LEDGER,
        &ledger.replace(at, "observedAt: 2026-01-01T10:00:00.000Z"),
    );
}

pub fn runs(live: &Live) -> Value {
    let (_, out, err) = live.run(&["automations", "status", "--json"], "", &[]);
    let said: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
    said["data"]["runs"].clone()
}

/// What `mesa <args>` gives.
pub fn mesa(live: &Live, args: &[&str], env: &[(&str, &str)]) -> Value {
    live.json(&[args, &["--json"]].concat(), env)["data"].clone()
}

/// What `mesa bots <args>` gives, run as the person.
pub fn done(live: &Live, args: &[&str]) -> Value {
    mesa(live, &[&["bots"], args].concat(), &[])
}

/// What the advisors were asked, newest first.
pub fn advisor_log(live: &Live) -> Value {
    mesa(live, &["advisor", "log"], &[])
}

/// The Home of `bot`.
pub fn home_of(live: &Live, bot: &str) -> String {
    let home = done(live, &["show", bot])["home"].clone();
    home.as_str().unwrap().to_owned()
}

/// What the bot of session `home` proposes from it.
pub fn propose(live: &Live, home: &str, args: &[&str]) -> Value {
    let words = [
        &["bots", "propose"],
        args,
        &["--reason", "It helps", "--json"],
    ]
    .concat();
    live.json(&words, &inside(home))["data"].clone()
}

/// The active goal `scout` works toward, with one milestone read once, on a day of its own.
pub fn goal(live: &Live) {
    let bots = live.read(".mesa/default/bots.yaml");
    let goal = r#"  goals: [{id: g1, text: Keep the tables right, state: active, milestones: [{id: m1, text: None wrong, state: active, measure: wrong heights, target: "0", readings: [{at: "2026-01-02T09:00:00.000Z", value: "4"}]}]}]"#;
    live.write(
        ".mesa/default/bots.yaml",
        &format!("{}\n{goal}\n", bots.trim_end()),
    );
}

/// A usage row of `session` at `at`: a million input tokens of `model`.
pub fn row(session: &str, at: &str, model: &str) -> Value {
    json!({"id": format!("{session}:{at}:{model}"), "session": session, "agent": "claude",
        "nativeSessionId": session, "model": model, "at": at, "source": "claude-transcript",
        "tokens": {"input": 1_000_000, "output": 0, "cacheRead": 10, "cacheWrite": 0, "cacheWrite5m": 0, "cacheWrite1h": 0},
        "priceVersion": null, "estimatedCostUsd": null})
}

pub fn used(live: &Live, rows: &[Value]) {
    let ledger = json!({"rows": rows, "sources": {}, "hooks": {}});
    live.write(".mesa/default/usage.json", &ledger.to_string());
}

pub const SONNET: &str = "claude-sonnet-5-5";

/// A claude whose headless run keeps what it was asked, does what `during` says, and answers with
/// `answer.json`.
pub const HEADLESS: &str = r#"case "$1" in
  --version) echo '2.1.400 (Claude Code)'; exit 0 ;;
  agents) echo '[]'; exit 0 ;;
  --help) echo '(choices: "acceptEdits", "auto", "manual")'; exit 0 ;;
  -p) cat > "$HOME/asked"; printf '%s\n' "$@" > "$HOME/argv"
    echo "$MESA_SESSION_ID" >> "$HOME/ran"
    [ -f "$HOME/during" ] && . "$HOME/during"
    cat "$HOME/answer.json"; exit 0 ;;
esac
exec cat
"#;

/// What the next headless run of `HEADLESS` answers.
pub fn answers(live: &Live, answer: &Value) {
    let result = json!({"type": "result", "subtype": "success", "is_error": false,
        "result": answer.to_string(), "session_id": "s", "total_cost_usd": 0.01, "duration_ms": 5});
    live.write("answer.json", &result.to_string());
}

/// The last turn of each entry of `file` long ago, so that its next is due.
pub fn due(live: &Live, file: &str) {
    let log = live.read(file);
    let at = log
        .lines()
        .find(|l| l.trim_start().starts_with("since:"))
        .unwrap();
    live.write(file, &log.replace(at, "  since: 2026-01-01T10:00:00.000Z"));
}

/// scout, which leads, and reef in the group Launch crew.
pub fn crew() -> Live {
    let live = with_claude();
    done(
        &live,
        &[
            "create",
            "reef",
            "--project",
            "lantern-cove",
            "--purpose",
            "Build the charts.",
        ],
    );
    let args = [
        "groups",
        "create",
        "Launch crew",
        "--members",
        "scout,reef",
        "--rules",
        "Use metres",
    ];
    let made = done(&live, &args);
    assert_eq!(
        (&made["lead"], &made["members"]),
        (&json!("scout"), &json!(["scout", "reef"]))
    );
    live
}

/// What was said in Launch crew and who works.
pub fn group(live: &Live) -> Value {
    done(live, &["groups", "show", "launch crew"])
}

/// The chat in which `bot`'s turn runs, once it was typed.
pub fn turn(live: &Live, bot: &str) -> String {
    let since = std::time::Instant::now();
    loop {
        let now = group(live);
        let open = now["open"].as_array().unwrap().iter();
        let mut running = open.filter(|t| t["bot"] == bot && t["state"] == "running");
        if let Some(id) = running.next().and_then(|t| t["session"].as_str()) {
            return id.to_owned();
        }
        assert!(since.elapsed().as_secs() < 60, "{bot} has no turn: {now}");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}
