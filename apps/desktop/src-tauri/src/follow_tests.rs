use super::*;
use std::process::Command;

fn sh(script: &str) -> Result<Command, String> {
    let mut cmd = Command::new("sh");
    cmd.args(["-c", script]);
    Ok(cmd)
}

#[test]
fn a_follow_passes_each_line_and_stops_at_its_end_line() {
    let follow = Follow::default();
    let mut lines = Vec::new();
    keep_following(
        &follow,
        || sh(r#"echo '{"type":"chat"}'; echo; echo '{"type":"end"}'"#),
        |line| lines.push(line),
        |_| panic!("a follow that ended is not started again"),
    );
    assert_eq!(lines, [r#"{"type":"chat"}"#, r#"{"type":"end"}"#]);
}

#[test]
fn a_follow_that_dies_starts_again_with_a_growing_back_off() {
    let follow = Follow::default();
    let runs = AtomicU32::new(0);
    let waits = Mutex::new(Vec::new());
    keep_following(
        &follow,
        || {
            // The third run ends properly.
            let n = runs.fetch_add(1, Ordering::SeqCst);
            sh(if n < 2 {
                "echo '{\"type\":\"chat\"}'"
            } else {
                "echo '{\"type\":\"end\"}'"
            })
        },
        |_| {},
        |wait| waits.lock().unwrap().push(wait),
    );
    assert_eq!(runs.load(Ordering::SeqCst), 3);
    assert_eq!(*waits.lock().unwrap(), [FIRST_BACKOFF, FIRST_BACKOFF * 2]);
}

#[test]
fn a_follow_that_cannot_start_gives_up_after_a_few_tries() {
    let follow = Follow::default();
    let tries = AtomicU32::new(0);
    keep_following(
        &follow,
        || {
            tries.fetch_add(1, Ordering::SeqCst);
            Err("cannot start mesa".to_string())
        },
        |_| {},
        |_| {},
    );
    assert_eq!(tries.load(Ordering::SeqCst), MAX_FAILED_STARTS);
}

#[test]
fn a_line_written_reaches_the_follow_and_its_answer_comes_back() {
    let follow = Arc::new(Follow::default());
    let running = follow.clone();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let thread = std::thread::spawn(move || {
        keep_following(
            &running,
            || sh(r#"read l; echo "$l"; echo '{"type":"end"}'"#),
            move |line| {
                let _ = tx.send(line);
            },
            |_| {},
        );
    });
    assert!(Follow::default().write("nobody").is_err(), "no process yet");
    while follow.write(r#"{"type":"run"}"#).is_err() {
        std::thread::sleep(Duration::from_millis(10));
    }
    thread.join().unwrap();
    assert_eq!(rx.recv().unwrap(), r#"{"type":"run"}"#);
}

#[test]
fn closing_a_follow_kills_its_process_and_starts_no_other() {
    let follow = Arc::new(Follow::default());
    let running = follow.clone();
    let started = Instant::now();
    let thread = std::thread::spawn(move || {
        keep_following(
            &running,
            || sh("echo '{\"type\":\"chat\"}'; sleep 30"),
            |_| {},
            |_| {},
        );
    });
    while follow.running.lock().unwrap().is_none() {
        std::thread::sleep(Duration::from_millis(10));
    }
    follow.close();
    thread.join().unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the sleep was killed"
    );
}

#[test]
#[ignore = "live: MESA_FOLLOW_SESSION names a running Structured session of MESA_PROFILE"]
fn twenty_chats_opened_and_closed_leave_no_follow_running() {
    let session = std::env::var("MESA_FOLLOW_SESSION").expect("MESA_FOLLOW_SESSION");
    for _ in 0..20 {
        let follow = Arc::new(Follow::default());
        let running = follow.clone();
        let id = session.clone();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let thread = std::thread::spawn(move || {
            keep_following(
                &running,
                || {
                    let mut cmd = bridge::mesa_command(None)?;
                    cmd.args(["chat", "--follow", "--", &id]);
                    Ok(cmd)
                },
                move |line| {
                    let _ = tx.send(line);
                },
                std::thread::sleep,
            );
        });
        let first = rx
            .recv_timeout(Duration::from_secs(20))
            .expect("the chat line");
        assert!(first.contains(r#""type":"chat""#), "first line: {first}");
        follow.close();
        thread.join().unwrap();
    }
    std::thread::sleep(Duration::from_millis(500));
    let left = Command::new("pgrep")
        .args(["-f", &format!("chat --follow -- {session}")])
        .output()
        .expect("pgrep");
    assert!(
        left.stdout.is_empty(),
        "left running: {}",
        String::from_utf8_lossy(&left.stdout)
    );
}
