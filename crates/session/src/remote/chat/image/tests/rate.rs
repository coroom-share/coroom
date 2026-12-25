use std::time::{Duration, Instant};

use super::super::{CHAT_IMAGE_RATE, CHAT_IMAGE_RATE_BYTES, CHAT_IMAGE_RATE_WINDOW, ImageRate};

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
