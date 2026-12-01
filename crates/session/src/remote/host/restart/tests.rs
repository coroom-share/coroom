use std::time::{Duration, Instant};

use super::{EncoderTrouble, RESTART_WINDOW, RESTARTS_BEFORE_GIVING_UP};

#[test]
fn the_encoder_is_restarted_a_few_times_then_given_up() {
    let mut trouble = EncoderTrouble::default();
    let start = Instant::now();
    for n in 0..RESTARTS_BEFORE_GIVING_UP {
        let at = start + Duration::from_secs(n as u64);
        assert!(!trouble.fail(at), "restart {n}");
    }
    assert!(
        trouble.fail(start + Duration::from_secs(10)),
        "one too many"
    );
    assert!(
        trouble.recover(),
        "another encoder opened: the failure is over"
    );
    assert!(!trouble.recover(), "and only once");
    assert!(
        !trouble.fail(start + Duration::from_secs(11)),
        "counting starts over"
    );
}

#[test]
fn old_failures_do_not_count() {
    let mut trouble = EncoderTrouble::default();
    let start = Instant::now();
    for n in 0..RESTARTS_BEFORE_GIVING_UP {
        assert!(!trouble.fail(start + RESTART_WINDOW * n as u32));
    }
    assert!(!trouble.fail(start + RESTART_WINDOW * RESTARTS_BEFORE_GIVING_UP as u32));
    assert!(
        !trouble.recover(),
        "a restart that works is not a recovery from failure"
    );
}

#[test]
fn giving_up_without_an_encoder_waits_for_a_new_choice() {
    let mut trouble = EncoderTrouble::default();
    trouble.give_up();
    assert!(trouble.recover());
}
