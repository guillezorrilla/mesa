use super::*;

#[test]
fn phone_board_change_wakes_watcher() {
    let live = Live::default();
    let worker = |state: &str| json!({"id": "tide1234", "parent": "crew1234", "state": state});
    live.watch_until.store(i64::MAX, SeqCst);
    *live.listed.lock().unwrap() = Some(vec![worker("working")]);

    let seen = live.heard();
    assert!(live.update(|| Ok(vec![worker("working")])).is_none());

    // The hook lands just after the read, followed by more writes in the same burst.
    let mut woke = false;
    let mut waited = 0;
    live.wait_for_board(
        seen,
        |_| {
            assert!(!woke, "a watching phone waited for another poll");
            live.row_changed(|| woke = true);
            Duration::from_millis(1)
        },
        |ms| {
            waited += ms;
            live.row_changed(|| {});
            live.row_changed(|| {});
        },
    );
    assert!(woke);
    assert_eq!(waited, 200);
    let seen = live.heard();
    let waiting = worker("waiting-question");
    let update = live.update(|| Ok(vec![waiting.clone()])).unwrap();
    assert_eq!(
        update,
        json!({"kind": "update", "rows": [waiting], "gone": [], "order": ["tide1234"]})
    );

    // The burst left no extra read pending. A missed event still gets a fallback look.
    let mut idle = Duration::ZERO;
    live.wait_for_board(
        seen,
        |tick| {
            idle += tick;
            idle
        },
        |_| panic!("no burst to debounce"),
    );
    assert_eq!(idle, Duration::from_secs(15));
    let update = live.update(|| Ok(vec![worker("idle")])).unwrap();
    assert_eq!(update["rows"], json!([worker("idle")]));
    assert!(live.update(|| Ok(vec![worker("idle")])).is_none());

    live.watch_until.store(0, SeqCst);
    live.row_changed(|| panic!("expired watch woke the listener"));
    assert!(
        live.update(|| panic!("expired watch read the board"))
            .is_none()
    );
}
