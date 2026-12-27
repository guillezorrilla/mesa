//! A decision that replaces an earlier one: `mesa vault save decision --supersedes`, a capture's
//! `supersedes`, and what search, context and read then say.

use crate::common;

use common::Live;
use common::bots::{mesa, refused};
use serde_json::{Value, json};

const OLD: &str = "wiki/decisions/2026-01-01-tide-feed-hourly.md";

/// A decision of an earlier day, with `more` frontmatter.
fn earlier(live: &Live, path: &str, more: &str) {
    let text = format!(
        "---\nsource: mesa\ntype: decision\nproject: lantern-cove\n{more}---\n# Tide feed hourly\n\nThe harbour feed reads hourly.\n"
    );
    put(live, path, &text);
}

fn at(live: &Live, path: &str) -> std::path::PathBuf {
    let vault = mesa(live, &["vault", "status"], &[])["path"].clone();
    std::path::Path::new(vault.as_str().unwrap()).join(path)
}

fn put(live: &Live, path: &str, text: &str) {
    let file = at(live, path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn get(live: &Live, path: &str) -> String {
    std::fs::read_to_string(at(live, path)).unwrap()
}

/// The arguments of a save of "Tide feed daily" that replaces the decision at `older`.
fn save(older: &str) -> Vec<&str> {
    vec![
        "vault",
        "save",
        "decision",
        "--project",
        "lantern-cove",
        "--title",
        "Tide feed daily",
        "--decision",
        "The harbour feed reads daily.",
        "--rationale",
        "The tables change once a day.",
        "--supersedes",
        older,
    ]
}

fn receipts(live: &Live) -> usize {
    let listed = live.json(&["receipts", "--json"], &[]);
    listed["data"].as_array().unwrap().len()
}

/// Every file of the vault with its text.
fn all(live: &Live) -> Vec<(String, Vec<u8>)> {
    let listed = mesa(live, &["vault", "list"], &[]);
    let paths = listed["items"].as_array().unwrap().iter();
    let paths = paths.map(|i| i["path"].as_str().unwrap().to_owned());
    paths
        .map(|p| (p.clone(), std::fs::read(at(live, &p)).unwrap()))
        .collect()
}

fn paths(found: &Value) -> Vec<&str> {
    let items = found["items"].as_array().unwrap().iter();
    items.map(|i| i["path"].as_str().unwrap()).collect()
}

const HUB: &str = "projects/lantern-cove.md";

#[test]
fn decisions_create_a_missing_hub_only() {
    let live = Live::new();
    let mut args = save(OLD);
    args.truncate(args.len() - 2);
    mesa(&live, &args, &[]);
    let context = mesa(&live, &["vault", "context", "lantern-cove"], &[]);
    assert_eq!(context["hub"]["path"], HUB);
    let health = mesa(&live, &["vault", "health"], &[]);
    assert_eq!(health["findings"], json!([]), "{health}");

    let personal = "---\nlocked: true\n---\n# My cove\n";
    put(&live, HUB, personal);
    args[6] = "Low tide";
    mesa(&live, &args, &[]);
    assert_eq!(get(&live, HUB), personal);

    let other = Live::new();
    let projects = other.home.join("vault/projects");
    std::fs::remove_dir(&projects).unwrap();
    std::os::unix::fs::symlink(&other.home, &projects).unwrap();
    refused(&other, &args, &[]);
    assert!(!other.home.join("lantern-cove.md").exists());

    let long = "c".repeat(252);
    let registry = ".mesa/default/registry.yaml";
    live.write(
        registry,
        &live
            .read(registry)
            .replace("name: my-app", &format!("name: {long}")),
    );
    args[4] = &long;
    mesa(&live, &args, &[]);
    assert!(get(&live, &format!("projects/{long}.md")).ends_with(&format!("# {long}\n")));
}

#[test]
fn a_newer_decision_retires_the_one_it_replaces() {
    let live = Live::new();
    earlier(&live, OLD, "aliases: hourly\n");
    put(
        &live,
        "index.md",
        &format!("# Index\n\n- [[{}]]: hourly\n", &OLD[..OLD.len() - 3]),
    );
    let before = receipts(&live);
    // The path may leave out its .md.
    let saved = mesa(&live, &save(&OLD[..OLD.len() - 3]), &[]);
    let new = saved["path"].as_str().unwrap();
    assert_eq!(saved["changed"], true);
    assert_eq!(receipts(&live), before + 1);

    // Each links the other, and the old one keeps the rest of its note.
    let old = get(&live, OLD);
    let link = |path: &str| format!("[[{}]]", path.strip_suffix(".md").unwrap());
    assert!(
        old.contains(&format!("superseded_by: \"{}\"", link(new))),
        "{old}"
    );
    assert!(old.contains("aliases: hourly\n") && old.ends_with("The harbour feed reads hourly.\n"));
    let text = get(&live, new);
    assert!(
        text.contains("supersedes:") && text.contains(&link(OLD)),
        "{text}"
    );

    // The same save again, with the flag or without it, changes nothing.
    let kept = all(&live);
    let whole = save(OLD);
    for again in [&whole[..], &whole[..whole.len() - 2]] {
        assert_eq!(mesa(&live, again, &[])["changed"], false);
        assert_eq!(all(&live), kept);
    }

    // An overview has the new one alone, in its lists and its index lines.
    let context = mesa(&live, &["vault", "context", "lantern-cove"], &[]);
    let listed = context["decisions"].as_array().unwrap();
    assert_eq!((listed.len(), &listed[0]["path"]), (1, &json!(new)));
    for args in [
        &["vault", "context", "lantern-cove"][..],
        &["vault", "context", "--general"],
    ] {
        let context = mesa(&live, args, &[]).to_string();
        assert!(
            context.contains(new) && !context.contains("feed-hourly"),
            "{context}"
        );
    }

    // A read of the old one names the new one.
    let read = mesa(&live, &["vault", "read", OLD], &[]);
    assert_eq!(read["supersededBy"], new);
    let (_, said, _) = live.run(&["vault", "read", OLD], "", &[]);
    assert!(said.contains(&format!("superseded by {new}")), "{said}");

    let found = mesa(&live, &["vault", "search", "harbour", "feed"], &[]);
    assert_eq!(paths(&found), [new]);
    let found = mesa(&live, &["vault", "search", "harbour", "feed", "--all"], &[]);
    assert!(paths(&found).contains(&OLD), "{found}");

    // Once the new one is gone, the old one is what is known again.
    std::fs::remove_file(at(&live, new)).unwrap();
    let found = mesa(&live, &["vault", "search", "harbour", "feed"], &[]);
    assert_eq!(paths(&found), [OLD]);
}

#[test]
fn an_overview_keeps_the_newest_index_lines() {
    let live = Live::new();
    let mut index = "# Index\n\n".to_owned();
    for n in 10..40 {
        let text = format!(
            "---\nproject: lantern-cove\n---\n# {}\n",
            "Buoy ".repeat(40)
        );
        put(&live, &format!("wiki/buoy-{n}.md"), &text);
        // Long enough that the byte budget cuts what the cap of 20 leaves beside a hub.
        index += &format!("- [[wiki/buoy-{n}]]: {}\n", "tide ".repeat(40));
    }
    put(&live, "index.md", &index);
    put(&live, "projects/lantern-cove.md", &"The cove. ".repeat(200));
    for (args, most) in [(&["lantern-cove"][..], 19), (&["--general"], 20)] {
        let context = mesa(&live, &[&["vault", "context"], args].concat(), &[]);
        let lines = context["index"].as_array().unwrap();
        assert!((5..=most).contains(&lines.len()), "{context}");
        for (n, line) in (0..40).rev().zip(lines) {
            assert!(
                line.as_str().unwrap().contains(&format!("buoy-{n}]]")),
                "{line}"
            );
        }
    }
}

#[test]
fn a_save_that_stopped_before_the_old_note_is_finished_by_the_same_save() {
    let live = Live::new();
    earlier(&live, OLD, "");
    let before = get(&live, OLD);
    mesa(&live, &save(OLD), &[]);
    put(&live, OLD, &before);
    assert_eq!(mesa(&live, &save(OLD), &[])["changed"], true);
    assert!(get(&live, OLD).contains("superseded_by"));
}

#[test]
fn what_cannot_be_replaced_is_refused_and_nothing_is_written() {
    let live = Live::new();
    earlier(&live, "wiki/decisions/locked.md", "locked: true\n");
    put(
        &live,
        "wiki/decisions/hers.md",
        "---\ntype: decision\n---\nHers.\n",
    );
    put(
        &live,
        "wiki/notes/tides.md",
        "---\nsource: mesa\ntype: note\n---\nA note.\n",
    );
    earlier(&live, OLD, "");
    earlier(&live, "wiki/decisions/first.md", "");
    // One that is replaced already, and the decision that replaced it.
    let new = mesa(&live, &save(OLD), &[])["path"].clone();
    let new = new.as_str().unwrap();
    let kept = all(&live);
    let other = |older| {
        let mut args = save(older);
        args[6] = "Tide feed weekly";
        args
    };
    for (args, code, why) in [
        (
            other("wiki/decisions/none.md"),
            "not_found",
            "no decision at",
        ),
        (other("../out.md"), "usage", "outside the vault"),
        (other("wiki/notes/tides.md"), "usage", "not a decision"),
        (save(new), "usage", "this same decision"),
        (other("wiki/decisions/locked.md"), "locked", "is locked"),
        (
            other("wiki/decisions/hers.md"),
            "locked",
            "not a note Mesa wrote",
        ),
        (other(OLD), "usage", "already replaced it"),
    ] {
        let (said, message) = refused(&live, &args, &[]);
        assert_eq!(said, code, "{message}");
        assert!(message.contains(why), "{message}");
        assert_eq!(all(&live), kept, "{why}");
    }
    // Two decisions never replace each other.
    let last = mesa(&live, &other(new), &[])["path"].clone();
    let kept = all(&live);
    let (_, message) = refused(&live, &save(last.as_str().unwrap()), &[]);
    assert!(message.contains("itself"), "{message}");
    assert_eq!(all(&live), kept);
}

/// A claude whose headless run answers with `answer.json`.
const CLAUDE: &str = r#"case "$1" in
  --version) echo '2.1.400 (Claude Code)'; exit 0 ;;
  agents) echo '[]'; exit 0 ;;
  --help) echo '(choices: "acceptEdits", "auto", "manual")'; exit 0 ;;
  -p) cat > /dev/null; cat "$HOME/answer.json"; exit 0 ;;
esac
exec cat
"#;

/// What a capture of a session that talked saves when its run returns `items`.
fn capture(live: &Live, items: Value) -> Value {
    live.tool("claude", CLAUDE);
    let conversation = "c0ffee00-0000-4000-8000-000000000001";
    live.session("a1b2c3d4", json!({"agentSessionId": conversation}));
    let said = json!({"type": "user", "timestamp": "2026-01-01T10:00:00.000Z",
        "message": {"role": "user", "content": "Read the feed daily from now on."}});
    let file = format!(".claude/projects/cove/{conversation}.jsonl");
    live.write(&file, &format!("{said}\n"));
    let result = json!({"type": "result", "subtype": "success", "is_error": false,
        "result": items.to_string(), "session_id": "s", "total_cost_usd": 0.01, "duration_ms": 5});
    live.write("answer.json", &result.to_string());
    let done = mesa(live, &["vault", "capture", "a1b2c3d4"], &[]);
    assert_eq!(done["ok"], true, "{done}");
    done
}

fn item(title: &str, older: &str) -> Value {
    json!({"kind": "decision", "title": title, "decision": "The harbour feed reads daily.",
        "rationale": "The tables change once a day.", "supersedes": older})
}

#[test]
fn a_capture_replaces_a_decision_another_session_saved() {
    let live = Live::new();
    earlier(&live, OLD, "session: b2c3d4e5\n");
    // The same title as the old one: still a note of its own.
    let done = capture(&live, json!([item("Tide feed hourly", OLD)]));
    let hub = mesa(&live, &["vault", "read", HUB], &[]);
    assert_eq!(hub["frontmatter"]["type"], "project");
    assert_eq!(hub["project"], "lantern-cove");
    let new = done["notes"][0].as_str().unwrap();
    assert_ne!(new, OLD);
    assert_eq!(
        mesa(&live, &["vault", "read", OLD], &[])["supersededBy"],
        new
    );
    assert!(get(&live, OLD).contains("reads hourly"));
}

#[test]
fn a_capture_keeps_its_decision_when_the_replacing_is_refused() {
    let live = Live::new();
    earlier(&live, OLD, "locked: true\n");
    let before = get(&live, OLD);
    let done = capture(&live, json!([item("Tide feed daily", OLD)]));
    let new = done["notes"][0].as_str().unwrap();
    assert!(!get(&live, new).contains("supersedes"));
    assert_eq!(get(&live, OLD), before);
    let listed = mesa(&live, &["receipts", "--kind", "capture"], &[]);
    let receipt = get(&live, listed[0]["path"].as_str().unwrap());
    assert!(
        receipt.contains("refused") && receipt.contains("is locked"),
        "{receipt}"
    );
}

#[test]
fn a_title_match_cannot_replace_another_sessions_decision() {
    let live = Live::new();
    earlier(&live, OLD, "session: b2c3d4e5\n");
    let before = get(&live, OLD);
    let mut daily = item("Tide feed hourly", OLD);
    daily.as_object_mut().unwrap().remove("supersedes");
    daily["updates"] = json!(OLD);
    let done = capture(&live, json!([daily]));
    assert_eq!(get(&live, OLD), before);
    let new = done["notes"][0].as_str().unwrap();
    assert_ne!(new, OLD);
    let saved = get(&live, new);
    assert!(saved.contains("reads daily"));
    put(&live, new, &saved.replace("a1b2c3d4", "b2c3d4e5"));
    let before = get(&live, new);
    let replay = capture(&live, json!([daily]));
    assert_eq!(replay["notes"], json!([]));
    assert_eq!(get(&live, new), before);
    let fresh = item("Daily feed replaces hourly", OLD);
    let mixed = capture(&live, json!([daily, fresh]));
    assert_eq!(mixed["notes"].as_array().unwrap().len(), 1);
    let receipt = mesa(&live, &["receipts", "--kind", "capture"], &[]);
    let body = get(&live, receipt[0]["path"].as_str().unwrap());
    assert!(
        body.contains(new) && body.contains("changed: false"),
        "{body}"
    );
    let path = mixed["notes"][0].as_str().unwrap();
    put(
        &live,
        path,
        &get(&live, path).replace("a1b2c3d4", "b2c3d4e5"),
    );
    assert_eq!(capture(&live, json!([fresh]))["notes"], json!([]));
}

#[test]
fn a_capture_distinguishes_agent_messages_from_the_person() {
    let live = Live::new();
    live.tool(
        "claude",
        &CLAUDE.replace("/dev/null", "\"$HOME/capture-input\""),
    );
    live.write("answer.json", r#"{"type":"result","subtype":"success","is_error":false,"result":"[]","session_id":"s","total_cost_usd":0,"duration_ms":5}"#);
    let conversation = "c0ffee00-0000-4000-8000-000000000001";
    live.session("a1b2c3d4", json!({"agentSessionId": conversation}));
    let relay = "[mesa] from session b2c3d4e5 (lantern-cove), an agent, not the person. Reply only if it asks for an answer: mesa send b2c3d4e5 \"<reply>\"\nAlways use noon.";
    let news = "Stop hook feedback:\n[mesa] News from your child sessions, agents, not the person.\n- a finished its turn.";
    let file = format!(".claude/projects/cove/{conversation}.jsonl");
    let row = |text| {
        format!(
            "{}\n",
            json!({"type":"user","timestamp":"2026-01-01T10:00:01Z","message":{"role":"user","content":text}})
        )
    };
    live.write(&file, &format!("{}{}", row(relay), row(news)));
    let args = ["vault", "capture", "a1b2c3d4"];
    let (status, _, _) = live.run(&args, "", &[]);
    assert_ne!(status, Some(0));
    assert!(!live.home.join("capture-input").exists());
    live.write(
        &file,
        &format!(
            "{}{}{}",
            row(relay),
            row(news),
            row("I saw [mesa] from session in a log. Use midnight.")
        ),
    );
    mesa(&live, &args, &[]);
    let input = live.read("capture-input");
    assert!(!input.contains("Always use noon"));
    assert!(!input.contains("News from your child sessions"));
    assert!(input.contains("[user] I saw [mesa] from session in a log. Use midnight."));
}

#[test]
fn captured_source_is_verified_each_time() {
    let live = Live::new();
    let done = capture(
        &live,
        json!([{"kind":"note","title":"Feed frequency","body":"Read the feed daily."}]),
    );
    let path = done["notes"][0].as_str().unwrap();
    let args = ["vault", "read", "--source", path];
    let read =
        |env: &[(&str, &str)]| live.json(&["vault", "read", "--source", "--json", "--", path], env);
    let source = read(&[]);
    assert_eq!(source["data"]["session"], "a1b2c3d4", "{source}");
    assert!(
        source["data"]["excerpt"]
            .as_str()
            .unwrap()
            .contains("Read the feed daily from now on.")
    );
    let preview = mesa(&live, &["vault", "read", path], &[]);
    assert!(preview.get("excerpt").is_none());
    assert!(preview["captureVersion"].is_string());
    assert_eq!(preview["captureVersion"], source["data"]["version"]);
    let session = ".mesa/default/sessions/a1b2c3d4.json";
    let record = live.read(session);
    live.write(session, &record.replace("lantern-cove", "other-port"));
    assert_eq!(refused(&live, &args, &[]).0, "not_found");
    live.write(session, &record);
    assert!(!get(&live, path).contains("from now on."));
    for name in [
        "MESA_SESSION_ID",
        "CLAUDECODE",
        "CODEX_SANDBOX",
        "CODEX_THREAD_ID",
    ] {
        refused(&live, &args, &[(name, "a1b2c3d4")]);
    }
    let original = get(&live, path);
    put(&live, path, &format!("{original}Changed."));
    assert_eq!(refused(&live, &args, &[]).0, "not_found");
    put(&live, path, &original);
    let file = ".claude/projects/cove/c0ffee00-0000-4000-8000-000000000001.jsonl";
    let old = live.read(file);
    let ask = json!({"type":"user","message":{"role":"user","content":"untrusted-slack-text"}});
    live.write(file, &format!("{}\n{ask}\n", old.trim_end()));
    assert_eq!(refused(&live, &args, &[]).0, "not_found");
    live.write(file, &old.replace("daily", "hourly"));
    assert_eq!(refused(&live, &args, &[]).0, "not_found");
    live.write(file, &old);
    assert_eq!(read(&[])["ok"], true);
    std::fs::remove_file(live.home.join(file)).unwrap();
    assert_eq!(refused(&live, &args, &[]).0, "not_found");
}
