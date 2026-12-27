use super::*;
use std::cell::Cell;

#[test]
fn phone_board_change_wakes_watcher() {
    let live = Live::default();
    let worker = |state: &str| json!({"id": "tide1234", "parent": "crew1234", "state": state});
    let state = Cell::new("working");
    let mut sent = Vec::new();
    let request = json!({"kind": "request", "id": "list", "call": {"method": "sessions"}});
    reply(
        &live,
        &request,
        Ok(json!({"rows": [worker(state.get())]})),
        |message| {
            sent.push(message.clone());
            Ok(())
        },
    );
    assert_eq!(sent[0]["result"]["rows"], json!([worker("working")]));

    let mut seen = 0;
    let elapsed = Cell::new(Duration::ZERO);
    let mut reads = 0;
    live.wait_for_board(
        &mut seen,
        |tick| {
            if elapsed.get().is_zero() {
                // The hook lands just after the list. Only the wake interrupts this wait.
                state.set("waiting-question");
                live.row_changed(|| elapsed.set(Duration::from_millis(1)));
                assert!(!elapsed.get().is_zero());
            } else {
                elapsed.set(elapsed.get() + tick);
            }
            elapsed.get()
        },
        |ms| {
            elapsed.set(elapsed.get() + Duration::from_millis(ms as u64));
            live.row_changed(|| {});
            live.row_changed(|| {});
        },
        || {
            reads += 1;
            Ok(vec![worker(state.get())])
        },
        |message| {
            assert_eq!(elapsed.get(), Duration::from_millis(201));
            sent.push(message.clone());
        },
    );
    assert_eq!(reads, 1);
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[1],
        json!({"kind": "update", "rows": [worker("waiting-question")], "gone": [], "order": ["tide1234"]})
    );
    assert!(
        elapsed.get() >= Duration::from_millis(2500),
        "queue delivery ran early"
    );

    // No event for the first change, then no change at all.
    for _ in 0..2 {
        let mut idle = Duration::ZERO;
        live.wait_for_board(
            &mut seen,
            |tick| {
                idle += tick;
                idle
            },
            |_| panic!("no burst to debounce"),
            || Ok(vec![worker("idle")]),
            |message| sent.push(message.clone()),
        );
        assert_eq!(idle, Duration::from_secs(15));
        assert_eq!(sent.len(), 3);
        assert_eq!(sent[2]["rows"], json!([worker("idle")]));
    }

    live.watch_until.store(0, SeqCst);
    live.row_changed(|| panic!("expired watch woke the listener"));
    let mut idle = Duration::ZERO;
    live.wait_for_board(
        &mut seen,
        |tick| {
            idle += tick;
            idle
        },
        |_| {},
        || panic!("expired watch read the board"),
        |_| panic!("expired watch received an update"),
    );
    assert_eq!(idle, Duration::from_millis(2500));
}

#[test]
fn phone_board_permission_hook_rechecks_placement_once() {
    let live = Live::default();
    let event = |name| json!({"event": name}).as_object().unwrap().clone();
    assert!(live.permission_pending(
        "tide1234",
        vec![event("PermissionRequest"), event("SubagentStop")]
    ));
    assert!(!live.permission_pending("tide1234", vec![event("PermissionRequest"), event("Stop")]));
    live.check_dialog.store(now() + GAP_MS, SeqCst);
    assert!(!live.retry_due());
    live.check_dialog.store(1, SeqCst);
    assert!(live.retry_due());
    assert!(!live.retry_due());
}
