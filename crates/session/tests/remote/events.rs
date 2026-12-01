use std::time::Duration;

use coroom_session::codec::Codec;
use coroom_session::remote::{QualityLevel, SessionEvent};
use coroom_session::{GuestId, SessionError};

#[test]
fn rtt_maps_to_the_quality_levels() {
    assert_eq!(QualityLevel::from_rtt_ms(0.0), QualityLevel::Excellent);
    assert_eq!(QualityLevel::from_rtt_ms(15.0), QualityLevel::Excellent);
    assert_eq!(QualityLevel::from_rtt_ms(15.1), QualityLevel::Good);
    assert_eq!(QualityLevel::from_rtt_ms(45.0), QualityLevel::Good);
    assert_eq!(QualityLevel::from_rtt_ms(45.1), QualityLevel::Acceptable);
    assert_eq!(QualityLevel::from_rtt_ms(85.0), QualityLevel::Acceptable);
    assert_eq!(QualityLevel::from_rtt_ms(85.1), QualityLevel::Poor);
    assert_eq!(QualityLevel::from_rtt_ms(-3.0), QualityLevel::Excellent);
    assert_eq!(
        QualityLevel::from_overhead_ms(110.0),
        QualityLevel::Acceptable
    );
    assert_eq!(QualityLevel::Good.label(), "Good");
    assert!(QualityLevel::Good.description().contains("action"));
}

#[test]
fn events_read_in_english() {
    let event = SessionEvent::GuestLeft {
        guest: GuestId(2),
        kicked: true,
    };
    assert_eq!(event.to_string(), "Guest 2 kicked; room keys rotated.");
    assert_eq!(
        SessionEvent::Ended(Some(SessionError::Removed)).to_string(),
        format!("Session ended: {}.", SessionError::Removed)
    );
    assert_eq!(
        SessionEvent::VideoCodec {
            codec: Codec::Av1,
            detail: "decodes dav1d".into()
        }
        .to_string(),
        "Video in AV1 (decodes dav1d)."
    );
    let event = SessionEvent::Reconnecting {
        attempt: 2,
        of: 5,
        retry_in: Duration::from_secs(1),
        reason: "network error: no response".into(),
    };
    assert!(event.to_string().contains("attempt 2 of 5"), "{event}");
    let event = SessionEvent::QualityEstimate {
        rtt_ms: 12.0,
        level: QualityLevel::Excellent,
    };
    assert!(event.to_string().contains("Excellent"), "{event}");
    let event = SessionEvent::Presence {
        user: 7,
        online: true,
    };
    assert_eq!(event.to_string(), "User 7 connected.");
    let event = SessionEvent::Presence {
        user: 7,
        online: false,
    };
    assert_eq!(event.to_string(), "User 7 disconnected.");
}
