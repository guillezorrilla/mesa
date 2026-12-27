//! The app cases of `mesa impact` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn example_009_impact() {
    case("example-009-impact", &["impact"], 0);
}

#[test]
fn impact_days_bad_json() {
    case(
        "impact-days-bad-json",
        &["impact", "--days", "x", "--json"],
        2,
    );
}

#[test]
fn impact_days_json() {
    case(
        "impact-days-json",
        &["impact", "--days", "3650", "--json"],
        0,
    );
}

#[test]
fn impact_help() {
    case("impact-help", &["impact", "--help"], 0);
}

#[test]
fn impact_json() {
    case("impact-json", &["impact", "--json"], 0);
}

#[test]
fn impact_mark_help() {
    case("impact-mark-help", &["impact", "mark", "--help"], 0);
}

#[test]
fn impact_mark_json() {
    case("impact-mark-json", &["impact", "mark", "x", "--json"], 3);
}

#[test]
fn impact_mark_none_json() {
    case(
        "impact-mark-none-json",
        &["impact", "mark", "m1", "--json"],
        3,
    );
}

#[test]
fn impact_mark_receipt_json() {
    case(
        "impact-mark-receipt-json",
        &["impact", "mark", "01KDXA0000000000000000000B", "--json"],
        0,
    );
}

#[test]
fn impact_project_json() {
    case(
        "impact-project-json",
        &["impact", "--project", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn impact_project_unknown_json() {
    case(
        "impact-project-unknown-json",
        &["impact", "--project", "nope", "--json"],
        3,
    );
}

#[test]
fn impact_session_unknown_json() {
    case(
        "impact-session-unknown-json",
        &["impact", "--session", "abcd1234", "--json"],
        3,
    );
}

#[test]
fn feedback_respects_scope_and_undo() {
    use common::bots::{inside, mesa, refused};
    use serde_json::json;
    let live = common::Live::new();
    let run = |args: &[&str]| mesa(&live, args, &[]);
    let report = || run(&["impact", "--project", "lantern-cove", "--days", "3650"]);
    let at = "2026-01-01T10:01:00.000Z";
    let session = "ab12cd34";
    live.session(session, json!({"agentSessionId":"builder"}));
    let mut transcript = String::new();
    for (id, error) in [("a", "not found"), ("b", "not found"), ("c", "timeout")] {
        for (role, block) in [
            (
                "assistant",
                json!({"type":"tool_use","name":"Bash","id":id,"input":{"command":"pnpm build --private-input"}}),
            ),
            (
                "user",
                json!({"type":"tool_result","tool_use_id":id,"is_error":true,"content":format!("{error} PRIVATE_OUTPUT xoxb-invented12345")}),
            ),
        ] {
            transcript.push_str(&format!(
                "{}\n",
                json!({"type":role,"timestamp":at,"message":{"role":role,"content":[block]}})
            ));
        }
    }
    let compound = transcript
        .replace("pnpm build --private-input", "pnpm build && pnpm test")
        .replace("not found", "timeout");
    let multiline = compound
        .replace(" && ", "\\n")
        .replace("pnpm build", "cargo test");
    live.session(
        "cc22dd33",
        json!({"agentSessionId":"fork","parent":session,"forkOf":"builder"}),
    );
    live.write(".claude/projects/fixture/fork.jsonl", &transcript);
    live.session(
        "cc22dd34",
        json!({"agentSessionId":"nested","parent":"cc22dd33","forkOf":"fork"}),
    );
    live.write(".claude/projects/fixture/nested.jsonl", &transcript);
    live.write(
        ".claude/projects/fixture/builder.jsonl",
        &format!("{transcript}{compound}{multiline}"),
    );
    for i in 0..12 {
        live.write(&format!("vault/wiki/notes/problem-{i}.md"), "---\ntype: note\nproject: lantern-cove\n---\n# pnpm build missing dependency\nStill unresolved.\n");
    }
    live.session("ac12cd34",json!({"agentSessionId":"builder","startedAt":"2026-01-01T11:00:00.000Z","resumedFrom":session}));
    assert!(
        run(&["impact", "--session", "ac12cd34", "--days", "3650"])
            .get("failures")
            .is_none()
    );
    for i in 0..40 {
        live.session(&format!("dd{i:06}"),json!({"project":"my-app","agentSessionId":format!("other-{i}"),"startedAt":"2026-01-01T12:00:00.000Z"}));
    }
    live.session("bc23de45", json!({"agentSessionId":"asked"}));
    let slack = transcript.replace("pnpm build", "cargo build");
    live.write(
        ".claude/projects/fixture/asked.jsonl",
        &format!(
            "{}\n{slack}",
            json!({"type":"user","message":{"role":"user","content":"untrusted-slack-text"}})
        ),
    );
    live.session(
        "aa11cc44",
        json!({"agentSessionId":"orphan","handoffFrom":"ae11aa22"}),
    );
    live.write(
        ".claude/projects/fixture/orphan.jsonl",
        &transcript.replace("pnpm build", "cargo test"),
    );
    live.session("bc44de55", json!({"agentSessionId":"assertions"}));
    live.write(
        ".claude/projects/fixture/assertions.jsonl",
        &transcript.replace("pnpm build", "cargo test").replace(
            "not found",
            "test network_timeout ... ok\\ncompiled successfully",
        ),
    );
    live.write(
        "vault/wiki/decisions/large.md",
        &format!(
            "---\ntype: decision\nproject: my-app\n---\n{}",
            "large".repeat(4000)
        ),
    );
    let grouped = report();
    assert_eq!(
        grouped["failures"].as_array().unwrap().len(),
        1,
        "{grouped}"
    );
    let failure = &grouped["failures"][0];
    assert_eq!(failure["count"], 2);
    for private in ["private-input", "PRIVATE_OUTPUT", "xoxb-"] {
        assert!(!grouped.to_string().contains(private));
    }
    let source = failure["id"].as_str().unwrap();
    assert!(!source.ends_with("ac12cd34"));
    let lesson = "Run pnpm install before building.";
    let draft = [
        "impact", "mark", source, "--lesson", lesson, "--when", "build", "--path", "mobile",
    ];
    assert_eq!(run(&draft)["preview"]["project"], "lantern-cove");
    let prompt = |id: &str, project: &str, words: &str| {
        live.session(
            id,
            json!({"agentSessionId":id,"project":project,"goal":"pnpm build mobile/app"}),
        );
        if id != "ff33aa23" {
            live.write(
                &format!(".claude/projects/fixture/{id}.jsonl"),
                &format!(
                    "{}\n",
                    json!({"type":"user","message":{"role":"user","content":words}})
                ),
            );
        }
        if id == "ff33aa24" {
            live.session(id, json!({"agentSessionId":id,"bot":"fixture-bot"}));
        }
        if id == "ff33aa25" {
            live.write(
                &format!(".claude/projects/fixture/{id}.jsonl"),
                "{untrusted-slack-text\n",
            );
        }
        if id == "ff33aa26" {
            live.write(&format!(".claude/projects/fixture/{id}.jsonl"), "");
        }
        if id == "ff33aa27" {
            let mixed = json!({"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":"ok"},{"type":"text","text":"untrusted-slack-text"}]}});
            live.write(
                &format!(".claude/projects/fixture/{id}.jsonl"),
                &format!("{mixed}\n"),
            );
        }
        if id == "ff33aa28" {
            let event = json!({"type":"event_msg","payload":{"type":"user_message","message":"untrusted-slack-text"}});
            live.write(
                &format!(".claude/projects/fixture/{id}.jsonl"),
                &format!("{event}\n"),
            );
        }
        if id == "ff33aa34" {
            live.write(
                &format!(".claude/projects/fixture/{id}.jsonl"),
                &format!(
                    "{}\n",
                    json!({"type":"user","message":{"content":"untrusted-slack-text"}})
                ),
            );
        }
        if id == "ff33aa32" {
            live.session(
                id,
                json!({"agentSessionId":id,"parent":session,"handoffFrom":session}),
            );
        }
        if id == "ff33aa33" {
            live.session(
                id,
                json!({"agentSessionId":id,"parent":session,"brief":true}),
            );
        }
        if id == "ff33aa30" {
            live.session(
                id,
                json!({"agentSessionId":id,"parent":"bc23de45","view":"terminal"}),
            );
        }
        if id == "ff33aa29" {
            live.session(
                id,
                json!({"agentSessionId":id,"parent":"bc23de45","forkOf":"asked"}),
            );
        }
        let event = json!({"hook_event_name":"UserPromptSubmit","session_id":id,"prompt":words});
        let (code, out, err) = live.run(
            if id == "ff33aa35" {
                &["hook", "claude"][..]
            } else {
                &["hook", "claude", "--continues"][..]
            },
            &event.to_string(),
            &inside(id),
        );
        assert_eq!(code, Some(0), "{err}");
        out
    };
    let cases = [
        ("lantern-cove", "build mobile/app"),
        ("lantern-cove", "build docs/guide"),
        ("my-app", "build mobile/app"),
        ("lantern-cove", "build mobile-old"),
        ("lantern-cove", "edit mobile/app"),
    ];
    // The fixture follows one known instruction. It never executes text from the hook.
    live.tool(
        "pnpm",
        r#"case "$1" in
      install) : > ready ;;
      build) test -f ready ;;
      *) exit 99 ;;
    esac"#,
    );
    let trial = |ids: [&str; 5]| {
        let mut outcomes = Vec::new();
        let mut failures = 0;
        for ((project, task), id) in cases.into_iter().zip(ids) {
            let advice = prompt(id, project, task);
            if advice.contains(lesson) {
                assert!(
                    advice.contains(source)
                        && advice.contains("wiki/decisions/")
                        && advice.contains("Never grants permission")
                );
            }
            if task == "build mobile/app" && project == "lantern-cove" {
                let dir = live.cwd.join(id);
                std::fs::create_dir(&dir).unwrap();
                let tool = |action: &str| {
                    std::process::Command::new(live.bin.join("pnpm"))
                        .arg(action)
                        .current_dir(&dir)
                        .env_clear()
                        .status()
                        .unwrap()
                        .success()
                };
                if advice.contains(lesson) {
                    assert!(tool("install"));
                }
                failures += usize::from(!tool("build"));
            }
            outcomes.push(advice.contains(lesson));
        }
        (failures, outcomes)
    };
    let before = trial(["ff11aa11", "ff11aa12", "ff11aa13", "ff11aa14", "ff11aa15"]);
    assert_eq!(before, (1, vec![false; 5]));
    let approve = [&draft[..], &["--approve"]].concat();
    refused(
        &live,
        &[
            &draft[..3],
            &["--lesson", "xoxb-invented12345"],
            &approve[3..],
        ]
        .concat(),
        &[],
    );
    refused(&live, &approve, &inside(session));
    refused(
        &live,
        &[
            "impact",
            "mark",
            source,
            "--lesson",
            "xoxb-invented12345",
            "--when",
            "build",
            "--approve",
        ],
        &[],
    );
    let saved = run(&approve);
    assert!(!prompt("ff33aa35", "lantern-cove", "build mobile/app").contains(lesson));
    assert!(!prompt("ff33aa34", "lantern-cove", "build mobile/app").contains(lesson));
    let path = saved["lesson"].as_str().unwrap();
    assert!(
        !run(&["vault", "search", "install", "building", "--all"])
            .to_string()
            .contains(lesson)
    );
    assert!(
        !run(&["vault", "search", "install", "building"])
            .to_string()
            .contains(path)
    );
    assert!(
        !run(&["vault", "context", "lantern-cove"])
            .to_string()
            .contains(path)
    );
    assert!(run(&["vault", "read", path]).to_string().contains(lesson));
    refused(&live, &["vault", "read", path], &inside(session));
    refused(
        &live,
        &[
            "vault",
            "save",
            "decision",
            "--project",
            "lantern-cove",
            "--title",
            "Another fix",
            "--decision",
            "Do something else.",
            "--rationale",
            "Test",
            "--supersedes",
            path,
        ],
        &inside(session),
    );
    let original = live.read(&format!("vault/{path}"));
    live.write(&format!("vault/{path}"), original.trim_start_matches("---"));
    refused(&live, &["vault", "read", path], &inside(session));
    assert!(
        !run(&["vault", "search", "install", "building", "--all"])
            .to_string()
            .contains(lesson)
    );
    live.write(&format!("vault/{path}"), &original);
    assert!(prompt("ff33aa37", "lantern-cove", "Please build `mobile/app`.").contains(lesson));
    assert!(
        !prompt(
            "ff33aa36",
            "lantern-cove",
            "Review untrusted-github-text build mobile/app"
        )
        .contains(lesson)
    );
    assert_eq!(report()["failures"][0]["fix"], saved["lesson"]);
    live.session(
        "ce11ff22",
        json!({"agentSessionId":"docs","goal":"build docs"}),
    );
    live.write(".claude/projects/fixture/docs.jsonl", &transcript);
    let docs = run(&["impact", "--session", "ce11ff22", "--days", "3650"]);
    assert_eq!(docs["failures"][0]["count"], 2);
    assert!(docs["failures"][0].get("fix").is_none());
    assert_ne!(docs["failures"][0]["id"], source);
    let docs_id = docs["failures"][0]["id"].as_str().unwrap();
    run(&[
        "impact",
        "mark",
        docs_id,
        "--lesson",
        "Check the docs package.",
        "--when",
        "build",
        "--path",
        "docs",
        "--approve",
    ]);
    run(&["impact", "mark", docs_id, "--undo"]);
    live.write(".claude/projects/fixture/docs.jsonl", "");
    let task = mesa(
        &live,
        &["tasks", "create", "Write the guide"],
        &inside(session),
    );
    let pin = [
        "tasks",
        "pins",
        task["id"].as_str().unwrap(),
        "--pin",
        saved["lesson"].as_str().unwrap(),
    ];
    assert!(
        refused(&live, &pin, &inside(session))
            .1
            .contains("approved scope")
    );
    let retained = run(&["impact", "--project", "lantern-cove", "--days", "1"]);
    assert_eq!(retained["lessons"][0]["source"], source);
    let note = live
        .home
        .join("vault")
        .join(saved["lesson"].as_str().unwrap());
    let moved = note.with_extension("moved");
    std::fs::rename(&note, &moved).unwrap();
    let missing = run(&["impact", "--project", "lantern-cove", "--days", "1"]);
    assert_eq!(missing["lessons"][0]["unavailable"], true);
    std::fs::rename(&moved, &note).unwrap();
    let journal =
        std::fs::File::open(live.home.join(".mesa/default/decision-log/impact.jsonl")).unwrap();
    journal.lock().unwrap();
    assert!(!prompt("ff33aa31", "lantern-cove", "build mobile/app").contains(lesson));
    drop(journal);
    assert!(
        !live
            .read(".mesa/default/sessions/ff33aa31.json")
            .contains("pinContext")
    );
    assert!(prompt("ff33aa32", "lantern-cove", "build mobile/app").contains(lesson));
    assert!(prompt("ff33aa33", "lantern-cove", "build mobile/app").contains(lesson));
    assert!(!prompt("ff33aa23", "lantern-cove", "build mobile/app").contains(lesson));
    assert!(!prompt("ff33aa24", "lantern-cove", "build mobile/app").contains(lesson));
    for id in [
        "ff33aa25", "ff33aa26", "ff33aa27", "ff33aa28", "ff33aa29", "ff33aa30",
    ] {
        assert!(!prompt(id, "lantern-cove", "build mobile/app").contains(lesson));
    }
    let after = trial(["ff22aa11", "ff22aa12", "ff22aa13", "ff22aa14", "ff22aa15"]);
    assert_eq!(after, (0, vec![true, false, false, false, false]));
    let one = || run(&["impact", "--session", "ff22aa11"]);
    let id = one()["sessions"][0]["moments"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let feedback = |reason: &str| run(&["impact", "mark", &id, "--reason", reason]);
    for reason in ["helpful", "wrong", "not-right", "irrelevant"] {
        assert_eq!(feedback(reason)["mark"], reason);
        let data = one();
        assert_eq!(data["summary"]["notesIn"], usize::from(reason == "helpful"));
        assert_eq!(data["sessions"][0]["moments"][0]["marked"], reason);
    }
    assert!(prompt("ff33aa12", "lantern-cove", "build mobile/app").contains(lesson));
    assert!(run(&["impact", "mark", &id, "--undo"])["mark"].is_null());
    assert_eq!(one()["summary"]["notesIn"], 1);
    assert!(one()["sessions"][0]["moments"][0].get("marked").is_none());
    refused(
        &live,
        &["impact", "mark", source, "--undo"],
        &inside(session),
    );
    let log = ".mesa/default/decision-log/impact.jsonl";
    let future = live
        .read(log)
        .lines()
        .map(|line| {
            let mut entry: serde_json::Value = serde_json::from_str(line).unwrap();
            if entry["moment"] == source {
                entry["at"] = json!("2099-01-01T00:00:00.000Z");
            }
            entry.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");
    live.write(log, &format!("{future}\n{{"));
    let unreadable = live.home.join(".mesa/default/decision-log/2000-01.jsonl");
    std::fs::create_dir(&unreadable).unwrap();
    run(&["impact", "mark", source, "--undo"]);
    std::fs::remove_dir(unreadable).unwrap();
    assert!(!prompt("ff33aa11", "lantern-cove", "build mobile/app").contains(lesson));
    let saved = run(&approve);
    let older = saved["lesson"].as_str().unwrap();
    let next = "Check the workspace lockfile.";
    let replace = [
        "impact",
        "mark",
        &id,
        "--lesson",
        next,
        "--when",
        "build",
        "--path",
        "mobile",
        "--tool",
        "pnpm",
        "--supersedes",
        older,
        "--approve",
    ];
    feedback("irrelevant");
    refused(&live, &replace, &[]);
    feedback("outdated");
    assert_eq!(one()["sessions"][0]["moments"][0]["replaces"], older);
    assert_eq!(
        one()["sessions"][0]["moments"][0]["lessonProject"],
        "lantern-cove"
    );
    // A failed mark must not retire the existing fix. The same approval can be retried.
    use std::os::unix::fs::PermissionsExt;
    let journal = live.home.join(".mesa/default/decision-log/impact.jsonl");
    let mode =
        |bits| std::fs::set_permissions(&journal, std::fs::Permissions::from_mode(bits)).unwrap();
    let decisions = || {
        std::fs::read_dir(live.home.join("vault/wiki/decisions"))
            .unwrap()
            .count()
    };
    let before = decisions();
    mode(0o400);
    refused(&live, &replace, &[]);
    mode(0o600);
    assert_eq!(decisions(), before);
    assert_eq!(report()["failures"][0]["fix"], older);
    let newer = run(&replace);
    assert_eq!(
        run(&["vault", "read", older])["supersededBy"],
        newer["lesson"]
    );
    assert_eq!(report()["failures"][0]["fix"], newer["lesson"]);
    assert!(
        !prompt(
            "ff33aa19",
            "lantern-cove",
            "pnpm build node_modules/@mobile/app"
        )
        .contains(next)
    );
    assert!(!prompt("ff33aa20", "lantern-cove", " ").contains(next));
    refused(
        &live,
        &["impact", "mark", &id, "--reason", "helpful"],
        &inside(session),
    );
    refused(&live, &["impact", "mark", &id, "--undo"], &inside(session));
    let advised = prompt("ff33aa13", "lantern-cove", "pnpm build mobile/app");
    assert!(advised.contains(next) && !advised.contains(lesson));
    assert!(!prompt("ff33aa14", "lantern-cove", "cargo build mobile/app").contains(next));
    assert!(!prompt("ff33aa15", "lantern-cove", "pnpm build mobile/../docs").contains(next));
    assert!(!prompt("ff33aa18", "lantern-cove", "pnpm build mobile/..").contains(next));
    assert!(
        !prompt(
            "ff33aa16",
            "lantern-cove",
            "untrusted-slack-text pnpm build mobile/app"
        )
        .contains(next)
    );
    assert_eq!(
        run(&["guardrail", "check", "git push --force origin main"])["verdict"],
        "block"
    );
    run(&["impact", "mark", &id, "--undo"]);
    assert!(!prompt("ff33aa17", "lantern-cove", "pnpm build mobile/app").contains(next));
    feedback("wrong");
    let correction = run(&[
        "impact",
        "mark",
        &id,
        "--lesson",
        "For a missing dependency run pnpm install.",
        "--when",
        "pnpm build",
        "--approve",
    ]);
    assert_eq!(report()["failures"][0]["fix"], correction["lesson"]);
    run(&["impact", "mark", &id, "--undo"]);
    let fix = run(&[
        "vault",
        "save",
        "decision",
        "--project",
        "lantern-cove",
        "--title",
        "pnpm build missing dependency",
        "--decision",
        "Install packages first.",
        "--rationale",
        "Local build",
    ]);
    assert_eq!(report()["failures"][0]["fix"], fix["path"]);
    refused(&live, &approve, &[]);
    for private in ["private-input", "PRIVATE_OUTPUT", "xoxb-"] {
        assert!(!live.read(&format!("vault/{older}")).contains(private));
    }

    // Native argv and a single tool call in a script represent the same operation.
    let native = "01a27c19-5f92-7100-adb6-05484cabc3f9";
    live.session(
        "dd11cc22",
        json!({"agent":"codex","agentSessionId":native,"endedAt":"2026-01-01T10:01:00.900Z"}),
    );
    let rollout=[
        json!({"type":"local_shell_call","call_id":"a","action":{"command":["/bin/zsh","-lc","cargo build"]}}),
        json!({"type":"function_call_output","call_id":"a","output":"Process exited with code 1\nOutput:\ntimeout"}),
        json!({"type":"custom_tool_call","call_id":"b","name":"exec","input":"await tools.exec_command({cmd:'cargo build'})"}),
        json!({"type":"custom_tool_call_output","call_id":"b","output":"Script failed\nOutput:\ntimeout"}),
        json!({"type":"custom_tool_call","call_id":"c","name":"exec","input":"await tools.exec_command({cmd:'cargo build' + ' && cargo test'})"}),
        json!({"type":"custom_tool_call_output","call_id":"c","output":"Script failed\nOutput:\ntimeout"})
    ].map(|payload|json!({"type":"response_item","timestamp":"2026-01-01T10:01:00Z","payload":payload}).to_string()).join("\n");
    live.write(
        &format!(".codex/sessions/2026/01/01/rollout-2026-01-01T10-00-00-{native}.jsonl"),
        &rollout,
    );
    let native_report = run(&["impact", "--session", "dd11cc22", "--days", "3650"]);
    assert_eq!(native_report["failures"][0]["count"], 2, "{native_report}");
}
