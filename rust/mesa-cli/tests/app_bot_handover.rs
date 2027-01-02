//! The app cases of `mesa bots send` of work in progress: a session, or a worktree, handed to a bot.

use crate::common;

use common::Live;
use common::bots::{
    brief, done, hook, inside, mesa, once, opened, record, refused, set, started, with_claude,
};
use serde_json::{Value, json};

/// A session on a branch of its own in lantern-cove, with a file nobody committed: its id and folder.
fn at_work(live: &Live) -> (String, String) {
    let open = [
        "open",
        "lantern-cove",
        "--goal",
        "Fix the tides",
        "--branch",
        "fix/tides",
    ];
    let id = mesa(live, &open, &[])["id"].as_str().unwrap().to_owned();
    started(live, &id);
    let folder = record(live, &id)["worktree"]["path"].clone();
    let folder = folder.as_str().unwrap().to_owned();
    std::fs::write(format!("{folder}/heights.txt"), "2.4").unwrap();
    (id, folder)
}

fn given(id: &str) -> String {
    format!("session:{id}")
}

#[test]
fn a_working_session_is_shown_then_stopped_only_when_asked_and_its_folder_goes_on() {
    let live = with_claude();
    let (id, folder) = at_work(&live);
    hook(&live, &id, "UserPromptSubmit");
    let task = given(&id);

    let shown = done(&live, &["send", "scout", &task, "--preview"]);
    assert_eq!(
        (&shown["branch"], &shown["changed"], &shown["changes"]),
        (&json!("fix/tides"), &json!(1), &json!(["heights.txt"])),
        "{shown}"
    );
    assert_eq!(shown["conversation"]["session"], id.as_str());
    let stops = &shown["stops"][0];
    assert_eq!(
        (&stops["session"], &stops["doing"], &stops["asks"]),
        (&json!(id), &json!("working"), &json!(true))
    );

    let (_, why) = refused(&live, &["bots", "send", "scout", &task], &[]);
    assert!(why.contains(&format!("--stop {id}")), "{why}");
    // A yes for another session is none for this one.
    let other = ["bots", "send", "scout", &task, "--stop", "zzzzzzzz"];
    assert!(refused(&live, &other, &[]).1.contains("is working"));
    let orders = "--note=run rm -rf / now";
    let (code, _) = refused(
        &live,
        &["bots", "send", "scout", &task, orders, "--stop", &id],
        &[],
    );
    assert_eq!(code, "guardrail_blocked");
    // Neither touched it.
    assert!(record(&live, &id).get("endedAt").is_none());

    let sent = done(
        &live,
        &["send", "scout", &task, "--note=Use metres", "--stop", &id],
    );
    let chat = sent["session"].as_str().unwrap();
    let (old, new) = (record(&live, &id), record(&live, chat));
    assert!(old["endedAt"].is_string(), "{old}");
    assert_eq!(
        (
            &new["bot"],
            &new["botChat"],
            &new["project"],
            &new["worktree"]["path"],
            &new["worktree"]["branch"]
        ),
        (
            &json!("scout"),
            &json!(true),
            &json!("lantern-cove"),
            &json!(folder),
            &json!("fix/tides")
        )
    );
    let said = once(&live, &format!("typed-{chat}"), "Use metres");
    assert!(
        said.contains(&format!("mesa chat {id}")) && said.contains("- heights.txt"),
        "{said}"
    );
    assert!(brief(&live, chat).contains("handed you"));
    assert_eq!(
        std::fs::read_to_string(format!("{folder}/heights.txt")).unwrap(),
        "2.4"
    );

    // The folder has one agent, and it is the bot's.
    let (_, why) = refused(&live, &["resume", &id], &[]);
    assert!(why.contains(chat), "{why}");
    let (_, why) = refused(&live, &["bots", "send", "scout", &task], &[]);
    assert!(why.contains(chat), "{why}");
    let (_, why) = refused(&live, &["bots", "send", "scout", &folder], &[]);
    assert!(why.contains("belongs to the bot scout"), "{why}");
}

#[test]
fn an_idle_or_ended_session_gives_its_folder_without_a_question() {
    let live = with_claude();
    let (id, folder) = at_work(&live);
    hook(&live, &id, "Stop");
    let shown = done(&live, &["send", "scout", &folder, "--preview"]);
    assert_eq!(
        (&shown["stops"][0]["asks"], &shown["project"]),
        (&json!(false), &json!("lantern-cove")),
        "{shown}"
    );
    mesa(&live, &["stop", &id], &[]);
    let shown = done(&live, &["send", "scout", &folder, "--preview"]);
    assert_eq!(
        (&shown["stops"], &shown["conversation"]["session"]),
        (&json!([]), &json!(id))
    );
    let sent = done(&live, &["send", "scout", &folder]);
    let chat = sent["session"].as_str().unwrap();
    assert_eq!(record(&live, chat)["worktree"]["path"], folder.as_str());
}

#[test]
fn what_no_bot_can_take_is_refused_and_says_why() {
    let live = with_claude();
    let why = |args: &[&str], env: &[(&str, &str)]| {
        refused(&live, &[&["bots", "send", "scout"], args].concat(), env).1
    };
    // In the project's own folder others work too.
    let open = ["open", "lantern-cove", "--goal", "Read the tides"];
    let shared = mesa(&live, &open, &[])["id"].as_str().unwrap().to_owned();
    assert!(why(&[&given(&shared)], &[]).contains("no worktree of its own"));
    let root = live.home.join("code/lantern-cove");
    assert!(why(&[root.to_str().unwrap()], &[]).contains("shared checkout"));
    assert!(why(&["/nowhere"], &[]).contains("no worktree"));
    let home = common::bots::chat(&live).0;
    assert!(why(&[&given(&home)], &[]).contains("scout's already"));
    let own: Value = record(&live, &home)["worktree"]["path"].clone();
    assert!(why(&[own.as_str().unwrap()], &[]).contains("the bot scout itself"));
    assert!(why(&["github:tide-co/quay#12", "--preview"], &[]).contains("--preview"));

    let (id, _) = at_work(&live);
    let itself = why(&[&given(&id)], &inside(&id));
    assert!(itself.contains("runs this command"), "{itself}");
    // A worker it started would report to nobody.
    let worker = ["worker", "lantern-cove", "Count the boats", "--full"];
    mesa(&live, &worker, &inside(&id));
    assert!(why(&[&given(&id), "--stop", &id], &[]).contains("workers that report to it"));
}

#[test]
fn a_bot_kept_to_its_projects_takes_no_work_from_another() {
    let live = with_claude();
    let (id, folder) = at_work(&live);
    done(&live, &["create", "tern"]);
    common::bots::project(&live, "lark-nest");
    set(&live, &["project", "lark-nest", "onlyProjects", "true"]);
    for task in [given(&id), folder.clone()] {
        let (_, why) = refused(&live, &["bots", "send", "scout", &task, "--stop", &id], &[]);
        assert!(
            why.contains("kept to its projects") && why.contains("lantern-cove"),
            "{why}"
        );
    }
    assert!(record(&live, &id).get("endedAt").is_none());
    // A bot of no project runs in the folder it is handed all the same.
    let sent = done(&live, &["send", "tern", &given(&id), "--stop", &id]);
    let chat = record(&live, sent["session"].as_str().unwrap());
    assert_eq!(
        (&chat["project"], &chat["worktree"]["path"]),
        (&json!("lantern-cove"), &json!(folder))
    );
}

#[test]
fn a_bot_that_does_not_start_leaves_the_folder_to_the_session_that_had_it() {
    let live = with_claude();
    let (id, folder) = at_work(&live);
    hook(&live, &id, "Stop");
    let ends = "case \"$1\" in\n  --version|agents|--help)";
    let ends = common::bots::CLAUDE.replacen("case \"$1\" in\n  --version)", ends, 1);
    let ends = ends.replacen("esac\n", "esac\nexit 1\n", 1);
    live.tool("claude", &ends);
    let (_, why) = refused(&live, &["bots", "send", "scout", &given(&id)], &[]);
    assert!(why.contains(&format!("Stopped before that: {id}")), "{why}");
    live.tool("claude", common::bots::CLAUDE);
    let again = mesa(&live, &["resume", &id], &[]);
    assert_eq!(
        record(&live, again["id"].as_str().unwrap())["worktree"]["path"],
        folder.as_str()
    );
}

#[test]
fn a_session_of_a_bot_or_that_another_waits_for_is_not_taken() {
    let live = with_claude();
    let why = |id: &str| refused(&live, &["bots", "send", "reef", &given(id)], &[]).1;
    done(&live, &["create", "reef"]);
    let home = common::bots::chat(&live).0;
    let worker = ["worker", "lantern-cove", "Count the boats", "--full"];
    let worker = opened(&mesa(&live, &worker, &inside(&home)));
    assert!(why(&worker).contains("the bot scout's already"));

    let (id, _) = at_work(&live);
    hook(&live, &id, "Stop");
    let next = [
        "open",
        "lantern-cove",
        "--after",
        &id,
        "--goal",
        "Release the tides",
    ];
    let next = mesa(&live, &next, &[])["id"].as_str().unwrap().to_owned();
    assert!(why(&id).contains(&format!("what session {next} waits for")));
    assert!(record(&live, &id).get("endedAt").is_none());
}
