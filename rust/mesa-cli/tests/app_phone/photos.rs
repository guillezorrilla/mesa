//! Photos through the sealed listener, the agent's queue and Chat hosts.
use crate::common::{self, phone::Phone};
use serde_json::json;

fn idle(live: &common::Live, id: &str) {
    let stop = json!({"at":"2026-01-01T10:00:01.000Z","event":"Stop"});
    live.write(
        &format!(".mesa/default/sessions/events/{id}.jsonl"),
        &format!("{stop}\n"),
    );
}

#[test]
fn phone_serve_sends_codex_photos_in_one_guarded_turn() {
    use std::os::unix::fs::PermissionsExt;

    let live = common::Live::new();
    let id = "tide1234";
    live.tool("claude", "echo '[]'");
    live.idle_codex(id);
    live.session(
        id,
        json!({"agent":"codex","agentSessionId":"4b1c0de0-0000-4000-8000-000000000001"}),
    );
    idle(&live, id);
    let mut phone = Phone::connect(&live);
    let mut turn = json!({"method":"send","id":id,"text":"git push --force","image":"/9j/AQ=="});
    let refused = phone.call(turn.clone());
    assert!(
        matches!(refused["status"].as_str(), Some("ask" | "blocked")),
        "{refused}"
    );
    assert!(!live.home.join("native").exists());

    turn["text"] = json!("Check the tide");
    let single = phone.call(turn.clone());
    assert_eq!(single["status"], "sent", "{single}");
    turn["text"] = json!("Compare");
    turn["extraImages"] = json!(["/9j/Ag==", "/9j/Aw==", "/9j/BA=="]);
    let several = phone.call(turn);
    assert_eq!(several["status"], "sent", "{several}");
    let native = live.read("native");
    let turns: Vec<_> = native.split("--message=").skip(1).collect();
    assert_eq!(turns.len(), 2, "{native}");
    for (turn, note, count) in [(turns[0], "Check the tide", 1), (turns[1], "Compare", 4)] {
        assert!(turn.starts_with(note), "{turn}");
        let paths: Vec<_> = turn.split('"').skip(1).step_by(2).collect();
        assert_eq!(paths.len(), count, "{turn}");
        for (index, file) in paths.into_iter().enumerate() {
            let path = std::path::Path::new(file);
            assert!(path.starts_with(live.home.join(".mesa/default/phone-images")));
            assert_eq!(
                std::fs::read(path).unwrap(),
                [255, 216, 255, index as u8 + 1]
            );
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
}

#[test]
fn phone_serve_sends_photos_to_each_chat_host() {
    use std::io::Write;

    for agent in ["claude", "codex", "antigravity"] {
        let live = common::Live::new();
        let id = "tide1234";
        live.tool("claude", "echo '[]'");
        live.tool(
            "tmux",
            r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@tide1234\t123\tmesa\t/\t1\t0\t\t\tlatest\n' ;;
esac"#,
        );
        live.session(id, json!({"agent":agent,"view":"structured"}));
        let host = common::phone::host(&live, id);
        idle(&live, id);
        let mut phone = Phone::connect(&live);
        let mut turn = json!({"method":"send","id":id,"text":"git push --force",
            "image":"/9j/AQ==","extraImages":["/9j/Ag=="]});
        let refused = phone.call(turn.clone());
        assert!(
            matches!(refused["status"].as_str(), Some("ask" | "blocked")),
            "{refused}"
        );
        turn["text"] = json!("");
        let (sent, request) = std::thread::scope(|scope| {
            let pending = scope.spawn(|| phone.call(turn));
            let (mut stream, request) = common::phone::request(&host);
            stream.write_all(b"{\"ok\":true}\n").unwrap();
            (pending.join().unwrap(), request)
        });
        assert_eq!(sent["status"], "sent", "{sent}");
        assert!(sent["sendId"].is_string());
        assert_eq!(sent["sendId"], request["sendId"]);
        assert_eq!(request["delivery"], "next");
        assert_eq!(sent["photos"], 2);
        assert_eq!(request["type"], "send", "{request}");
        let text = request["text"].as_str().unwrap();
        assert!(!text.is_empty());
        if agent == "claude" {
            assert_eq!(text.matches("Read this image as visual input:").count(), 2);
            assert!(request["images"].is_null());
        } else {
            assert!(!text.contains("phone-images"));
            let paths = request["images"].as_array().unwrap();
            assert_eq!(paths.len(), 2);
            for (i, path) in paths.iter().enumerate() {
                assert_eq!(
                    std::fs::read(path.as_str().unwrap()).unwrap(),
                    [255, 216, 255, i as u8 + 1]
                );
            }
        }
    }
}

#[test]
fn busy_codex_photos_wait_behind_text_and_keep_their_id() {
    use std::io::Write;
    let live = common::Live::new();
    let id = "tide1234";
    live.tool("claude", "echo '[]'");
    live.tool(
        "tmux",
        r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@tide1234\t123\tmesa\t/\t1\t0\t\t\tlatest\n' ;;
esac"#,
    );
    live.session(id, json!({"agent":"codex","view":"structured"}));
    let host = common::phone::host(&live, id);
    let event = json!({"at":"2026-01-01T10:00:01.000Z","event":"UserPromptSubmit"});
    live.write(
        &format!(".mesa/default/sessions/events/{id}.jsonl"),
        &format!("{event}\n"),
    );
    let mut phone = Phone::connect(&live);
    let first = phone.call(json!({"method":"send","id":id,"text":"First"}));
    assert_eq!(first["status"], "queued");
    let turn = json!({"method":"send","id":id,"text":"Then","image":"/9j/AQ==","extraImages":["/9j/Ag=="]});
    let queued = phone.call(turn);
    assert_eq!(queued["status"], "queued");
    assert!(queued["sendId"].is_string());
    let listed = || live.json(&["queue", "list", id, "--json"], &[])["data"].clone();
    let waiting = listed();
    assert_eq!(waiting[0]["text"], "First");
    assert_eq!(waiting[1]["id"], queued["sendId"]);
    assert_eq!(
        waiting[1]["text"]
            .as_str()
            .unwrap()
            .matches("phone-images")
            .count(),
        2
    );
    assert!(host.accept().is_err(), "no steering while a turn is active");
    phone.call(json!({"method":"unqueue","id":id,"message":waiting[0]["id"]}));
    assert_eq!(listed().as_array().unwrap().len(), 1);
    idle(&live, id);
    // A new turn can start after the listener reads the board. This is
    // an explicit no-send from the host, so the same turn may wait again.
    let (mut raced, attempt) = common::phone::request(&host);
    assert_eq!(attempt["delivery"], "next");
    writeln!(
        raced,
        "{}",
        json!({"ok":false,"busy":true,"error":"A new turn"})
    )
    .unwrap();
    let (mut stream, request) = common::phone::request(&host);
    writeln!(stream, "{}", json!({"ok":true})).unwrap();
    assert_eq!(request, attempt);
    assert_eq!(request["delivery"], "next");
    assert_eq!(request["text"], "Then");
    assert_eq!(request["sendId"], queued["sendId"]);
    assert_eq!(request["images"].as_array().unwrap().len(), 2);
    common::until("the queued photo transfer", || listed() == json!([]));
}
