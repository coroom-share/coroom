use std::time::{Duration, Instant};

use super::super::{CHAT_IMAGE_RATE, CHAT_IMAGE_RATE_BYTES, CHAT_IMAGE_RATE_WINDOW, ImageRate};
use super::id;

#[test]
fn eight_images_a_minute_and_then_a_wait_that_is_said() {
    let mut rate = ImageRate::default();
    let start = Instant::now();
    for n in 0..CHAT_IMAGE_RATE {
        let at = start + Duration::from_secs(n as u64);
        assert!(rate.try_record(at, 1000).is_ok(), "image {n}");
    }
    let now = start + Duration::from_secs(10);
    assert_eq!(
        rate.try_record(now, 1000),
        Err(CHAT_IMAGE_RATE_WINDOW - Duration::from_secs(10))
    );
    let later = start + CHAT_IMAGE_RATE_WINDOW;
    assert!(rate.try_record(later, 1000).is_ok());
    assert_eq!(
        rate.check(later, 1000),
        Err(Duration::from_secs(1)),
        "the second one of the burst frees the next place"
    );
}

#[test]
fn the_bytes_of_a_minute_count_too() {
    let mut rate = ImageRate::default();
    let start = Instant::now();
    let large = CHAT_IMAGE_RATE_BYTES / 4;
    for n in 0..4 {
        let at = start + Duration::from_secs(n * 5);
        assert!(rate.try_record(at, large).is_ok(), "image {n}");
    }
    let now = start + Duration::from_secs(20);
    assert_eq!(
        rate.check(now, 1),
        Err(CHAT_IMAGE_RATE_WINDOW - Duration::from_secs(20))
    );
    assert_eq!(
        rate.check(now, large + 1),
        Err(CHAT_IMAGE_RATE_WINDOW - Duration::from_secs(15)),
        "a larger one waits for two to leave the window"
    );
    assert!(rate.check(start + CHAT_IMAGE_RATE_WINDOW, large).is_ok());
}

#[test]
fn checking_does_not_spend_the_allowance() {
    let mut rate = ImageRate::default();
    let now = Instant::now();
    for _ in 0..100 {
        assert!(rate.check(now, 1000).is_ok());
    }
    assert!(rate.try_record(now, 1000).is_ok());
}

#[test]
fn a_picture_on_its_way_counts_until_it_is_settled() {
    let mut rate = ImageRate::default();
    let start = Instant::now();
    for n in 0..CHAT_IMAGE_RATE as u8 {
        assert!(rate.try_hold(start, id(n), 1000).is_ok(), "image {n}");
    }
    let much_later = start + CHAT_IMAGE_RATE_WINDOW * 3;
    assert_eq!(
        rate.try_hold(much_later, id(20), 1000),
        Err(CHAT_IMAGE_RATE_WINDOW),
        "none of them has arrived: the window has not started"
    );
    rate.release(&id(0));
    assert!(
        rate.try_hold(much_later, id(20), 1000).is_ok(),
        "never left"
    );
    rate.settle(much_later, &id(1));
    rate.settle(much_later, &id(1));
    let after = much_later + Duration::from_secs(10);
    assert_eq!(
        rate.check(after, 1000),
        Err(CHAT_IMAGE_RATE_WINDOW - Duration::from_secs(10)),
        "the window of a settled one starts when it arrived"
    );
    assert!(
        rate.check(much_later + CHAT_IMAGE_RATE_WINDOW, 1000)
            .is_ok()
    );
}

#[test]
fn an_allowance_with_nothing_in_its_window_is_idle() {
    let mut rate = ImageRate::default();
    let start = Instant::now();
    assert!(rate.is_idle(start));
    assert!(rate.try_record(start, 10).is_ok());
    let almost = start + CHAT_IMAGE_RATE_WINDOW - Duration::from_secs(1);
    assert!(!rate.is_idle(almost));
    assert!(rate.is_idle(start + CHAT_IMAGE_RATE_WINDOW));
    assert!(rate.try_hold(start, id(1), 10).is_ok());
    let much_later = start + CHAT_IMAGE_RATE_WINDOW * 5;
    assert!(!rate.is_idle(much_later), "one is still on its way");
}
