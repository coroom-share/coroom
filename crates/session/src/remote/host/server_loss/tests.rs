use std::time::{Duration, Instant};

use super::{GIVE_UP_AFTER, RETRY_MAX, ServerLoss};

#[test]
fn retries_back_off_and_the_server_is_unreachable_once_after_a_minute() {
    let start = Instant::now();
    let mut loss = ServerLoss::new(start);
    assert!(loss.due(start), "the first try is at once");
    let mut now = start;
    let mut waits = Vec::new();
    while now.saturating_duration_since(start) < GIVE_UP_AFTER - Duration::from_secs(1) {
        assert!(!loss.failed(now), "still only lost at {:?}", now - start);
        waits.push(loss.next_try - now);
        now = loss.next_try;
    }
    assert!(waits.windows(2).all(|pair| pair[0] <= pair[1]), "{waits:?}");
    assert!(waits.iter().all(|wait| *wait <= RETRY_MAX), "{waits:?}");
    assert!(
        loss.failed(start + GIVE_UP_AFTER),
        "a minute without the server"
    );
    assert!(!loss.failed(start + GIVE_UP_AFTER * 2), "said once");
}
