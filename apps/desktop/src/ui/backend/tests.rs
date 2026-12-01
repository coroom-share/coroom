use super::*;

#[test]
fn invitations_reach_the_interface_from_an_open_room() {
    let event = lobby_event(&SessionEvent::Invited {
        from_user: 5,
        from_name: "Bea".to_owned(),
        code: "ABC123".to_owned(),
    });
    assert!(
        matches!(
            &event,
            Some(Event::Invited(Invitation { from_user: 5, from_name, code }))
                if from_name == "Bea" && code == "ABC123"
        ),
        "{event:?}"
    );
}

#[test]
fn leaving_waits_for_sessions_that_are_still_being_released() {
    struct SlowToRelease(Arc<AtomicBool>);
    impl Drop for SlowToRelease {
        fn drop(&mut self) {
            thread::sleep(Duration::from_millis(200));
            self.0.store(true, Ordering::SeqCst);
        }
    }
    let released = Arc::new(AtomicBool::new(false));
    let live = Live::new(SlowToRelease(Arc::clone(&released)));
    let releasing = thread::spawn(move || drop(live));
    assert!(wait_live_released(Duration::from_secs(30)));
    assert!(
        released.load(Ordering::SeqCst),
        "returned before being released"
    );
    releasing.join().expect("thread");

    let held = Live::new(());
    assert!(!wait_live_released(Duration::from_millis(50)));
    drop(held);
}
use coroom_testkit::timing_assert;

fn recorder() -> (Notify, crossbeam_channel::Receiver<Message>) {
    let (tx, rx) = crossbeam_channel::unbounded();
    let notify: Notify = Arc::new(move |message| {
        let _ = tx.send(message);
    });
    (notify, rx)
}

#[test]
fn a_panicking_job_reports_instead_of_vanishing() {
    let (notify, rx) = recorder();
    let on_panic: fn(String) -> Event = |reason| Event::HostEnded(Some(reason));
    spawn_job(notify, "room", on_panic, |_| panic!("broken codec"));
    let message = rx.recv_timeout(Duration::from_secs(10)).expect("notice");
    let Message::Event(Event::HostEnded(Some(reason))) = message else {
        panic!("expected the end of the room: {message:?}");
    };
    assert!(
        !reason.contains("broken codec"),
        "the panic text goes to the log: {reason}"
    );
    assert!(reason.contains("room"), "{reason}");
    assert_eq!(
        reason,
        t!(
            "backend-failure-internal",
            task = "room",
            path = super::log_path()
        )
    );
}

#[test]
fn the_start_timeout_wins_only_when_the_start_is_late() {
    let (notify, rx) = recorder();
    let late = StartGate::new();
    late.watch(Duration::from_millis(50), Arc::clone(&notify), || {
        Event::HostStarted(Err("deadline".into()))
    });
    let message = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("deadline notice");
    assert!(matches!(
        message,
        Message::Event(Event::HostStarted(Err(ref err))) if err == "deadline"
    ));
    assert!(!late.settle(), "a late start is dropped");

    let on_time = StartGate::new();
    on_time.watch(Duration::from_millis(200), notify, || {
        Event::HostStarted(Err("deadline".into()))
    });
    let settled = on_time.settle();
    if timing_assert!(
        settled,
        "the timely start arrived after the 200 ms deadline"
    ) {
        assert!(
            rx.recv_timeout(Duration::from_millis(300)).is_err(),
            "no notice"
        );
    }
}

#[test]
fn an_ended_session_leaves_the_slot_only_if_it_is_still_there() {
    let first = Arc::new(1);
    let second = Arc::new(2);
    let slot = Mutex::new(Some(Arc::clone(&second)));
    assert!(take_if(&slot, |current| Arc::ptr_eq(current, &first)).is_none());
    assert!(lock(&slot).is_some(), "the new one goes on");
    assert!(take_if(&slot, |current| Arc::ptr_eq(current, &second)).is_some());
    assert!(lock(&slot).is_none());
}

#[test]
fn closing_on_exit_is_bounded() {
    let started = Instant::now();
    let result = close_within(Duration::from_millis(50), || {
        thread::sleep(Duration::from_secs(5));
    });
    assert!(result.is_none());
    let elapsed = started.elapsed();
    timing_assert!(
        elapsed < Duration::from_secs(4),
        "closing with a 50 ms deadline took {elapsed:?}"
    );
    assert_eq!(close_within(Duration::from_secs(5), || 7), Some(7));
}

mod runs;
