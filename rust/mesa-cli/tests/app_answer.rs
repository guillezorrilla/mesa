//! The app cases of `mesa answer` (tests/cases), each run by tests/common.

use crate::common;

use common::{Live, case, message, until};
use serde_json::{Value, json};

/// Claude Code's dialog of one question that takes several choices, as
/// docs/spikes/prompt-answers.md has it, its field for a typed answer left alone.
const DIALOG: &str = r#"
stty -icanon -echo min 1
at=1; a=' '; b=' '; c=' '; esc=$(printf '\033')
flip() { [ "$1" = ' ' ] && echo '✔' || echo ' '; }
while :; do
  printf '\033[2J\033[H──────\n  Ask · Gear\n\n  What goes on board?\n'
  n=0
  for row in "1. [$a] Nets" "2. [$b] Lamps" "3. [$c] Charts" "4. [ ] Type something else" "   Submit"; do
    n=$((n + 1)); [ $n = $at ] && printf '  ❯ %s\n' "$row" || printf '    %s\n' "$row"
  done
  [ $at -lt 4 ] && printf '\n  space to toggle · esc to cancel\n' || printf '\n  enter to confirm · esc to cancel\n'
  IFS= read -rsn1 key
  case "$at$key" in
    *"$esc") IFS= read -rsn2 key
      case "$key" in ?B) at=$((at + 1)) ;; ?A) at=$((at - 1)) ;; ?C) at=5 ;; esac ;;
    [123]1) a=$(flip "$a") ;;
    [123]2) b=$(flip "$b") ;;
    [123]3) c=$(flip "$c") ;;
    5) break ;;
  esac
done
printf '\033[2J\033[Hsent [%s%s%s]\n' "$a" "$b" "$c"
sleep 60
"#;

fn said(live: &Live, args: &[&str]) -> Value {
    let (_, out, err) = live.run(args, "", &[]);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("mesa {args:?}: {e}\n{out}{err}"))
}

#[test]
fn answer_question_of_several_choices() {
    let live = Live::new();
    live.write("dialog.sh", DIALOG);
    let script = live.home.join("dialog.sh");
    let window = live.window(&format!("bash '{}'", script.display()));
    let input = json!({"questions": [{"header": "Gear", "question": "What goes on board?", "multiSelect": true,
        "options": [{"label": "Nets"}, {"label": "Lamps"}, {"label": "Charts"}]}]});
    live.session(
        "a1b2c3d4",
        json!({
            "tmux": {"socket": "mesa-default", "session": "mesa", "window": window},
            "lastState": {"state": "waiting-question", "confidence": 1, "at": "2026-01-01T10:00:00.000Z", "source": "hook"},
        }),
    );
    let event = json!({"at": "2026-01-01T10:00:00.000Z", "event": "PermissionRequest",
        "payload": {"tool_name": "AskUserQuestion", "tool_input": input}});
    live.write(
        ".mesa/default/sessions/events/a1b2c3d4.jsonl",
        &format!("{event}\n"),
    );
    let mut prompt = Value::Null;
    until("prompt", || {
        prompt = said(&live, &["prompt", "a1b2c3d4", "--json"]);
        prompt["data"]["status"] == "pending"
    });
    let prompt = &prompt["data"];
    assert_eq!(prompt["questions"][0]["multi"], true, "{prompt}");
    let answer = |more: &[&str]| said(&live, &[&["answer", "a1b2c3d4", "--json"], more].concat());
    let stale = answer(&["--option", "1", "--prompt", "000000000000"]);
    assert!(message(&stale).starts_with("stale answer"), "{stale}");
    let none = answer(&["--option", "7"]);
    assert_eq!(
        message(&none),
        "no option 7 on question 1; choose from: 1, 2, 3"
    );
    let id = prompt["id"].as_str().unwrap();
    let sent = answer(&["--option", "1,3", "--prompt", id]);
    let given = "What goes on board?: Nets, Charts";
    assert_eq!(sent["data"]["answer"], given, "{sent}");
    assert_eq!(sent["data"]["sent"], true, "{sent}");
    let shown = live.tmux(&["-L", "mesa-default", "capture-pane", "-p", "-t", &window]);
    let shown = String::from_utf8_lossy(&shown.stdout).into_owned();
    assert!(shown.contains("sent [✔ ✔]"), "{shown}");
    assert_eq!(common::holding(&live.home, given).len(), 1);
}

#[test]
fn answer_help() {
    case("answer-help", &["answer", "--help"], 0);
}

#[test]
fn answer_json() {
    case("answer-json", &["answer", "b2c3d4e5", "--json"], 3);
}

#[test]
fn answer_unknown_json() {
    case(
        "answer-unknown-json",
        &["answer", "nope", "--option", "1", "--json"],
        3,
    );
}

#[test]
fn answer_unknown_text() {
    case("answer-unknown-text", &["answer", "b2c3d4e5", "1"], 3);
}

#[test]
fn answer_via_bogus_json() {
    case(
        "answer-via-bogus-json",
        &["answer", "b2c3d4e5", "1", "--via", "fax", "--json"],
        2,
    );
}
