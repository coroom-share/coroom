use std::time::{Duration, Instant};

use super::super::rate::RateLimiter;
use super::super::{CHAT_ECHO_EXPIRY, CHAT_RATE_MESSAGES, CHAT_RATE_WINDOW, ChatError};

#[test]
fn the_rate_limit_allows_ten_messages_every_ten_seconds() {
    let start = Instant::now();
    let mut limit = RateLimiter::default();
    for i in 0..CHAT_RATE_MESSAGES {
        let at = start + Duration::from_millis(100 * i as u64);
        assert_eq!(limit.try_record(at, true), Ok(()), "message {i}");
    }
    let at = start + Duration::from_millis(1_000);
    let wait = limit.try_record(at, true).unwrap_err();
    assert_eq!(wait, Duration::from_secs(9));
    assert_eq!(
        ChatError::too_fast(wait),
        ChatError::TooFast { wait_secs: 9 }
    );
    let text = ChatError::too_fast(wait).to_string();
    assert!(text.starts_with("You are going too fast"), "{text}");
    assert!(text.contains("wait 9 s"), "{text}");
    assert!(text.contains("at most 10 every 10 s"), "{text}");
    let later = start + CHAT_RATE_WINDOW;
    assert_eq!(limit.try_record(later, true), Ok(()));
    assert!(limit.try_record(later, true).is_err());
    let all_out = start + CHAT_RATE_WINDOW + Duration::from_millis(1_000);
    for _ in 1..CHAT_RATE_MESSAGES {
        assert_eq!(limit.try_record(all_out, true), Ok(()));
    }
    assert!(limit.try_record(all_out, true).is_err());
}

#[test]
fn the_guest_limit_counts_from_the_echo_and_never_exceeds_the_host() {
    let start = Instant::now();
    let mut guest = RateLimiter::default();
    let mut host = RateLimiter::default();
    for i in 0..CHAT_RATE_MESSAGES {
        assert_eq!(guest.try_record(start, false), Ok(()), "message {i}");
    }
    let delayed = start + Duration::from_secs(3);
    for _ in 0..CHAT_RATE_MESSAGES {
        assert_eq!(host.try_record(delayed, true), Ok(()));
        guest.confirm(delayed);
    }
    let naive = start + CHAT_RATE_WINDOW;
    let wait = guest.check(naive).unwrap_err();
    assert_eq!(wait, Duration::from_secs(3));
    assert!(host.check(naive).is_err(), "the host would drop it");
    let allowed = naive + wait;
    assert_eq!(guest.try_record(allowed, false), Ok(()));
    assert_eq!(host.try_record(allowed, true), Ok(()));
    let mut lost = RateLimiter::default();
    for _ in 0..CHAT_RATE_MESSAGES {
        lost.record(start, false);
    }
    assert!(lost.check(start + CHAT_RATE_WINDOW).is_err());
    assert_eq!(lost.check(start + CHAT_ECHO_EXPIRY), Ok(()));
}
