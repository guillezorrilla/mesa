//! Run the real in-process commands against invented files, supplying only the board row.
use super::*;
use crate::cli::dispatch::{Step, step};
use crate::phone::answer::detail::{session_for_row, tests::JOURNAL};
use crate::shared::formats::js_json::compact;
use std::fs;
use std::io::Write;
use std::path::Path;

const ID: &str = "abcd1234";

// Commands resolve their files under HOME. Isolate it without changing other tests' environment.
fn fixture(structured: bool, test: impl FnOnce(&Path, &Watches)) {
    let name = std::thread::current().name().unwrap().to_owned();
    if std::env::var("MESA_WATCH_TEST").as_deref() != Ok(&name) {
        let home =
            std::env::temp_dir().join(format!("mesa-watch-{}-{structured}", std::process::id()));
        fs::create_dir(&home).unwrap();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name, "--nocapture"])
            .env_clear()
            .env("HOME", &home)
            .env("MESA_WATCH_TEST", &name)
            .status()
            .unwrap();
        fs::remove_dir_all(home).unwrap();
        assert!(result.success());
        return;
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let sessions = home.join(".mesa/default/sessions");
    fs::create_dir_all(sessions.join("journals")).unwrap();
    let row = json!({"id":ID,"kind":"interactive","project":"__mesa_general__","cwd":"/w",
        "agent":"claude","agentSessionId":"boats","view":if structured {"structured"} else {"terminal"},
        "tmux":{"socket":"s","session":"m","window":"w"},"startedAt":"2026-12-01T10:00:00.000Z",
        "lastState":{"state":"idle","confidence":1,"at":"2026-12-01T10:00:00.000Z","source":"hook"},"events":[]});
    fs::write(sessions.join(format!("{ID}.json")), row.to_string()).unwrap();
    let file = if structured {
        sessions.join(format!("journals/{ID}.jsonl"))
    } else {
        home.join(".claude/projects/boat/boats.jsonl")
    };
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let Step::Run(call) = step(&["phone".into(), "serve".into()]) else {
        panic!()
    };
    let read = move |id: &str, replies, _| {
        let detail = session_for_row(&call, &row, id, replies).unwrap();
        Some(json!({"id":id,"detail":detail}))
    };
    let watches = Watches::new(Deps {
        read: Box::new(read.clone()),
        log: Box::new(|_| None),
        transcript: Box::new(|_| None),
        send: Box::new(move |push| {
            assert_eq!(compact(&push), compact(&read(ID, Some(5), false).unwrap()))
        }),
        now: || 0,
    });
    watches.answer(&json!({"method":"watch","id":ID,"replies":5}));
    test(&file, &watches);
    watches.close();
    assert!(!watches.any());
}

fn append(file: &Path, bytes: &[u8]) {
    fs::OpenOptions::new()
        .append(true)
        .open(file)
        .unwrap()
        .write_all(bytes)
        .unwrap();
}

fn push(watches: &Watches) -> (u64, Value) {
    let serial = watches.with(|map, _| map[ID].serial);
    watches.push(ID, serial);
    let full = (watches.deps().read)(ID, Some(5), false).unwrap();
    watches.with(|map, _| {
        let w = &map[ID];
        assert_eq!(w.sent.0.as_ref().unwrap(), &compact(&full["detail"]));
        (w.cache.bytes_read(), full["detail"].clone())
    })
}

#[test]
fn watched_transcript_slides_and_resets() {
    fixture(false, |file, watches| {
        let reply = |text: &str| {
            format!(
                "{}\n",
                json!({"type":"assistant","message":{"role":"assistant","content":text}})
            )
        };
        let turn = format!(
            "{}\n{}",
            json!({"type":"system","text":"a".repeat(8192)}),
            reply("old")
        );
        fs::write(file, turn.repeat((7 << 20) / turn.len() + 1)).unwrap();
        let (before, _) = push(watches);
        assert_eq!(before, 2 << 20);
        let turn = reply("Light the lamp");
        append(file, turn.as_bytes());
        let (after, detail) = push(watches);
        assert_eq!(after - before, turn.len() as u64 + 16 * 1024);
        assert!(after - before < 100_000);
        eprintln!(
            "{} transcript bytes read after one appended reply",
            after - before
        );
        assert_eq!(
            detail["replies"][0]["segments"][0]["text"],
            "Light the lamp"
        );
        assert_eq!(push(watches).0, after);
        append(file, &vec![b' '; 3 << 20]);
        append(file, format!("\n{}", reply("after burst")).as_bytes());
        let (burst, detail) = push(watches);
        assert_eq!(burst - after, 2 << 20);
        assert_eq!(detail["replies"][0]["segments"][0]["text"], "after burst");

        let next = reply("Café");
        let cut = next.find('é').unwrap() + 1;
        append(file, &next.as_bytes()[..cut]);
        assert_eq!(push(watches).1, detail);
        append(file, &next.as_bytes()[cut..next.len() - 1]);
        let shown = push(watches).1;
        assert_eq!(shown["replies"][0]["segments"][0]["text"], "Café");
        append(file, b"\n");
        assert_eq!(push(watches).1, shown);

        // A truncate and rewrite can keep the inode and final line while replacing earlier text.
        let suffix = reply(&"same".repeat(200));
        fs::write(file, format!("{}{suffix}", reply("old"))).unwrap();
        push(watches);
        fs::write(file, format!("{}{suffix}{}", reply("new"), reply("extra"))).unwrap();
        assert_eq!(push(watches).1["replies"][2]["segments"][0]["text"], "new");

        fs::write(file, reply("new")).unwrap();
        let (at, detail) = push(watches);
        assert_eq!(detail["replies"].as_array().unwrap().len(), 1);
        let replacement = file.with_extension("new");
        fs::write(&replacement, reply("two")).unwrap();
        fs::rename(replacement, file).unwrap();
        let (end, detail) = push(watches);
        assert_eq!(end - at, reply("two").len() as u64);
        assert_eq!(detail["replies"][0]["segments"][0]["text"], "two");
        assert_eq!(push(watches).0, end);
        fs::write(file, reply("a longer replacement")).unwrap();
        let (regrown, detail) = push(watches);
        assert_eq!(
            detail["replies"][0]["segments"][0]["text"],
            "a longer replacement"
        );
        assert_eq!(push(watches).0, regrown);
        watches.answer(&json!({"method":"unwatch","id":ID}));
        watches.answer(&json!({"method":"watch","id":ID,"replies":5}));
        assert_eq!(push(watches).0, reply("a longer replacement").len() as u64);
    });
}

#[test]
fn watched_transcript_keeps_journal_steps_in_place() {
    fixture(true, |file, watches| {
        fs::write(file, "").unwrap();
        let mut total = 0;
        for line in JOURNAL {
            append(file, line.as_bytes());
            let (bytes, detail) = push(watches);
            assert!(bytes - total <= line.len() as u64 + 16 * 1024);
            append(file, b"\n");
            let (bytes, finished) = push(watches);
            assert_eq!(finished, detail);
            total = bytes;
        }
        assert_eq!(push(watches).1["replies"][0]["segments"][0]["text"], "Done");
        watches.with(|map, _| map.get_mut(ID).unwrap().until = -1);
        assert!(!watches.any());
    });
}
